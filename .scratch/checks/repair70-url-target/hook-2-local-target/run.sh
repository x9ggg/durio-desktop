#!/bin/zsh
cd /Users/nineofour/.codex/worktrees/durio-p1-repair70-url-target/Durio-desktop
source ~/.cargo/env
umask 022
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2 CARGO_INCREMENTAL=0
SP=/private/tmp/claude-501/-Users-nineofour-Durio-desktop/1cabc645-66c7-49f5-a862-52882a63680b/scratchpad/hook2
lockf /Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock git commit -F - > $SP/ordinary-hook.txt 2>&1 <<'MSG'
fix(model): derive credential purpose and request target from one endpoint parse

The credential purpose was the parsed base URL with raw trailing slashes
trimmed, while the relay concatenated the raw base URL with the request path
and let reqwest parse it. Addresses such as `https://h\` and `https://h`
shared a purpose but reached `//responses` and `/responses`, so an old Run
could receive the Bearer saved for another route of the same origin.

Both now come from `endpoint`: one WHATWG parse with path trailing slashes
removed. Equal purposes imply an equal request target; parser-equivalent
spellings (backslash, dot segments, %2e, tab, host case, extra slashes) keep
same-purpose rotation, and other same-origin paths stay refused.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
MSG
echo exit=$? >> $SP/ordinary-hook.txt
df -h / | tail -1 >> $SP/ordinary-hook.txt
