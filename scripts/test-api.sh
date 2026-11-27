#!/usr/bin/env sh
# Runs against the dedicated luma-test deployment only. Never target production.
set -eu
cd "$(dirname "$0")/.."
export TEST_API_URL=http://localhost:18080 TEST_ORIGIN=http://localhost:13001
python_bin=${PYTHON:-python3}
for suite in worker integration domains accounts uploads profiles library spaces versions transforms sharing albums analytics operations clients webhooks community branding bulk processing_limits backup_retention onboarding; do
  "$python_bin" "tests/$suite.py"
done
