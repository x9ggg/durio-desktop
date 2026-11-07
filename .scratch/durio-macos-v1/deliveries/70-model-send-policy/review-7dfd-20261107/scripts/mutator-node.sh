#!/bin/sh
set -eu
run=$(mktemp -d "${DURIO_REVIEW_NODE_MUTATIONS:?}/run.XXXXXX")
printf '%s\n' "$PWD" >"$run/workspace.txt"
shasum -a 256 "$DURIO_REVIEW_NODE_BINARY" "$DURIO_REVIEW_NODE_SOURCE" >"$run/inputs.sha256"
set +e
"$DURIO_REVIEW_NODE_BINARY" --test --test-reporter=tap --test-name-pattern="$DURIO_REVIEW_NODE_PATTERN" "$DURIO_REVIEW_NODE_TEST" >"$run/output.txt" 2>&1
code=$?
cat "$run/output.txt"
printf '%s\n' "$code" >"$run/exit.txt"
exit "$code"
