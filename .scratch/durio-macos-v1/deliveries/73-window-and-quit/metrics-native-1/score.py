#!/usr/bin/env python3
"""Score product paths using verified backend+native counters and optional actual generator counters."""
import hashlib,json
from pathlib import Path
import re,subprocess,sys
from crapper.languages.rust import functions_in_source

HERE=Path(__file__).resolve().parent
D=HERE.parent
ROOT=next(p for p in HERE.parents if (p/"AGENTS.md").is_file())
BASE="36ea3c89541c29478e8c5d9e31406d8fb9ab0daf"
BACKEND=D/"metrics-rust-2/coverage-3"
NATIVE=HERE/"quality-1"
OUT=HERE/sys.argv[1]
PROTOCOL=Path(sys.argv[2]) if len(sys.argv)>2 else None
scope=json.loads((D/"metrics-rust-1/scope.json").read_text())
native_paths={f"apps/desktop/src-tauri/src/{n}.rs" for n in ("main","native_quit")}
protocol_path="crates/protocol/src/lib.rs"
def sha(p):
    with p.open("rb") as f: return hashlib.file_digest(f,"sha256").hexdigest()
def write(p,doc):
    with p.open("x") as f: json.dump(doc,f,indent=2); f.write("\n")
def segments(path):
    for block in path.read_text().split("end_of_record\n"):
        if m:=re.search(r"^SF:(.*)$",block,re.M):
            yield m.group(1),block.removeprefix("\n").removeprefix("TN:\n")
def pinned(p,key,receipt):
    want=json.loads(receipt.read_text())[key]
    assert sha(p)==want
    return want

backend=BACKEND/"backend.lcov"
native=NATIVE/"coverage/lcov.info"
native_receipt=NATIVE/"profile-binding.json"
backend_sha=pinned(backend,"lcovSha256",BACKEND/"coverage-result.json")
native_sha=pinned(native,"combinedLcovSha256",native_receipt)
native_meta=json.loads(native_receipt.read_text())
assert all(sha(ROOT/name)==v["productSha256"] for name,v in native_meta["mappings"].items())
source=json.loads((D/"metrics-rust-2/coverage-1/binding.json").read_text())
assert all(sha(ROOT/p)==h for p,h in source["sourceBytes"].items() if p not in native_paths)
if PROTOCOL:
    protocol_sha=pinned(PROTOCOL/"lcov.info","lcovSha256",PROTOCOL/"result.json")
    assert json.loads((PROTOCOL/"result.json").read_text())["protocolSourceSha256"]==sha(ROOT/protocol_path)
OUT.mkdir()
coverage=OUT/"coverage"
coverage.mkdir()
with (coverage/"lcov.info").open("x") as out:
    for path,block in segments(backend):
        if any(path.endswith(p) for p in native_paths) or (PROTOCOL and path.endswith(protocol_path)):
            continue
        out.write(block+"end_of_record\n")
    for path,block in segments(native):
        if any(path.endswith(p) for p in native_paths):
            out.write(block+"end_of_record\n")
    if PROTOCOL:
        [record]=[block for path,block in segments(PROTOCOL/"lcov.info") if path.endswith(protocol_path)]
        out.write(record+"end_of_record\n")
write(OUT/"lineage.json",{"nativeLcov":native_sha,"backendLcov":backend_sha,"protocolLcov":protocol_sha if PROTOCOL else None,
      "combinedLcov":sha(coverage/"lcov.info"),"baseline":BASE})
for name,flags in [("crapper",["--use-existing-coverage","--threshold","9.99"]),("dryer",["--threshold","0.8"])]:
    argv=[f"/Users/nineofour/.local/bin/{name}","--root",str(OUT),*flags,*[str(ROOT/p) for p in scope]]
    write(OUT/(name+".argv.json"),argv)
    with (OUT/(name+".stdout.txt")).open("xb") as out,(OUT/(name+".stderr.txt")).open("xb") as err:
        ran=subprocess.run(argv,cwd=ROOT,stdout=out,stderr=err)
    write(OUT/(name+".status.json"),{"status":ran.returncode})
    print(name,ran.returncode)
def methods(text,p):
    lines=text.splitlines(keepends=True)
    return [(f,"".join(lines[f.start_line-1:f.end_line])) for f in functions_in_source(text,str(p))]
known={}
for rel in scope:
    p=ROOT/rel
    earlier=subprocess.run(["git","show",BASE+":"+rel],cwd=ROOT,capture_output=True,text=True)
    before=methods(earlier.stdout,p) if earlier.returncode==0 else []
    for f,body in methods(p.read_text(),p):
        key=f.namespace+"/"+f.name
        known[key]={"file":rel,"lines":[f.start_line,f.end_line],
                    "unchangedFunctionBytes":any(a.name==f.name and a.namespace==f.namespace and old==body for a,old in before)}
rows=[]
for line in (OUT/"crapper.stdout.txt").read_text().splitlines():
    fields=line.split()
    if len(fields)==5 and fields[2].isdigit() and fields[-1]!="N/A":
        name,ns,cc,cov,score=fields
        key=ns+"/"+name
        if key in known:
            rows.append({**known[key],"name":key,"CC":int(cc),"coverage":cov,"CRAP":float(score)})
write(OUT/"function-delta.json",rows)
high=[r for r in rows if r["CRAP"]>=10]
print(json.dumps({"rows":len(rows),"highUnchanged":sum(row["unchangedFunctionBytes"] for row in high),
                  "highChanged":[row for row in high if not row["unchangedFunctionBytes"]]}))
