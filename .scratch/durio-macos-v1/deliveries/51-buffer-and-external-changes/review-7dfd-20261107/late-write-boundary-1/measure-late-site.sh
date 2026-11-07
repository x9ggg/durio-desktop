#!/bin/sh
# Run only with the coordinated Rust window; use the same actual write as both controls.
set -eu
d51=$1
parent51="$d51/late-write-boundary-1"
late51="$parent51"
if [ "${2:-}" = rebound ]; then
    late51="$parent51/rebound"
    test -d "$late51"
fi
src51=apps/desktop/src-tauri/src/buffers.rs
export PATH="$PWD/apps/desktop/sidecars/node/bin:$PATH"
export CARGO_NET_OFFLINE=true NODE_DISABLE_COMPILE_CACHE=1
python3 -B - "$late51" "$parent51/red.plan.json" <<'PY'
import json,sys
from pathlib import Path
p=Path(sys.argv[1])
plan=json.loads(Path(sys.argv[2]).read_text())
for phase in ("green","mutant"):
    with (p/(f"mutation-{phase}.plan.json")).open("x") as out:
        json.dump(plan | {"phase":phase},out,ensure_ascii=False,indent=2)
        out.write("\n")
(p/"mutation-comparison.json").write_text(json.dumps({
 "baseline":str(p/"mutation-green-1/receipt.json"),"mutant":str(p/"mutation-mutant-1/receipt.json"),
 "changedInputs":["apps/desktop/src-tauri/src/buffers.rs"],
 "failureContains":["a clean answer from before the baseline must not authorize the later dirty overwrite"],
},indent=2)+"\n")
PY
binary_receipt() {
    python3 -B - "$1" <<'PY'
import hashlib,json,mmap,re,sys
from pathlib import Path
p=Path(sys.argv[1])
binary=Path(re.search(r'Running unittests[^\n]*\((/[^)]+)\)',(p/'stderr.txt').read_text()).group(1))
with binary.open('rb') as f:
    digest=hashlib.file_digest(f,'sha256').hexdigest()
    with mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as artifact:
        q1=artifact.find(b"/private/tmp/d51q1/account-home")>=0
(p/'actual-binary.json').write_text(json.dumps({'path':str(binary),'sha256':digest,'containsExactQ1AccountLiteral':q1},indent=2)+'\n')
if p.parent.name=="rebound":
    assert not q1, "rebound mutation must use the actual ordinary platform artifact"
PY
}
sh "$d51/run-window.sh" "$late51/mutation-green.plan.json" "$late51/mutation-green-1"
binary_receipt "$late51/mutation-green-1"
backup51="$(mktemp -d /private/tmp/d51late-mut.XXXXXX)/buffers.rs"
cp "$src51" "$backup51"
trap 'cp "$backup51" "$src51"' 0
/Users/nineofour/.local/share/uv/tools/mutator/bin/python -B "$parent51/apply-late-site.py" "$src51" "$late51/mutation-site.json"
sh "$d51/run-window.sh" "$late51/mutation-mutant.plan.json" "$late51/mutation-mutant-1"
binary_receipt "$late51/mutation-mutant-1"
cp "$backup51" "$src51"
cmp "$backup51" "$src51"
trap - 0
shasum -a 256 "$src51" > "$late51/mutation-restored.sha256"
pnpm check:evidence compare "$late51/mutation-comparison.json" "$late51/mutation-result.json"
