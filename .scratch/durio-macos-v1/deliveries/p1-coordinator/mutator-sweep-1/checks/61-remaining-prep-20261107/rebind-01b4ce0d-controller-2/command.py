"""61 controller v2: static preparation is never an execution lease.

evidence 自身的组信号计时器设置到最大值，本包装器先到 900s 上限。
超时仅逐正 PID TERM，须同时匹配本次后代链、start 与已记录 cwd；
无法确认或 TERM 后仍存活则 INVALID 并保留现场，绝不升级信号。
"""
import hashlib
import json
import os
from pathlib import Path
from runtime_manifest import load as load_runtime
from authorization import validate as validate_authorization
import resource
import signal
import stat
import shutil
import subprocess
import sys
import time


META = Path(__file__).absolute().parent
ROOT = META.parent
BINDING = json.loads((META / "binding.json").read_text())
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

def private_tmp_matches():
    spec = json.loads((META / "short-tmp-identity.json").read_text())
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

def inside_allowed(path, binding=None):
    if not path:
        return False
    p = Path(path)
    if p == ROOT or ROOT in p.parents or p == TARGET or TARGET in p.parents:
        return True
    if p == SHORT_TMP or SHORT_TMP in p.parents:
        return private_tmp_matches()
    return False

def same_start(prior, current):
    return current is not None and current['pid'] == prior['pid'] and current['start'] == prior['start'] and not current['stat'].startswith('Z')

def collect(owned):
    current = snapshot()
    changed = True
    while changed:
        changed = False
        for pid, item in current.items():
            parent = owned.get(item['ppid'])
            if pid <= 0 or pid in owned or parent is None or not same_start(parent, current.get(parent['pid'])):
                continue
            owned[pid] = {**item, 'cwd': cwd_of(pid), 'depth': parent['depth'] + 1}
            changed = True
    return current

def live_owned(owned, current):
    return [item for pid, item in owned.items() if same_start(item, current.get(pid))]

def fresh_chain(prior, owned, current, anchor):
    """Require every captured parent edge and start still to match up to this wrapper."""
    seen = set()
    node = prior
    while True:
        if node['pid'] in seen or not same_start(node, current.get(node['pid'])):
            return False
        seen.add(node['pid'])
        fresh = current[node['pid']]
        if fresh['ppid'] != node['ppid']:
            return False
        if node['depth'] == 0:
            return node['ppid'] == anchor['pid'] and same_start(anchor, current.get(anchor['pid']))
        parent = owned.get(node['ppid'])
        if parent is None or parent['depth'] + 1 != node['depth']:
            return False
        node = parent

def finish_invalid(process, owned, anchor, binding, timed_out, interrupted, reason):
    """Only timeout/interruption may TERM captured identities; an ordinary exit never cleans up."""
    current = collect(owned)
    live = live_owned(owned, current)
    sent, blocked = [], []
    if timed_out or interrupted:
        for prior in sorted(live, key=lambda item: item['depth']):
            current = snapshot()
            fresh = current.get(prior['pid'])
            fresh_cwd = cwd_of(prior['pid']) if same_start(prior, fresh) else None
            if not same_start(prior, fresh):
                continue
            if (prior['pid'] <= 0 or anchor is None or not inside_allowed(prior['cwd'], binding)
                    or fresh_cwd != prior['cwd'] or not fresh_chain(prior, owned, current, anchor)):
                blocked.append({'recorded': prior, 'fresh': fresh, 'fresh_cwd': fresh_cwd,
                    'reason': 'positive PID/start/captured parent chain/allowed unchanged cwd not all confirmed'})
                continue
            try:
                os.kill(prior['pid'], signal.SIGTERM)
                sent.append({**fresh, 'cwd': fresh_cwd, 'depth': prior['depth'], 'signal': 'SIGTERM'})
            except ProcessLookupError:
                pass
            except OSError as error:
                blocked.append({'recorded': prior, 'error': str(error)})
        until = time.monotonic() + 5
        while time.monotonic() < until:
            process.poll()
            if not live_owned(owned, snapshot()):
                break
            time.sleep(0.1)
    process.poll()
    emit('command_invalid', reason=reason, timed_out=timed_out, interrupted=interrupted,
        exit_code=process.returncode, signals_sent=sent, blocked=blocked,
        left=live_owned(owned, snapshot()), captured_positive_pids=sorted(owned),
        preservation='unconfirmed or remaining identities are retained; no escalation or group cleanup')
    return 124 if timed_out else 125

def runtime_matches():
    if not private_tmp_matches():
        return False
    if hashlib.sha256((META / "runtime-manifest.json").read_bytes()).hexdigest() != BINDING["runtime_manifest_sha256"]:
        emit("binding_invalid", reason="runtime manifest identity differs")
        return False
    manifest = load_runtime(META / "runtime-manifest.json")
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
    path = META / "source-manifest.json"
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
    script = Path(__file__).absolute()
    assert sys.argv[0] == str(script) and script.resolve(strict=True) == script
    assert stat.S_ISREG(script.lstat().st_mode)
    args = sys.argv[1:]
    assert len(args) == 14 and args[:6] == ["cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop"]
    assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] == ["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]
    if BINDING.get("runtime_authorized") is not True or BINDING.get("rebind_required") is not False:
        emit("binding_invalid", reason="actual static binding is not runtime authorization; root review and exclusive execution window required")
        return 125
    if not BINDING.get("root_scope_reviewed") or not BINDING.get("compiler_cache_preflight"):
        emit("binding_invalid", reason="no separately reviewed semantic scope/cache preflight")
        return 125
    assert BINDING["controller_version"] == 2 and BINDING["outer_evidence_timeout_ms"] == 2147483647
    for name, expected in BINDING["runner_files"].items():
        entry = META / name
        assert stat.S_ISREG(entry.lstat().st_mode) and entry.resolve(strict=True) == entry
        assert hashlib.sha256(entry.read_bytes()).hexdigest() == expected
    tools_raw = (META / "tool-manifest.json").read_bytes()
    assert hashlib.sha256(tools_raw).hexdigest() == BINDING["tool_manifest_sha256"]
    tools = json.loads(tools_raw)
    for name in ["cargo", "rustc", "python3", "node"]:
        item = tools[name]
        assert item is not None, "actual compiler identity must be filled in the separately granted window"
        tool = Path(item["invocation"])
        assert str(tool.resolve(strict=True)) == item["realpath"]
        assert hashlib.sha256(tool.resolve(strict=True).read_bytes()).hexdigest() == item["sha256"]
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
    case = BINDING["case_for_fqn"][args[7]]
    scope_path = META / "scopes" / (case + ".json")
    scope_raw = scope_path.read_bytes()
    scope_sha = hashlib.sha256(scope_raw).hexdigest()
    assert scope_sha == BINDING["semantic_scope_files"][case]
    scope = json.loads(scope_raw)
    env_raw = (META / "environment.json").read_bytes()
    assert hashlib.sha256(env_raw).hexdigest() == BINDING["environment_sha256"]
    assert all(os.environ.get(key) == value for key, value in json.loads(env_raw).items())
    output = Path(os.environ["DURIO_MEASUREMENT_EVIDENCE_OUTPUT"])
    assert output.is_absolute() and output.resolve(strict=True) == output and output.is_dir()
    assert output.is_relative_to(Path(BINDING["execution_root"]) / case)
    assert output.stat().st_uid == os.getuid()
    authorization_path = Path(BINDING["root_authorization_path"])
    assert authorization_path.resolve(strict=True) == authorization_path and stat.S_ISREG(authorization_path.lstat().st_mode)
    authorization_raw = authorization_path.read_bytes()
    snapshot_path = output / "root-authorization.json"
    with snapshot_path.open("xb") as stream:
        stream.write(authorization_raw)
    authorization_sha = hashlib.sha256(authorization_raw).hexdigest()
    assert snapshot_path.read_bytes() == authorization_raw
    authorization = json.loads(authorization_raw)
    semantic_sha = validate_authorization(authorization, scope, scope_sha, BINDING, args[7], variant, BINDING["worker_head"])
    blocked_env = [name for name in os.environ if name.startswith("DYLD_") or name in {
        "DURIO_TEST_SUPERVISOR", "RUSTDOCFLAGS", "CARGO_BUILD_TARGET", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER", "RUSTC", "NODE_OPTIONS", "CARGO_BUILD_RUSTFLAGS",
        "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS",
    }]
    if blocked_env:
        emit("binding_invalid", reason="compiler/provider/runtime injection", variable_names=blocked_env)
        return 125
    if shutil.disk_usage(ROOT).free < 4 * 1024 ** 3:
        emit("binding_invalid", reason="less than 4 GiB free before build")
        return 125
    if variant != "baseline" and BINDING["case_for_point"].get(variant) != BINDING["case_for_fqn"].get(args[7]):
        emit("binding_invalid", reason="single point belongs to a different prepared scenario")
        return 125
    emit("source_bound", variant=variant, fqn=args[7], source_pin=STATIC_PIN, worker_head=BINDING["worker_head"],
        semantic_scope_sha256=scope_sha, authorization_semantic_sha256=semantic_sha,
        authorization_snapshot={"path": str(snapshot_path), "sha256": authorization_sha, "bytes": len(authorization_raw)},
        tool_manifest_sha256=BINDING["tool_manifest_sha256"], environment_sha256=BINDING["environment_sha256"])
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    stop = {"requested": False}
    def request_stop(*_):
        stop["requested"] = True
        emit("wrapper_interrupted_invalid")
    signal.signal(signal.SIGTERM, request_stop)
    signal.signal(signal.SIGINT, request_stop)
    started = time.monotonic()
    child_environment = dict(os.environ)
    child_environment.pop("DURIO_MEASUREMENT_EVIDENCE_OUTPUT", None)
    process = subprocess.Popen([tools["cargo"]["invocation"], *args[1:]], cwd=ROOT, env=child_environment)
    current = snapshot(); anchor = current.get(os.getpid()); owned = {}
    initial = current.get(process.pid)
    if anchor and initial and process.pid > 0 and initial["ppid"] == anchor["pid"]:
        owned[process.pid] = {**initial, "cwd": cwd_of(process.pid), "depth": 0}
    emit("command_started", pid=process.pid, cwd=str(ROOT), limit_seconds=LIMIT_SECONDS,
        initial=owned.get(process.pid), wrapper_anchor=anchor,
        identity_source="ps lstart; complete fresh parent/start/cwd chain required for any TERM")
    if not owned:
        return finish_invalid(process, owned, anchor, BINDING, False, stop["requested"], "owned Cargo root identity was not captured")
    while process.poll() is None and not stop["requested"] and time.monotonic() - started < LIMIT_SECONDS:
        collect(owned)
        time.sleep(0.25)
    command_seconds = time.monotonic() - started
    timed_out = not stop["requested"] and command_seconds >= LIMIT_SECONDS
    if timed_out or stop["requested"]:
        return finish_invalid(process, owned, anchor, BINDING, timed_out, stop["requested"], "inner deadline or wrapper interruption")
    current = collect(owned)
    until = time.monotonic() + 3
    while live_owned(owned, current) and time.monotonic() < until:
        time.sleep(0.1)
        current = collect(owned)
    if live_owned(owned, current):
        return finish_invalid(process, owned, anchor, BINDING, False, False, "ordinary Cargo exit left captured processes; no extra cleanup")
    if process.returncode is None or process.returncode < 0:
        return finish_invalid(process, owned, anchor, BINDING, False, False, "Cargo did not exit normally")
    if not runtime_matches() or source_variant() != variant:
        return finish_invalid(process, owned, anchor, BINDING, False, False, "source/runtime drifted during command")
    if authorization_path.read_bytes() != authorization_raw or snapshot_path.read_bytes() != authorization_raw:
        return finish_invalid(process, owned, anchor, BINDING, False, False, "dynamic authorization changed during command")
    if stop["requested"]:
        return finish_invalid(process, owned, anchor, BINDING, False, True, "interrupted during post-command verification")
    emit("command_complete", fqn=args[7], source_variant=variant, exit_code=process.returncode,
        signals_sent=0, authorization_sha256=authorization_sha, authorization_unchanged=True,
        authorization_semantic_sha256=semantic_sha, semantic_scope_sha256=scope_sha,
        command_seconds=command_seconds, elapsed_seconds=time.monotonic() - started,
        captured_positive_pids=sorted(owned))
    return process.returncode

if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, ValueError, KeyError) as error:
        emit("controller_invalid", reason=str(error))
        raise SystemExit(125)
