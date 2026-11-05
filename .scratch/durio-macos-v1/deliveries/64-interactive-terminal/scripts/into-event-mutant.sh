#!/bin/bash
# 手工变异 UiEvent::into_event 的一行（mutator 在该函数上找不到变异点）：施加 → 按 plans/into-event-mutant.json 运行
# → 用 git checkout 恢复并 touch → 写比较文件并比较。用法：into-event-mutant.sh 名称 行号 旧文本 新文本 基线目录 输出前缀 [失败诊断]
set -euo pipefail
name=$1 line=$2 old=$3 new=$4 baseline=$5 prefix=$6 expect=${7:-}
cd "$(git rev-parse --show-toplevel)"
src=apps/desktop/src-tauri/src/run_manager.rs
d=.scratch/durio-macos-v1/deliveries/64-interactive-terminal
git diff --quiet -- "$src" || { echo "源码已有改动，拒绝施加变异" >&2; exit 2; }
before=$(shasum -a 256 "$src" | cut -d' ' -f1)
grep -nF -- "$old" "$src" | grep -q "^$line:" || { echo "第 $line 行不含：$old" >&2; exit 2; }
OLD="$old" NEW="$new" LINE="$line" perl -i -pe 'if ($. == $ENV{LINE}) { s/\Q$ENV{OLD}\E/$ENV{NEW}/ or die "no match" }' "$src"
mkdir -p "$d/checks/crap-into-event/manual-mutants"
{ echo "file: $src"; echo "line: $line"; echo "old: $old"; echo "new: $new"; echo "sha256 before: $before"; echo "sha256 mutant: $(shasum -a 256 "$src" | cut -d' ' -f1)"; git diff -U1 -- "$src"; } > "$d/checks/crap-into-event/manual-mutants/$name.txt"
out="$d/checks/crap-into-event/$prefix-$name"
set +e
pnpm --silent check:evidence run "$d/plans/into-event-mutant.json" "$out"
set -e
git checkout -- "$src"; touch "$src"
[ "$(shasum -a 256 "$src" | cut -d' ' -f1)" = "$before" ] || { echo "恢复后哈希不一致" >&2; exit 3; }
cmp="$d/checks/crap-into-event/compare-$prefix-$name.json"
if [ -n "$expect" ]; then fc="[\"$expect\"]"; else fc='[]'; fi
printf '{\n  "baseline": "%s/receipt.json",\n  "mutant": "%s/receipt.json",\n  "changedInputs": ["%s"],\n  "failureContains": %s\n}\n' "$baseline" "$out" "$src" "$fc" > "$cmp"
set +e
pnpm --silent check:evidence compare "$cmp" "${cmp%.json}-report.json"
echo "compare exit=$?"
