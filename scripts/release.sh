#!/usr/bin/env bash
set -euo pipefail

for python in python3 python3.14 python3.13 python3.12 python3.11; do
  if "$python" -c 'import tomllib' 2>/dev/null; then
    exec "$python" "$(dirname "$0")/release-local.py" "$@"
  fi
done
echo "release: Python 3.11 or newer is required." >&2
exit 1
