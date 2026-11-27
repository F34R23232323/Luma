#!/usr/bin/env sh
# Restic encrypts snapshots before sending them to the configured local/S3/SFTP repository.
set -eu
cd "$(dirname "$0")/.."
: "${RESTIC_REPOSITORY:?Set the restic repository}"
: "${RESTIC_PASSWORD_FILE:?Use a protected restic password file}"
command -v restic >/dev/null
destination=${1:-"backups/$(date -u +%Y%m%dT%H%M%SZ)"}
sh scripts/backup.sh "$destination"
restic backup --tag luma-verified "$destination"
# Retention is explicit: restic forget --tag luma-verified --keep-daily 7 --keep-weekly 4 --keep-monthly 12 --prune
