#!/usr/bin/env python3
"""Index retained local binaries and repeated snapshots without putting them into the integration checkout."""
import hashlib,json,os
from pathlib import Path
import stat,subprocess
D=Path(__file__).resolve().parents[1]
ROOT=next(p for p in D.parents if (p/"AGENTS.md").is_file() and (p/"Cargo.toml").is_file())
prefix=D.relative_to(ROOT)
entries=[]
patterns={"__pycache__/"}
def digest(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def literal(p):
    return "/" + str(p).replace("[",r"\[").replace("?",r"\?").replace("*",r"\*").replace(" ",r"\ ")
tracked=set(subprocess.check_output(["git","ls-files","-z","--",str(prefix)],cwd=ROOT).split(b"\0"))
mach={b"\xcf\xfa\xed\xfe",b"\xfe\xed\xfa\xcf",b"\xca\xfe\xba\xbe",b"\xbe\xba\xfe\xca"}
paths={p for p in D.rglob("*") if p.is_symlink() or p.is_file()}
for p in sorted(paths):
    relative=p.relative_to(D)
    if "__pycache__" in relative.parts or p.name in {".gitignore","LOCAL-EVIDENCE.json"}:
        continue
    if os.fsencode(p.relative_to(ROOT)) in tracked:
        continue
    status=p.lstat()
    reason=None
    if p.is_symlink():
        reason="local symlink, target is not transferred"
    elif stat.S_ISREG(status.st_mode):
        with p.open("rb") as f: lead=f.read(4)
        if lead in mach:
            reason="original binary retained in implementation worktree"
        elif p.suffix==".profraw":
            reason="original process profile retained locally; profile/LCOV and binding are separate"
        elif len(relative.parts)>2 and relative.parts[0].startswith("host-") and relative.parts[1]=="source":
            reason="full historical product snapshot retained locally; plans/diffs/bindings/results transferred"
            patterns.add(literal(Path(*relative.parts[:2]))+"/")
        elif status.st_size>=20_000_000:
            reason="large local evidence payload retained by byte identity"
    if not reason:
        continue
    if p.suffix!=".profraw" and not reason.startswith("full historical"):
        patterns.add(literal(relative))
    item={"path":str(relative),"bytes":status.st_size,"reason":reason}
    if p.is_symlink():
        item["link"]=os.readlink(p)
    else:
        item["sha256"]=digest(p)
    entries.append(item)
(D/".gitignore").write_text("# Original local evidence stays in this worktree; see LOCAL-EVIDENCE.json.\n"+"\n".join(sorted(patterns))+"\n")
(D/"LOCAL-EVIDENCE.json").write_text(json.dumps({"worktree":str(ROOT),"deliveryRoot":str(D),
    "policy":"Files named here are retained at their actual paths; no source/raw/worker bytes were deleted. Reviewable plans and raw text transfer in Git.",
    "entries":entries},ensure_ascii=False,indent=2)+"\n")
print(json.dumps({"retainedPaths":len(entries),"retainedLogicalBytes":sum(x["bytes"] for x in entries)}))
