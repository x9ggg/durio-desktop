#!/usr/bin/env python3
"""Own the real q3 App, observe its exact image, and copy actual LLVM counters after natural exit."""
import ctypes,json,os
from pathlib import Path
import plistlib,shutil,subprocess,sys,time
from prepare import HERE, BASE, APP, ID, PKG, sha, write, cp
import fail_closed_launcher as launcher

BUNDLE=BASE/(APP+".app")
IMAGE=BUNDLE/"Contents/MacOS"/PKG
DATA=BASE/f"home/Library/Application Support/{ID}"
CACHE=BASE/f"home/Library/Caches/{ID}"
ACCOUNT=BASE/"account-home"
WORKSPACE=BASE/"workspace"
MARKER=BASE/"native73-marker.json"
OUT=HERE/"observed-1"

def image(pid):
    lib=ctypes.CDLL("/usr/lib/libproc.dylib")
    f=lib.proc_pidpath
    f.argtypes=[ctypes.c_int,ctypes.c_void_p,ctypes.c_uint32]
    f.restype=ctypes.c_int
    text=ctypes.create_string_buffer(4096)
    return os.fsdecode(text.value) if f(pid,text,len(text))>0 else None

def started(pid):
    observed=subprocess.run(["/bin/ps","-p",str(pid),"-o","lstart="],capture_output=True,text=True)
    return observed.stdout.strip() or None

def prepare():
    assert not BASE.exists() and not BASE.is_symlink()
    built=json.loads((HERE/"built-binding.json").read_text())
    assert built["instrumentedAppOnly"] and built["noSign"] and launcher.BASE==BASE and launcher.ID==ID
    assert sha(HERE/"source-binding.json")==built["sourceBindingSha256"]
    assert sha(HERE/"runtime-binding.json")==built["runtimeBindingSha256"]
    source=Path(built["bundle"])
    for p,digest in built["fileSha256"].items():
        assert sha(source/p)==digest
    supervisor=Path(built["supervisor"])
    assert sha(supervisor)==built["supervisorSha256"]
    BASE.mkdir(mode=0o700)
    for p in [DATA,CACHE,ACCOUNT/"Library/Keychains",WORKSPACE]:
        p.mkdir(mode=0o700,parents=True)
    (WORKSPACE/"window.txt").write_text("native73 q3 disk baseline\n")
    cp(source,BUNDLE)
    cp(supervisor,IMAGE.with_name("durio-supervisor"))
    cp(HERE/"fail_closed_launcher.py",BASE/"fail_closed_launcher.py")
    wrapper=IMAGE.with_name("launcher73")
    wrapper.write_text('#!/bin/sh\nexec /usr/bin/python3 "/private/tmp/d73q3/fail_closed_launcher.py"\n')
    wrapper.chmod(0o755)
    plist=BUNDLE/"Contents/Info.plist"
    info=plistlib.loads(plist.read_bytes())
    assert info["CFBundleIdentifier"]==ID
    info["CFBundleExecutable"]=wrapper.name
    plist.write_bytes(plistlib.dumps(info))
    marker={"testMarker":launcher.MARKER,"enabled":False,"appData":str(DATA),"appCache":str(CACHE),"accountHome":str(ACCOUNT),
            "appSha256":built["appSha256"],"supervisorSha256":built["supervisorSha256"]}
    write(MARKER,marker)
    MARKER.chmod(0o600)
    write(HERE/"prepared-binding.json",{"marker":marker,"expectedImage":str(IMAGE),"bundle":str(BUNDLE),
          "files":{str(p.relative_to(BASE)):sha(p) for p in BUNDLE.rglob("*") if p.is_file()},
          "launcher":sha(BASE/"fail_closed_launcher.py"),"profilePattern":str(BASE/"native-%p.profraw")})
    print("prepared disabled q3 with source-bound instrumented binary")

def mark(data):
    assert MARKER.resolve()==MARKER
    p=MARKER.with_suffix(".new")
    write(p,data)
    p.chmod(0o600)
    p.replace(MARKER)

def run():
    proof=json.loads((HERE/"prepared-binding.json").read_text())
    old=json.loads(MARKER.read_text())
    assert not old["enabled"] and old==proof["marker"] and BASE.resolve()==BASE
    assert sha(BASE/"fail_closed_launcher.py")==proof["launcher"]
    for name,digest in proof["files"].items():
        path=BASE/name
        assert path.resolve()==path and sha(path)==digest
    OUT.mkdir()
    write(OUT/"marker.before.json",old)
    seen={}
    with (OUT/"stdout.txt").open("xb") as out,(OUT/"stderr.txt").open("xb") as err:
        try:
            mark({**old,"enabled":True})
            binary,env=launcher.prepare()
            assert binary==IMAGE and env=={"HOME":str(BASE/"home"),"PATH":"/usr/bin:/bin:/usr/sbin:/sbin",
                                         "LLVM_PROFILE_FILE":proof["profilePattern"]}
            app=subprocess.Popen(["/usr/bin/python3",str(BASE/"fail_closed_launcher.py")],env={},stdin=subprocess.DEVNULL,stdout=out,stderr=err)
            write(OUT/"controller.json",{"pid":app.pid,"expectedImage":str(IMAGE),"identifier":ID,
                  "appSha256":sha(IMAGE),"profile":proof["profilePattern"],"at":time.time()})
            ready=False
            while app.poll() is None:
                actual=image(app.pid)
                if actual==str(IMAGE):
                    if not ready:
                        write(OUT/"ready.json",{"pid":app.pid,"actualImage":actual,"started":started(app.pid),"at":time.time()})
                        print(json.dumps({"pid":app.pid,"identifier":ID,"actualImage":actual}),flush=True)
                        ready=True
                    rows=subprocess.check_output(["/bin/ps","-axo","pid=,ppid="],text=True)
                    for child,owner in (map(int,row.split()) for row in rows.splitlines()):
                        if owner==app.pid and (path:=image(child)):
                            seen[child]=path
                time.sleep(0.15)
            status=app.wait()
        finally:
            mark(old)
            write(OUT/"marker.after.json",old)
    raw=BASE/f"native-{app.pid}.profraw"
    assert status==0 and raw.is_file() and not raw.is_symlink() and raw.stat().st_size and image(app.pid) is None
    cp(raw,OUT/"actual.profraw")
    assert sha(raw)==sha(OUT/"actual.profraw")
    write(OUT/"exit.json",{"status":status,"pid":app.pid,"nativeCountersSha256":sha(raw),"nativeCountersBytes":raw.stat().st_size,
          "ownChildrenObserved":seen,"ownChildrenImagesAfter":{pid:image(pid) for pid in seen},
          "exitMarker":(DATA/"exit.marker").read_text(),"signals":[],"at":time.time()})
    for path in (DATA/"logs").glob("*.log"):
        assert path.resolve()==path and not path.is_symlink()
        shutil.copy2(path,OUT/path.name)
    reject=subprocess.run(["/usr/bin/python3",str(BASE/"fail_closed_launcher.py")],env={},capture_output=True)
    assert reject.returncode==64
    (OUT/"disabled-launch.stderr.txt").write_bytes(reject.stderr)
    print(json.dumps({"naturalExit":status,"pid":app.pid,"counterBytes":raw.stat().st_size,"disabledEntry":64}),flush=True)

def live(label):
    owner=json.loads((OUT/"ready.json").read_text())
    assert image(owner["pid"])==str(IMAGE) and started(owner["pid"])==owner["started"]
    assert label in {"after-close","after-finder-open","after-cmdq","after-cancel"}
    write(OUT/(label+".json"),{"pid":owner["pid"],"actualImage":image(owner["pid"]),"started":started(owner["pid"]),"at":time.time()})
    print(json.dumps({"phase":label,"sameLivePid":owner["pid"]}))
if sys.argv[1:]==["prepare"]: prepare()
elif sys.argv[1:]==["run"]: run()
elif len(sys.argv)==3 and sys.argv[1]=="live": live(sys.argv[2])
else: raise SystemExit("prepare | run | live LABEL")
