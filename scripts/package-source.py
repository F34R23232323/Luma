#!/usr/bin/env python3
"""Export source without local secrets, dependencies, media, backups or test traces."""
import os
import pathlib
import sys
import zipfile

root = pathlib.Path(__file__).resolve().parents[1]
destination = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else root.parent / "luma-source.zip").resolve()
if destination.is_relative_to(root):
    sys.exit("Choose a destination outside the source directory.")
excluded = {".git", ".data", "node_modules", "target", "test-results", "playwright-report",
            "__pycache__", ".svelte-kit", "build", "backups", ".openai", ".agents", ".codex", ".aws"}
files = []
for directory, directories, names in os.walk(root, followlinks=False):
    directories[:] = sorted(d for d in directories if d not in excluded and not (pathlib.Path(directory) / d).is_symlink())
    for name in sorted(names):
        path = pathlib.Path(directory) / name
        relative = path.relative_to(root)
        if path.is_symlink() or name == ".env" or (name.startswith(".env.") and name != ".env.example"):
            continue
        if path.suffix in {".log", ".pyc", ".sxcu", ".pem", ".key", ".p12", ".pfx", ".db", ".sqlite", ".sqlite3", ".zip", ".partial"}:
            continue
        if ".db-" in name or ".sqlite" in name:
            continue
        if relative.parts[0] == "config" and path.suffix == ".toml" and not (name.endswith(".example.toml") or name == "processing.toml"):
            continue
        files.append((path, relative))
destination.parent.mkdir(parents=True, exist_ok=True)
temporary = destination.with_suffix(destination.suffix + ".partial")
try:
    with zipfile.ZipFile(temporary, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
        for path, relative in files:
            info = zipfile.ZipInfo.from_file(path, "luma/" + relative.as_posix())
            mode = 0o755 if relative.parts[0] == "scripts" and path.suffix in {".sh", ".py"} else 0o644
            info.external_attr = (0o100000 | mode) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, path.read_bytes())
    with zipfile.ZipFile(temporary) as archive:
        if archive.testzip() is not None:
            raise RuntimeError("Source archive CRC verification failed.")
    temporary.chmod(0o600)
    temporary.replace(destination)
finally:
    temporary.unlink(missing_ok=True)
print(f"Exported {len(files)} source files to {destination} ({destination.stat().st_size:,} bytes).")
