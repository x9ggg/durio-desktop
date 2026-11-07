#!/bin/sh
set -eu
exec /opt/homebrew/bin/python3 "$(dirname "$0")/rustc-audit.py" "$DURIO53_AUDIT_MODE" "$@"
