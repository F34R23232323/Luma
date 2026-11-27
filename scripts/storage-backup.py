#!/usr/bin/env python3
"""Private, consistent local/S3 backups. Docker Compose environment selects the stack."""
import datetime, hashlib, json, os, pathlib, shutil, signal, subprocess, sys, tarfile, uuid

ROOT = pathlib.Path(__file__).resolve().parents[1]
os.chdir(ROOT)
os.umask(0o077)
COMPOSE = ['docker', 'compose']
def interrupted(signum, frame):
    raise SystemExit(128 + signum)
for signum in (signal.SIGTERM, signal.SIGHUP): signal.signal(signum, interrupted)

def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)

def compose(*args, **kwargs):
    return run(COMPOSE + list(args), **kwargs)

def container(volume, command, *, root=False, **kwargs):
    args = ['run', '--rm', '--no-deps', '-T', '-v', volume + ':/backup']
    if root: args += ['--user', '0']
    return compose(*args, '--entrypoint', 'sh', 'api', '-ec', command, **kwargs)

def digest(path):
    with path.open('rb') as stream: return hashlib.file_digest(stream, 'sha256').hexdigest()

def active_services():
    return compose('ps', '--status', 'running', '--services', capture_output=True, text=True).stdout.split()

def restart(services):
    if services: compose('start', *services)

def backup(destination):
    if destination.exists(): raise ValueError('Backup destination already exists; choose a new directory.')
    destination.parent.mkdir(parents=True, exist_ok=True)
    stage = destination.parent / ('.partial-' + uuid.uuid4().hex)
    stage.mkdir(mode=0o700)
    volume = 'luma-backup-' + uuid.uuid4().hex
    writers = [s for s in active_services() if s in ('api', 'worker')]
    run(['docker', 'volume', 'create', volume], stdout=subprocess.DEVNULL)
    try:
        compose('stop', 'api', 'worker')
        container(volume, 'chown 10001:10001 /backup; chmod 700 /backup', root=True)
        compose('run', '--rm', '--no-deps', '-T', '-v', volume + ':/backup', 'api', 'storage', 'export', '/backup/objects')
        container(volume, 'cp /data/auth-key /backup/auth-key; chmod 600 /backup/auth-key')
        with (stage / 'database.dump').open('wb') as stream:
            compose('exec', '-T', 'postgres', 'pg_dump', '-U', 'luma', '-Fc', 'luma', stdout=stream)
        with (stage / 'media.tar.gz').open('wb') as stream:
            container(volume, 'cd /backup; tar -czf - objects manifest.json auth-key', stdout=stream)
        (stage / 'SHA256SUMS').write_text(''.join(digest(stage / name) + '  ' + name + '\n' for name in ('database.dump', 'media.tar.gz')))
        (stage / 'backup.json').write_text(json.dumps({'format': 2, 'created_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'objects': 'all database-referenced originals and versions', 'auth_key': True}, indent=2) + '\n')
        stage.rename(destination)
        print('Verified object backup written to ' + str(destination))
    finally:
        restart(writers)
        run(['docker', 'volume', 'rm', volume], stdout=subprocess.DEVNULL)
        if stage.exists(): shutil.rmtree(stage)

def verify(source):
    marker = json.loads((source / 'backup.json').read_text())
    if marker.get('format') != 2 or not marker.get('auth_key'): raise ValueError('Expected a version 2 backup with its encryption key.')
    expected = {}
    for line in (source / 'SHA256SUMS').read_text().splitlines():
        sha, name = line.split('  ', 1)
        expected[name] = sha
    if set(expected) != {'database.dump', 'media.tar.gz'}: raise ValueError('Unexpected backup checksum manifest.')
    for name, sha in expected.items():
        if digest(source / name) != sha: raise ValueError('Backup checksum failed: ' + name)
    found = set()
    with tarfile.open(source / 'media.tar.gz', 'r:gz') as archive:
        for member in archive:
            path = pathlib.PurePosixPath(member.name)
            if path.is_absolute() or '..' in path.parts or not path.parts or path.parts[0] not in ('objects', 'auth-key', 'manifest.json'):
                raise ValueError('Unsafe archive path.')
            if not (member.isdir() or member.isfile()): raise ValueError('Backup archives may contain only regular files and directories.')
            if path.parts[0] != 'objects' and (len(path.parts) != 1 or not member.isfile()): raise ValueError('Invalid backup metadata entry.')
            if str(path) in found: raise ValueError('Duplicate archive entry.')
            found.add(str(path))
            if str(path) == 'auth-key':
                if member.size > 128: raise ValueError('Invalid encryption key size.')
                value = archive.extractfile(member).read(1024)
                if len(value.strip()) != 64 or any(b not in b'0123456789abcdef' for b in value.strip()): raise ValueError('Invalid encryption key in backup.')
    if not {'auth-key', 'manifest.json'}.issubset(found): raise ValueError('Backup is missing required metadata.')

def restore(source):
    verify(source)
    compose('up', '-d', '--wait', 'postgres', 'redis')
    existing = compose('exec', '-T', 'postgres', 'psql', '-U', 'luma', '-d', 'luma', '-Atc', "SELECT count(*) FROM information_schema.tables WHERE table_schema='public'", capture_output=True, text=True).stdout.strip()
    if existing != '0': raise ValueError('Refusing to overwrite an initialized database. Restore into a fresh deployment.')
    compose('stop', 'api', 'worker', 'web')
    volume = 'luma-restore-' + uuid.uuid4().hex
    run(['docker', 'volume', 'create', volume], stdout=subprocess.DEVNULL)
    try:
        container(volume, 'test ! -e /data/auth-key', root=True)
        with (source / 'media.tar.gz').open('rb') as stream:
            container(volume, 'tar -xzf - --no-same-owner -C /backup; chown -R 10001:10001 /backup; chmod 700 /backup', root=True, stdin=stream)
        with (source / 'database.dump').open('rb') as stream:
            compose('exec', '-T', 'postgres', 'pg_restore', '-U', 'luma', '-d', 'luma', '--no-owner', '--exit-on-error', stdin=stream)
        container(volume, 'cp /backup/auth-key /data/auth-key; chmod 600 /data/auth-key')
        compose('run', '--rm', '--no-deps', '-T', '-v', volume + ':/backup', 'api', 'storage', 'import', '/backup/objects')
        compose('run', '--rm', '--no-deps', '-T', 'api', 'storage', 'check')
        compose('up', '-d', '--no-build', 'api', 'worker', 'web')
        print('Restored database, encryption key and verified objects. Confirm the public URL and configuration.')
    finally:
        run(['docker', 'volume', 'rm', volume], stdout=subprocess.DEVNULL)

if __name__ == '__main__':
    try:
        if len(sys.argv) != 3 or sys.argv[1] not in ('backup', 'restore', 'verify'): raise ValueError('Usage: storage-backup.py backup|restore|verify /absolute/directory')
        globals()[sys.argv[1]](pathlib.Path(sys.argv[2]).resolve())
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print('Backup operation stopped: ' + str(error), file=sys.stderr)
        sys.exit(1)
