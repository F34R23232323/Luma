#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
if [ -f .env ]; then echo '.env already exists; leaving it unchanged.'; exit 0; fi
umask 077
secret=$(od -An -N32 -tx1 /dev/urandom | tr -d ' \n')
cat > .env <<EOF
POSTGRES_PASSWORD=$secret
PUBLIC_URL=http://localhost:3000
PORT=3000
STORAGE_PROVIDER=local
EOF
echo 'Created .env with a random database password. Set PUBLIC_URL before deployment.'
