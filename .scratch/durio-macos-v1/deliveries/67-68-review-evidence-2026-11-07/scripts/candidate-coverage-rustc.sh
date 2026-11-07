#!/bin/sh
set -eu
exec python3 "$(dirname "$0")/audit-rustc.py" coverage "$@"
