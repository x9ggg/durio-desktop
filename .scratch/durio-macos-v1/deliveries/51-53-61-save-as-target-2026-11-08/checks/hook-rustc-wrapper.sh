#!/bin/sh
set -eu
exec /opt/homebrew/bin/python3 "$(dirname "$0")/hook-rustc-audit.py" coverage "$@"
