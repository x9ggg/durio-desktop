"""仅用于本次 61 finite real wire groups 静态准备；当前阶段不执行本文件。

evidence 自身的组信号计时器设置到最大值，本包装器先到 900s 上限。
超时仅逐正 PID TERM，须同时匹配本次后代链、start 与已记录 cwd；
无法确认或 TERM 后仍存活则 INVALID 并保留现场，绝不升级信号。
"""
import hashlib
import json
import os
from pathlib import Path
import resource
import signal
import stat
import shutil
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parents[1]
BINDING = json.loads((ROOT / ".measurement-61/binding.json").read_text())
TARGET = Path(BINDING["target_dir"])
SHORT_TMP = Path(BINDING["short_tmp"])
LIMIT_SECONDS = 900
STATIC_PIN = BINDING["static_source_pin"]
TESTS = set(BINDING["exact_fqn_allowlist"])


def emit(event, **fields):
    print(json.dumps({"measurement_61": event, **fields}, ensure_ascii=False), flush=True)


def snapshot():
    output = subprocess.check_output(
        ["ps", "-axo", "pid=,ppid=,lstart=,stat="], text=True
    )
    found = {}
    for line in output.splitlines():
        parts = line.split()
        if len(parts) == 8:
            pid, ppid = int(parts[0]), int(parts[1])
            found[pid] = {"pid": pid, "ppid": ppid, "start": " ".join(parts[2:7]), "stat": parts[7]}
    return found


def cwd_of(pid):
    result = subprocess.run(
        ["/usr/sbin/lsof", "-a", "-p", str(pid), "-d", "cwd", "-Fn"],
        capture_output=True, text=True,
    )
    paths = [line[1:] for line in result.stdout.splitlines() if line.startswith("n")]
    return paths[0] if len(paths) == 1 else None


def inside_allowed(path):
    if not path:
        return False
    p = Path(path)
    if p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents:
        return True
    if p == SHORT_TMP or SHORT_TMP in p.parents:
        return private_tmp_matches()
    return False


def same_start(previous, current):
    return current is not None and current["start"] == previous["start"] and not current["stat"].startswith("Z")


def collect(owned):
    current = snapshot()
    changed = True
    while changed:
        changed = False
        for pid, item in current.items():
            parent = owned.get(item["ppid"])
            if pid <= 0 or pid in owned or parent is None or not same_start(parent, current.get(item["ppid"])):
                continue
            item = {**item, "cwd": cwd_of(pid), "depth": parent["depth"] + 1}
            owned[pid] = item
            changed = True
    return current


def live_owned(owned, current):
    return [item for pid, item in owned.items() if same_start(item, current.get(pid))]


def private_tmp_matches():
    spec = json.loads((ROOT / ".measurement-61/short-tmp-identity.json").read_text())
    try:
        current = SHORT_TMP.lstat()
        valid = (
            spec["actual_path"] == str(SHORT_TMP)
            and str(SHORT_TMP.resolve(strict=True)) == str(SHORT_TMP)
            and not stat.S_ISLNK(current.st_mode)
            and stat.S_ISDIR(current.st_mode)
            and current.st_uid == os.getuid() == spec["owner_uid"]
            and current.st_gid == spec["owner_gid"]
            and current.st_dev == spec["device"]
            and current.st_ino == spec["inode"]
            and stat.S_IMODE(current.st_mode) == 0o700 == spec["mode"]
        )
    except OSError as error:
        emit("private_tmp_invalid", path=str(SHORT_TMP), error=str(error))
        return False
    if not valid:
        emit("private_tmp_invalid", path=str(SHORT_TMP), reason="owner/inode/device/mode/path changed")
    return valid


def runtime_matches():
    if not private_tmp_matches():
        return False
    if hashlib.sha256((ROOT / ".measurement-61/runtime-manifest.json").read_bytes()).hexdigest() != BINDING["runtime_manifest_sha256"]:
        emit("binding_invalid", reason="runtime manifest identity differs")
        return False
    manifest = json.loads((ROOT / ".measurement-61/runtime-manifest.json").read_text())
    for path, expected in manifest["files"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != expected:
            emit("runtime_dependency_invalid", path=path)
            return False
    for item in manifest["links"]:
        link = Path(item["link"])
        if (not link.is_symlink() or os.readlink(link) != item["target"]
                or str(link.resolve(strict=True)) != item["realpath"]):
            emit("runtime_dependency_invalid", path=str(link), reason="link identity changed")
            return False
    for item in manifest["dependency_trees"].values():
        path = Path(item["path"])
        if os.readlink(path) != item["link"] or str(path.resolve(strict=True)) != item["realpath"]:
            emit("runtime_dependency_invalid", path=str(path), reason="package resolution changed")
            return False
    return True


def source_variant():
    path = ROOT / ".measurement-61/source-manifest.json"
    if hashlib.sha256(path.read_bytes()).hexdigest() != BINDING["source_manifest_sha256"]:
        emit("binding_invalid", reason="source manifest identity differs")
        return None
    manifest = json.loads(path.read_text())
    target_files = set(manifest["target_files"])
    actual_targets = {}
    for name, item in manifest["after"].items():
        source = ROOT / name
        if source.is_symlink() or not source.is_file():
            return None
        mode = stat.S_IMODE(source.lstat().st_mode)
        actual = hashlib.sha256(source.read_bytes()).hexdigest()
        if mode != item["mode"] or (name not in target_files and actual != item["sha256"]):
            emit("binding_invalid", path=name, reason="source or mode differs")
            return None
        if name in target_files:
            actual_targets[name] = actual
    variants = [name for name, expected in manifest["variants"].items() if actual_targets == expected]
    return variants[0] if len(variants) == 1 else None


def main():
    args = sys.argv[1:]
    assert len(args) == 14 and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] == ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]
    if BINDING.get("runtime_authorized") is not True or BINDING.get("rebind_required") is not False:
        emit("binding_invalid", reason="actual static binding is not runtime authorization; root review and exclusive execution window required")
        return 125
    if BINDING.get("static_source_pin") != STATIC_PIN:
        emit("binding_invalid", reason="current source identity differs")
        return 125
    assert Path.cwd().resolve() == ROOT
    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)
    assert os.environ.get("TMPDIR") == str(SHORT_TMP) + "/"
    if BINDING.get("worker_head") != subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip():
        emit("binding_invalid", reason="worker Git identity differs")
        return 125
    if not runtime_matches():
        return 125
    variant = source_variant()
    authorization_path = Path(BINDING["root_authorization_path"])
    authorization = json.loads(authorization_path.read_text())
    if (variant is None or authorization.get("worker_head") != BINDING["worker_head"]
            or authorization.get("exclusive_target_window") is not True
            or authorization.get("synthetic_tls_scope_resolved") is not True
            or variant not in authorization.get("authorized_variants", [])):
        emit("binding_invalid", reason="source variant or separate root stage/window authorization differs")
        return 125
    blocked_env = [name for name in os.environ if name.startswith("DYLD_") or name in {
        "DURIO_TEST_SUPERVISOR", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER", "RUSTC", "NODE_OPTIONS", "CARGO_BUILD_RUSTFLAGS",
        "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS",
    }]
    if blocked_env:
        emit("binding_invalid", reason="compiler/provider/runtime injection", variable_names=blocked_env)
        return 125
    if shutil.disk_usage(ROOT).free < 4 * 1024 ** 3:
        emit("binding_invalid", reason="less than 4 GiB free before build")
        return 125
    if args[7] not in authorization.get("authorized_fqns", []):
        emit("binding_invalid", reason="exact target lacks separate root authorization")
        return 125
    if variant != "baseline" and BINDING["case_for_point"].get(variant) != BINDING["case_for_fqn"].get(args[7]):
        emit("binding_invalid", reason="single point belongs to a different prepared scenario")
        return 125
    emit("source_bound", variant=variant, source_pin=STATIC_PIN, worker_head=BINDING["worker_head"],
         authorization_sha256=hashlib.sha256(authorization_path.read_bytes()).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    interrupted = {"value": False}
    def request_stop(*_):
        interrupted["value"] = True
        emit("wrapper_interrupted_invalid")
    signal.signal(signal.SIGTERM, request_stop)
    signal.signal(signal.SIGINT, request_stop)
    started = time.monotonic()
    process = subprocess.Popen(args, cwd=ROOT)
    current = snapshot()
    owned = {}
    if process.pid in current:
        owned[process.pid] = {**current[process.pid], "cwd": cwd_of(process.pid), "depth": 0}
    emit("command_started", pid=process.pid, cwd=str(ROOT), limit_seconds=LIMIT_SECONDS)
    while process.poll() is None and not interrupted["value"] and time.monotonic() - started < LIMIT_SECONDS:
        collect(owned)
        time.sleep(0.25)
    timed_out = process.poll() is None and not interrupted["value"]
    current = collect(owned)
    if not timed_out:
        until = time.monotonic() + 3
        while live_owned(owned, current) and time.monotonic() < until:
            time.sleep(0.1)
            current = collect(owned)
    live = live_owned(owned, current)
    signals_sent = []
    blocked = []
    if live:
        # 先停止 cargo，避免它继续调度；只有已捕获的纯测试/编译后代会进入此清理。
        for prior in sorted(live, key=lambda item: item["depth"]):
            fresh = snapshot().get(prior["pid"])
            fresh_cwd = cwd_of(prior["pid"]) if same_start(prior, fresh) else None
            if not same_start(prior, fresh):
                continue
            if prior["pid"] <= 0 or not inside_allowed(prior["cwd"]) or fresh_cwd != prior["cwd"]:
                blocked.append({"recorded": prior, "fresh": fresh, "fresh_cwd": fresh_cwd})
                continue
            try:
                os.kill(prior["pid"], signal.SIGTERM)
                signals_sent.append({**fresh, "cwd": fresh_cwd})
            except ProcessLookupError:
                pass
        until = time.monotonic() + 5
        while time.monotonic() < until:
            process.poll()
            current = snapshot()
            if not live_owned(owned, current):
                break
            time.sleep(0.1)
        left = live_owned(owned, snapshot())
        emit("command_invalid", timed_out=timed_out, signals_sent=signals_sent, blocked=blocked, left=left)
        return 124 if timed_out else 125
    if interrupted["value"] or timed_out or process.returncode is None or process.returncode < 0:
        emit("command_invalid", timed_out=timed_out, exit_code=process.returncode, signals_sent=signals_sent)
        return 124 if timed_out else 125
    if not runtime_matches():
        return 125
    if source_variant() != variant:
        emit("binding_invalid", reason="worker source changed during command")
        return 125
    emit("command_complete", source_variant=variant, exit_code=process.returncode, signals_sent=0, elapsed_seconds=time.monotonic() - started)
    return process.returncode


if __name__ == "__main__":
    raise SystemExit(main())
