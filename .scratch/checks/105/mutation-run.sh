#!/bin/zsh
set -u
cd /Users/nineofour/Durio-desktop/.claude/worktrees/t105
f=apps/desktop/src-tauri/src/git_panel.rs
cp $f /tmp/t105-git_panel.rs.bak
ev() { scripts/agent-checks/heavy.sh pnpm --silent check:evidence "$@"; }
ev run .scratch/checks/105/base-plan.json .scratch/checks/105/baseline
python3 -c "
p='$f';s=open(p).read();o='            && repository.commit_unavailable.is_none()\n';assert s.count(o)==1;open(p,'w').write(s.replace(o,'            && false\n'))"
ev run .scratch/checks/105/mutant-plan.json .scratch/checks/105/m1-no-status-fold
cp /tmp/t105-git_panel.rs.bak $f; touch $f
python3 -c "
p='$f';s=open(p).read();o='        .err()\n        .map(|error| format!(\"{}后重试，未提交\"';assert s.count(o)==1;open(p,'w').write(s.replace(o,'        .err()\n        .filter(|_| false)\n        .map(|error| format!(\"{}后重试，未提交\"'))"
git diff --stat
ev run .scratch/checks/105/mutant-plan.json .scratch/checks/105/m2-no-precheck
cp /tmp/t105-git_panel.rs.bak $f; touch $f
git status --short
pnpm --silent check:evidence compare .scratch/checks/105/compare-m1-no-status-fold.json .scratch/checks/105/compare-m1-no-status-fold-report.json
pnpm --silent check:evidence compare .scratch/checks/105/compare-m2-no-precheck.json .scratch/checks/105/compare-m2-no-precheck-report.json
