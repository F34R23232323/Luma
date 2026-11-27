#!/usr/bin/env sh
# Requires Flameshot, curl and Python 3. Uses a personal token with upload scope.
set -eu
: "${LUMA_URL:?Set the HTTPS root URL of your Luma instance}"
: "${LUMA_TOKEN:?Set a personal API token with upload scope}"
umask 077
luma_capture_dir=$(mktemp -d)
trap 'rm -rf "$luma_capture_dir"' EXIT HUP INT TERM
python3 - "$luma_capture_dir" <<'PY'
import os,sys,urllib.parse
url=os.environ['LUMA_URL'].rstrip('/')
p=urllib.parse.urlsplit(url)
if p.scheme not in ('https','http') or not p.hostname or p.username is not None or p.password is not None or p.query or p.fragment or p.path:
    raise SystemExit('Use the root URL of your Luma instance.')
if os.environ.get('LUMA_VISIBILITY','private') not in ('private','unlisted','public'):
    raise SystemExit('LUMA_VISIBILITY must be private, unlisted or public.')
token=os.environ['LUMA_TOKEN']
if not token.startswith('luma_pat_') or any(c in token for c in '\r\n"\\'):
    raise SystemExit('Use a valid personal API token.')
with open(sys.argv[1]+'/headers','w') as f:
    f.write('Authorization: Bearer '+token+'\n')
PY
flameshot gui --raw > "$luma_capture_dir/capture.png"
test -s "$luma_capture_dir/capture.png"
curl --fail-with-body --silent --show-error --max-time 60 \
  --header "@$luma_capture_dir/headers" \
  --form "file=@$luma_capture_dir/capture.png;type=image/png" \
  "${LUMA_URL%/}/api/v1/upload?visibility=${LUMA_VISIBILITY:-private}"
