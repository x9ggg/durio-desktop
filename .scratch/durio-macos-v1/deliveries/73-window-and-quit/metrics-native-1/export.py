#!/usr/bin/env python3
"""Merge actual native counters for unchanged product lines with unchanged backend host-test coverage."""
import difflib,hashlib,json,os
from pathlib import Path
import re,subprocess
from prepare import HERE,ROOT,SNAP,sha,write

OUT=HERE/"quality-1"
OUT.mkdir()
coverage=OUT/"coverage"
coverage.mkdir()
before=HERE.parent/"metrics-rust-2/coverage-1"
host=HERE.parent/"metrics-rust-2/coverage-2"
native_files={f"apps/desktop/src-tauri/src/{name}.rs" for name in ("main","native_quit")}
native=json.loads((HERE/"source-binding.json").read_text())
host_result=json.loads((host/"coverage-result.json").read_text())
host_lcov=host/"coverage/lcov.info"
assert sha(host_lcov)==host_result["lcovSha256"]
previous=json.loads((before/"binding.json").read_text())
assert all(sha(ROOT/p)==h for p,h in previous["sourceBytes"].items() if p not in native_files)
assert all(sha(ROOT/p)==native["productInputSha256"][p] for p in native_files)
for p in native_files:
    assert sha(SNAP/p)==native["changedOverlaySha256"].get(p,native["productInputSha256"][p])
built=json.loads((HERE/"built-binding.json").read_text())
exe=Path(built["bundle"])/"Contents/MacOS/durio-desktop-native73-cov"
raw=HERE/"observed-1/actual.profraw"
exit=json.loads((raw.parent/"exit.json").read_text())
assert sha(exe)==built["appSha256"] and sha(raw)==exit["nativeCountersSha256"] and not exit["signals"] and exit["status"]==0
info=subprocess.check_output(["rustc","-vV"],cwd=ROOT,text=True)
host_arch=next(row.removeprefix("host: ") for row in info.splitlines() if row.startswith("host: "))
sysroot=Path(subprocess.check_output(["rustc","--print","sysroot"],cwd=ROOT,text=True).strip())
llvm=sysroot/"lib/rustlib"/host_arch/"bin"
prof=OUT/"actual.profdata"
subprocess.run([str(llvm/"llvm-profdata"),"merge","-sparse",str(raw),"-o",str(prof)],check=True)
raw_lcov=OUT/"actual-native.lcov"
with raw_lcov.open("xb") as dest:
    subprocess.run([str(llvm/"llvm-cov"),"export","--format=lcov",f"--instr-profile={prof}",str(exe)],stdout=dest,check=True)

def segments(path):
    for segment in path.read_text().split("end_of_record\n"):
        if match:=re.search(r"^SF:(.*)$",segment,re.M):
            yield match.group(1),segment

with (coverage/"lcov.info").open("x") as output:
    # Backend sources have exactly the earlier coverage input bytes. Old main/native_quit are omitted.
    for name,record in segments(host_lcov):
        if not any(name.endswith(path) for path in native_files):
            output.write(record.removeprefix("\n").removeprefix("TN:\n")+"end_of_record\n")
    mapped={}
    for relative in sorted(native_files):
        source=ROOT/relative
        original=source.read_text().splitlines()
        actual=(SNAP/relative).read_text().splitlines()
        locations={b+i+1:a+i+1 for a,b,n in difflib.SequenceMatcher(None,original,actual,autojunk=False).get_matching_blocks()
                   for i in range(n)}
        [record]=[block for name,block in segments(raw_lcov) if name.endswith(relative)]
        counts={}
        for line,hits in re.findall(r"^DA:(\d+),(\d+)",record,re.M):
            if int(line) in locations:
                product_line=locations[int(line)]
                assert original[product_line-1]==actual[int(line)-1]
                counts[product_line]=int(hits)
        assert counts and any(counts.values())
        output.write(f"SF:{source}\n")
        for line,hits in sorted(counts.items()):
            output.write(f"DA:{line},{hits}\n")
        output.write(f"LF:{len(counts)}\nLH:{sum(hits>0 for hits in counts.values())}\nend_of_record\n")
        mapped[relative]={"overlaySha256":sha(SNAP/relative),"productSha256":sha(source),
                          "nativeToProductUnchangedLineMap":locations,"actualHitsOnProductLines":counts}
write(OUT/"profile-binding.json",{"compiler":info,"nativeWorkerSha256":sha(exe),"controllerPID":exit["pid"],
      "actualProfileSha256":sha(raw),"actualNativeLcovSha256":sha(raw_lcov),
      "combinedLcovSha256":sha(coverage/"lcov.info"),"hostBackendLcovSha256":sha(host_lcov),"mappings":mapped,
      "note":"Only byte-identical lines receive native counters. Guard, NoCredentials and startup path overlay lines are not product coverage."})
files=json.loads((HERE.parent/"metrics-rust-1/scope.json").read_text())
for label,flags in [("crapper",["--use-existing-coverage","--threshold","9.99"]),("dryer",["--threshold","0.8"])]:
    argv=[f"/Users/nineofour/.local/bin/{label}","--root",str(OUT),*flags,*[str(ROOT/p) for p in files]]
    write(OUT/(label+".argv.json"),argv)
    with (OUT/(label+".stdout.txt")).open("xb") as out,(OUT/(label+".stderr.txt")).open("xb") as err:
        p=subprocess.run(argv,cwd=ROOT,stdout=out,stderr=err)
    write(OUT/(label+".status.json"),{"status":p.returncode})
    print(label,p.returncode)
