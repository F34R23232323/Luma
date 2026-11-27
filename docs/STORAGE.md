# Storage and recovery

Originals and versions use the configured local or S3 object store. Mounted NAS volumes work as local storage. Thumbnails and transformation variants live separately in the shared `/data/cache` volume and are safely regenerable. Processing temporary files and resumable uploads use `/data/tmp`. All API and worker instances must share this data volume and database.

## Providers and deduplication

`STORAGE_PROVIDER=local` stores objects under `/data/objects`. For S3, R2, MinIO or compatible providers, set `STORAGE_PROVIDER=s3`, `AWS_BUCKET`, `AWS_REGION`, `AWS_ENDPOINT` where necessary, `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. Grant only the required object read/write/delete/list permissions on a dedicated bucket. TLS is the default. The Compose file bypasses host HTTP proxies for internal services. Add private S3 endpoint hostnames to `STORAGE_NO_PROXY` if needed. `AWS_ALLOW_HTTP=true` is appropriate only for an isolated internal service such as the optional MinIO profile. R2 commonly uses region `auto` and its account-specific HTTPS S3 endpoint. Credentials belong in protected environment/Docker secret injection, not TOML or source control.

`STORAGE_DEDUPLICATION=owner` (default) reuses normalized SHA-256 object bytes within each owner's namespace. `none` gives each new image/version a distinct object key. Both modes count logical image and version bytes against quota; they never reveal another account's content or search another owner's hashes. Upload duplicate handling (keep/reuse/reject) is a separate library preference. Changing physical deduplication affects future uploads only.

## Offline integrity and cleanup

Stop **every** API and worker replica before running storage commands. Servers hold shared PostgreSQL advisory leases; commands require an exclusive lease and refuse to run while writers are active. This also prevents a server from starting during a command. Do not restart another deployment replica during a maintenance sequence. Read-only web requests will be unavailable until the API returns.

```sh
docker compose stop api worker
docker compose run --rm --no-deps api storage check
docker compose run --rm --no-deps api storage orphans
docker compose run --rm --no-deps api storage gc
# Review the report before explicitly applying deletion:
docker compose run --rm --no-deps api storage gc --apply
docker compose start api worker
```

Checks include originals, trash and versions, deduplicating references by object key. They stream SHA-256 and byte-count verification and exit nonzero on missing/corrupt objects. They never repair or replace an original. JSON lines identify affected objects without displaying image data or credentials. Inventories currently hold referenced key metadata in memory; plan maintenance memory for very large libraries. Each individual object is bounded by the supported 40 MiB output limit.

Orphan reports list objects with no database reference. Applying GC deletes only recognized Luma owner/hash keys older than 48 hours. Unrecognized foreign keys and recent objects remain untouched. Normal online GC is narrower: it only processes keys explicitly queued by deleting database records and rechecks references under the same owner lock as ingestion. Use a dedicated bucket even with these protections.

## Verified provider migration

Migration copies and verifies every referenced object, including trash and versions, while retaining the existing keys. It never changes image IDs, direct URLs or source objects. Already-copied matching objects are verified and skipped; an existing mismatched destination is an error, never silently overwritten. Interrupted copies can be rerun.

For a local destination, set `MIGRATION_PROVIDER=local` and `MIGRATION_DIRECTORY` to an absolute directory mounted into the command container. For S3 use `MIGRATION_PROVIDER=s3` and the target's `MIGRATION_AWS_BUCKET`, `MIGRATION_AWS_REGION`, `MIGRATION_AWS_ENDPOINT`, `MIGRATION_AWS_ACCESS_KEY_ID`, `MIGRATION_AWS_SECRET_ACCESS_KEY`, and optionally `MIGRATION_AWS_ALLOW_HTTP`. Forward these environment variables without putting secret values in command arguments:

```sh
docker compose stop api worker
docker compose run --rm --no-deps \
  -e MIGRATION_PROVIDER -e MIGRATION_AWS_BUCKET -e MIGRATION_AWS_REGION \
  -e MIGRATION_AWS_ENDPOINT -e MIGRATION_AWS_ACCESS_KEY_ID \
  -e MIGRATION_AWS_SECRET_ACCESS_KEY -e MIGRATION_AWS_ALLOW_HTTP \
  api storage copy
```

After a successful copy, update the deployment's ordinary `STORAGE_PROVIDER`/`AWS_*` configuration. Run `storage check` using the new settings, then recreate API and worker together. Keep the old store as a rollback copy until the new deployment and backup have been verified. Only one primary object store is active at a time; a migration target is temporary, not an automatically routed second store.

## Backup, retention and restore

`sh scripts/backup.sh /absolute/new/directory` creates a version 2 backup with a PostgreSQL dump, verified originals/versions from either provider, the persisted `auth-key`, an object manifest and SHA-256 checksums. It stops writers, resumes only the previously running writers, writes into a private partial directory, and publishes the final directory only after success. The entire library must fit in the temporary backup volume and final archive. Source objects are streamed individually into the temporary volume; this is a full backup, not an incremental one. All replicas must use the same maintenance window. Never restore an untrusted archive or use a checksum manifest as an authenticity signature.

The encryption key is essential for TOTP secrets, share/request capabilities and webhook credentials. Database-only backups cannot recover these secrets. Configuration and external secrets are intentionally excluded; preserve them separately in your deployment's secret manager. Cache and unfinished upload chunks are excluded. Backup files contain private media and account/session records: restrict access and encrypt off-host copies.

`sh scripts/restore.sh /absolute/trusted/backup` validates checksums and archive paths, refuses an initialized database or existing encryption key, restores database/key, imports objects into the currently configured store, verifies them and starts services. A failed partial restore stays stopped; investigate it and retry using a fresh deployment. Legacy backups without the version 2 marker are not accepted by this new script; preserve the matching old restore tooling if you retain legacy archives.

Compose's `COMPOSE_PROJECT_NAME`, `COMPOSE_FILE` and environment overrides select the deployment for both scripts. Always review them before operating on production.

`scripts/retain-backups.py backups --days 30 --keep 7` reports eligible old backups. Add `--apply` to remove them. It only considers direct, non-symlink directories marked as Luma version 2 backups, retains at least seven newest copies by default, and never removes copies newer than the age cutoff. `deploy/luma-backup.service` and `.timer` show daily scheduling with explicit retention; adjust `/opt/luma` and the service account, then install/enable the timer through your host's service manager.

For encrypted remote snapshots, install restic, initialize a repository, set `RESTIC_REPOSITORY` and a protected `RESTIC_PASSWORD_FILE`, then run `sh scripts/backup-remote.sh`. Restic supports S3-compatible and SFTP destinations. Its repository password is separate from Luma's encryption key. Remote retention is explicit; an example command is in the script. Verify a restic restore before relying on a new remote repository.

## Optional MinIO and scanner services

The `s3` Compose profile builds pinned upstream MinIO source because its public binary distribution was unavailable during development. MinIO remains a separate AGPL-3.0 service; upstream source/license: <https://github.com/minio/minio/tree/9e49d5e7a648f00e26f2246f4dc28e6b07f8c84a>. Review upstream maintenance/security status for your deployment. No database, Redis, MinIO console or scanner ports are exposed by the production Compose file. Provision unique `MINIO_ROOT_USER`/`MINIO_ROOT_PASSWORD`, build/start `minio`, create a dedicated bucket using a trusted S3 client, and create a restricted application credential. Point the application at `http://minio:9000` only on the internal Docker network. Test overrides expose a loopback-only S3 port.

Enable the `scanner` profile and set `CLAMAV_ADDRESS=clamav:3310` on API/worker to scan uploads before decoding or storage. Original multipart, resumable, remote, archive members, guest/request uploads and image versions use the same upload check. The implementation streams ClamAV's INSTREAM protocol with a 20 MiB maximum, bounded response and 30-second total timeout. A malware detection returns 415; unavailable, unready or malformed scanner responses return 503 and block uploads. Disabled scanning incurs no network request. ClamAV needs sufficient memory and network access to update signatures; wait for its health check before enabling the setting. Signature freshness and actual deployment detection require operator verification.
