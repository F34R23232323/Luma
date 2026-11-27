#!/usr/bin/env sh
# Restore a trusted Luma backup into an EMPTY deployment only.
set -eu
cd "$(dirname "$0")/.."
exec python3 scripts/storage-backup.py restore "${1:?Usage: sh scripts/restore.sh /absolute/path/to/trusted/backup}"
