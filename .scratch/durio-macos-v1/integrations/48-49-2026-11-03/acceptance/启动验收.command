#!/bin/zsh
set -eu
acceptance_dir="${0:A:h}"
exec /usr/bin/python3 "$acceptance_dir/launch.py"
