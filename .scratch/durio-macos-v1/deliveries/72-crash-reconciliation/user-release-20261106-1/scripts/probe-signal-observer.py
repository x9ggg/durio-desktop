#!/usr/bin/env python3
"""C-only observer check. No Rust, Host, Gateway, model, or application data."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
BASE = Path(__file__).resolve().parents[1]
OUT = (ROOT / sys.argv[1]).resolve()
assert OUT.is_relative_to(BASE / "checks") and not OUT.exists()
OUT.mkdir()
work = OUT / "work"
work.mkdir(mode=0o700)
original = BASE / "scripts/signal-spy.c"
corrected = BASE / "scripts/signal-spy-darwin.c"
probe = BASE / "scripts/signal-observer-probe.c"
assert hashlib.sha256(original.read_bytes()).hexdigest() == "c390bc35df765cfafcd5c7130636cc37152af32f1f1c510cbd5f65092f23568d"
diagnostic = OUT / "original-observer-with-lookup.c"
diagnostic.write_bytes(original.read_bytes() + b"\nint durio_next_reentry_for_test(void) {\n    int mask = 0;\n    if (dlsym(RTLD_NEXT, \"kill\") == (void *)observe_kill) mask |= 1;\n    if (dlsym(RTLD_NEXT, \"killpg\") == (void *)observe_killpg) mask |= 2;\n    return mask;\n}\n")
sdk = subprocess.check_output(["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip()
compiler = subprocess.check_output(["xcrun", "--sdk", "macosx", "--find", "clang"], text=True).strip()
sdk_version = subprocess.check_output(["xcrun", "--sdk", "macosx", "--show-sdk-version"], text=True).strip()
compiler_version = subprocess.check_output([compiler, "--version"], text=True)
common = [compiler, "-isysroot", sdk, "-Wall", "-Wextra", "-Werror"]
commands = []
for label, source, dynamic in [("original-lookup", diagnostic, True), ("darwin-direct", corrected, True), ("probe", probe, False)]:
    destination = OUT / (label + (".dylib" if dynamic else ""))
    argv = common + (["-dynamiclib"] if dynamic else []) + [str(source), "-o", str(destination)]
    compiled = subprocess.run(argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (OUT / (label + ".compile.stdout.txt")).write_bytes(compiled.stdout)
    (OUT / (label + ".compile.stderr.txt")).write_bytes(compiled.stderr)
    commands.append({"argv": argv, "exitCode": compiled.returncode})
    (OUT / "compile.json").write_text(json.dumps(commands, indent=2) + "\n")
    assert compiled.returncode == 0
runs = []
for mode, library in [("lookup", OUT / "original-lookup.dylib"), ("zero", OUT / "darwin-direct.dylib")]:
    marker = work / (mode + ".active")
    log = work / (mode + ".signals.log")
    log.write_bytes(b"")
    if mode == "zero":
        marker.write_bytes(b"standalone-own-pid-and-owned-group-zero")
    env = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "DYLD_INSERT_LIBRARIES": str(library), "DURIO_TEST_SIGNAL_MARKER": str(marker), "DURIO_TEST_SIGNAL_LOG": str(log)}
    argv = [str(OUT / "probe"), mode]
    process = subprocess.Popen(argv, cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, process_group=0)
    stdout, stderr = process.communicate()
    (OUT / (mode + ".stdout.txt")).write_bytes(stdout)
    (OUT / (mode + ".stderr.txt")).write_bytes(stderr)
    record = {"argv": argv, "ownedChildPid": process.pid, "exitCode": process.returncode, "processGroup": "new group created before exec; C probe also requires pgid==pid before group signal0", "selfExitBound": "C alarm3 expires with _exit124; cancelled on normal completion; parent communicate waits/reaps"}
    runs.append(record)
    (OUT / "runs.json").write_text(json.dumps(runs, indent=2) + "\n")
    assert process.returncode == 0
    observed = json.loads(stdout)
    assert observed["pid"] == process.pid > 0
    if mode == "lookup":
        assert observed["nextReplacementMask"] in range(4)
        assert log.read_bytes() == b""
    else:
        assert observed["pgid"] == process.pid and observed["killReturn"] == observed["killpgReturn"] == 0
        lines = [line.split() for line in log.read_text().splitlines()]
        assert ["kill", str(process.pid), "0"] in lines
        assert ["killpg", str(process.pid), "0"] in lines
        assert all(kind in ["kill", "killpg"] and int(target) in [process.pid, -process.pid] and signal == "0" for kind, target, signal in lines)
    record["observed"] = observed
    record["signalLog"] = log.read_text()
    (OUT / "runs.json").write_text(json.dumps(runs, indent=2) + "\n")
metadata = {"compiler": compiler, "compilerVersion": compiler_version, "sdk": sdk, "sdkVersion": sdk_version, "sourceSha256": {str(p): hashlib.sha256(p.read_bytes()).hexdigest() for p in [original, corrected, probe, diagnostic]}, "librarySha256": {name: hashlib.sha256((OUT / name).read_bytes()).hexdigest() for name in ["original-lookup.dylib", "darwin-direct.dylib", "probe"]}, "runs": runs, "scope": "Standalone C only; original lookup makes no signal calls, corrected observer probes only self pid/group with signal0; no Host/Gateway and no application data. This is not the user-confirmation zero-signal proof."}
(OUT / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
print(json.dumps(metadata, ensure_ascii=False))
