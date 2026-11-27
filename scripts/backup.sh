#!/usr/bin/env sh
# Verified local or remote-object backup; requires Python 3.11+ and Docker Compose.
set -eu
cd "$(dirname "$0")/.."
exec python3 scripts/storage-backup.py backup "${1:-backups/$(date -u +%Y%m%dT%H%M%SZ)}"
