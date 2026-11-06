"""Disabled draft: source/runtime gate and one exact-FQN owned-process watchdog.

Do not run in static preparation. Root must bind a new worker, private dependencies,
private short TMP, actual compiler identity, artifact policy and one exclusive stage.
No group signal or SIGKILL is issued. Every timeout/intervention is INVALID.
"""

import ctypes
import errno
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import stat
import subprocess
import sys
import time

ARCHIVE = Path(__file__).resolve().parent
SCOPE = json.loads((ARCHIVE / 'scope.json').read_text())
PIN = SCOPE['source_pin']
FQNS = {name: item['fqn'] for name, item in SCOPE['scenarios'].items()}
FORBIDDEN_ENV = {
    'DURIO_TEST_SUPERVISOR', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER',
    'RUSTFLAGS', 'RUSTDOCFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CARGO_ENCODED_RUSTDOCFLAGS',
    'CARGO_BUILD_RUSTFLAGS', 'CARGO_BUILD_RUSTC_WRAPPER', 'CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER',
    'LD_PRELOAD', 'LLVM_PROFILE_FILE', 'GCOV_PREFIX', 'GCOV_PREFIX_STRIP',
}
TOOL_ENV_ALLOWLIST = {
    'PATH', 'HOME', 'CARGO_HOME', 'RUSTUP_HOME', 'RUSTUP_TOOLCHAIN', 'RUSTC', 'RUSTDOC',
    'TMPDIR', 'CARGO_TARGET_DIR', 'CARGO_BUILD_JOBS', 'CARGO_INCREMENTAL',
    'RUST_TEST_THREADS', 'CARGO_NET_OFFLINE', 'CARGO_TERM_COLOR',
    'LANG', 'LC_ALL', 'LC_CTYPE', 'TZ', 'TERM', 'SDKROOT', 'DEVELOPER_DIR',
    'MACOSX_DEPLOYMENT_TARGET',
}


def emit(event, **data):
    print(json.dumps({'measurement56': event, **data}, ensure_ascii=False), flush=True)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(file):
    with file.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def regular(file, expected_hash, expected_uid=None):
    require(file.resolve(strict=True) == file and not file.is_symlink(), f'alias in frozen file: {file}')
    before = file.stat()
    require(stat.S_ISREG(before.st_mode) and before.st_uid == (os.getuid() if expected_uid is None else expected_uid), f'file owner/type differs: {file}')
    require(digest(file) == expected_hash, f'frozen bytes differ: {file}')
    after = file.stat()
    require((before.st_dev, before.st_ino, before.st_mtime_ns, before.st_size) ==
        (after.st_dev, after.st_ino, after.st_mtime_ns, after.st_size), f'file changed while hashing: {file}')


def reject_injection(environment, ambient=False):
    forbidden = []
    for name in environment:
        upper = name.upper()
        if (upper in FORBIDDEN_ENV or upper.startswith(('DYLD_', 'CARGO_LLVM_COV_'))
            or (upper.startswith('CARGO_TARGET_') and upper.endswith(('_RUSTFLAGS', '_RUSTC_WRAPPER')))
            or any(word in upper for word in ['API_KEY', 'TOKEN', 'SECRET', 'PASSWORD', 'PASSWD', 'CREDENTIAL', 'AUTHORIZATION', 'PRIVATE_KEY', 'ACCESS_KEY'])
            or upper.startswith(('OPENAI_', 'ANTHROPIC_', 'GEMINI_', 'AZURE_OPENAI_', 'DURIO_MODEL_', 'DURIO_FAKE_UPSTREAM_'))
            or (not ambient and name not in TOOL_ENV_ALLOWLIST)):
            forbidden.append(name)
    require(not forbidden, f'forbidden environment variable names: {sorted(forbidden)}')


def verify_tool_environment(binding, runtime):
    environment = binding['environment']
    reject_injection(environment)
    for name, value in {'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0',
        'RUST_TEST_THREADS': '1', 'CARGO_NET_OFFLINE': 'true'}.items():
        require(environment.get(name) == value, f'fixed tool environment differs: {name}')
    require(all(key in environment for key in ['PATH', 'TMPDIR', 'CARGO_TARGET_DIR']), 'explicit tool environment is incomplete')
    # HOME/CARGO_HOME are optional recorded normal selections, never a fresh/private-home requirement.
    chosen = {name: environment[name] for name in ['HOME', 'CARGO_HOME', 'RUSTUP_HOME', 'RUSTUP_TOOLCHAIN'] if name in environment}
    require(chosen == binding['normal_tool_environment'], 'normal tool/cache selection differs from the stable binding')
    require(binding['cargo_cache_policy'] == 'reuse-bound-normal-cache-no-copy-no-install', 'Cargo cache policy differs')
    compiler = runtime['compiler_identity']
    for name in ['cargo', 'rustc']:
        identity = compiler[name]
        selected = environment.get('RUSTC') if name == 'rustc' else None
        selected = selected or shutil.which(name, path=environment['PATH'])
        require(selected is not None and str(Path(selected).resolve(strict=True)) == identity['realpath'], f'bound {name} selection differs')
        regular(Path(identity['realpath']), identity['sha256'], identity['owner_uid'])
    node = Path(runtime['node_identity']['executable'])
    require(environment['PATH'].split(os.pathsep)[0] == str(node.parent), 'fixed Node PATH prefix differs')
    require(str(Path(shutil.which('node', path=environment['PATH']) or '').resolve(strict=True)) == str(node.resolve(strict=True)), 'Node selected by PATH differs')
    require(compiler['supervisor_entry'] == 'normal test_support::supervisor_program(); no override', 'Supervisor must use the normal build entry')


def verify(binding, authorization):
    require(binding.get('runtime_authorized') is True, 'static preparation is not runtime authorization')
    require(binding.get('source_pin') == PIN and binding.get('rebind_required') is False, 'current source rebind required')
    require(authorization.get('runtime_authorized') is True and authorization.get('exclusive_rust_window') is True, 'no separately approved exclusive Rust/target stage')
    require(binding.get('synthetic_tls_scope_resolved') is True, 'ephemeral test CA scope must be confirmed by root')
    worker = Path(binding['worker']).resolve(strict=True)
    require(worker == Path(binding['worker']) == Path.cwd(), 'actual worker identity differs')
    require(subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=worker, text=True).strip() == binding['worker_head'], 'worker Git seal differs')
    metadata = worker / '.measurement56'
    regular(metadata / 'harness-manifest.json', binding['harness_manifest_sha256'])
    harness = json.loads((metadata / 'harness-manifest.json').read_text())
    for name, expected in harness['files'].items():
        regular(metadata / name, expected)
    regular(metadata / 'source-manifest.json', binding['source_manifest_sha256'])
    manifest = json.loads((metadata / 'source-manifest.json').read_text())
    variant = authorization['source_variant']
    require(variant in ['baseline', 'm50', 'm51'], 'unknown single mutation')
    for name, item in manifest['after'].items():
        expected = manifest['variants'][variant] if name == manifest['target_file'] else item['sha256']
        regular(worker / name, expected)
        require(stat.S_IMODE((worker / name).stat().st_mode) == item['mode'], f'source mode differs: {name}')
    regular(metadata / 'runtime-manifest.json', binding['runtime_manifest_sha256'])
    runtime = json.loads((metadata / 'runtime-manifest.json').read_text())
    require(runtime.get('private_dependency_copy') is True and runtime.get('complete') is True, 'private runtime is unbound/incomplete')
    require(runtime.get('compiler_identity') and runtime.get('node_identity') and runtime.get('python_identity'), 'actual tools are unbound')
    for name, item in runtime['files'].items():
        regular(Path(name), item['sha256'], item.get('owner_uid'))
    for item in runtime['links']:
        link = Path(item['path'])
        require(link.is_symlink() and os.readlink(link) == item['target']
            and str(link.resolve(strict=True)) == item['realpath'], f'runtime link differs: {link}')
    short = Path(binding['short_tmp'])
    identity = binding['short_tmp_identity']
    actual = short.lstat()
    require(short.resolve(strict=True) == short and short.is_dir() and not short.is_symlink(), 'short TMP aliases')
    require((actual.st_uid, actual.st_gid, actual.st_dev, actual.st_ino, stat.S_IMODE(actual.st_mode)) ==
        (os.getuid(), identity['gid'], identity['device'], identity['inode'], 0o700), 'private short TMP identity differs')
    verify_tool_environment(binding, runtime)
    require(binding['environment']['TMPDIR'] == str(short) + '/', 'TMPDIR differs')
    require(binding['environment']['CARGO_TARGET_DIR'] == binding['target_dir'], 'target differs')
    return worker, short, manifest


# Darwin SDK proc_info.h proc_bsdinfo, mirrored from the same public ABI used by
# crates/platform/src/macos.rs. Size and returned byte count must both be exact.
class BsdInfo(ctypes.Structure):
    _fields_ = [(name, ctypes.c_uint32) for name in [
        'flags', 'status', 'xstatus', 'pid', 'ppid', 'uid', 'gid', 'ruid', 'rgid', 'svuid', 'svgid', 'rfu_1'
    ]] + [('comm', ctypes.c_char * 16), ('name', ctypes.c_char * 32)] + [
        (name, ctypes.c_uint32) for name in ['nfiles', 'pgid', 'pjobc', 'e_tdev', 'e_tpgid']
    ] + [('nice', ctypes.c_int32), ('start_sec', ctypes.c_uint64), ('start_usec', ctypes.c_uint64)]


def native_process(pid):
    require(sys.platform == 'darwin' and isinstance(pid, int) and pid > 0, 'positive macOS PID required')
    require(ctypes.sizeof(BsdInfo) == 136, 'proc_bsdinfo ABI size differs')
    library = ctypes.CDLL('/usr/lib/libproc.dylib', use_errno=True)
    call = library.proc_pidinfo
    call.argtypes = [ctypes.c_int, ctypes.c_int, ctypes.c_uint64, ctypes.c_void_p, ctypes.c_int]
    call.restype = ctypes.c_int
    info = BsdInfo()
    ctypes.set_errno(0)
    size = call(pid, 3, 0, ctypes.byref(info), ctypes.sizeof(info))
    if size <= 0 and ctypes.get_errno() == errno.ESRCH:
        return None
    require(size == ctypes.sizeof(info) and info.pid == pid, f'cannot read exact PID identity: {pid}/{ctypes.get_errno()}')
    if info.status == 5:  # SZOMB, same exclusion as Platform::running_process.
        return None
    start = int(info.start_sec) * 1_000_000 + int(info.start_usec)
    require(start > 0, f'PID lacks actual start: {pid}')
    return {'pid': pid, 'ppid': int(info.ppid), 'started_micros': start, 'group': int(info.pgid)}


def same(initial, current):
    return current is not None and initial['pid'] == current['pid'] and initial['started_micros'] == current['started_micros']


def cwd_of(pid):
    result = subprocess.run(['/usr/sbin/lsof', '-a', '-p', str(pid), '-d', 'cwd', '-Fn'], capture_output=True, text=True)
    names = [line[1:] for line in result.stdout.splitlines() if line.startswith('n')]
    return names[0] if len(names) == 1 else None


def collect(owned):
    # Enumerate only pid/ppid; query process arguments, user files and HOME nowhere.
    rows = subprocess.check_output(['/bin/ps', '-axo', 'pid=,ppid='], text=True)
    candidates = [(int(parts[0]), int(parts[1])) for line in rows.splitlines()
        if len(parts := line.split()) == 2]
    changed = True
    while changed:
        changed = False
        for pid, ppid in candidates:
            if pid <= 0 or pid in owned or ppid not in owned:
                continue
            if not same(owned[ppid], native_process(ppid)):
                continue
            process = native_process(pid)
            if process is None or process['ppid'] != ppid:
                continue
            owned[pid] = {**process, 'owner_pid': ppid, 'cwd': cwd_of(pid), 'depth': owned[ppid]['depth'] + 1}
            changed = True
    return {pid: native_process(pid) for pid in owned}


def execute_stage(binding, authorization, stable_binding_sha, authorization_sha):
    worker, short, _ = verify(binding, authorization)
    scenario = authorization['scenario']
    stage = authorization['stage']
    require(stage in ['baseline', 'm50', 'm51', 'restored'] and scenario in FQNS, 'unknown exact stage')
    require(stage != 'm50' or scenario == 'live', 'm50 must use live FQN')
    require(stage != 'm51' or scenario == 'completed', 'm51 must use completed FQN')
    source_variant = 'baseline' if stage in ['baseline', 'restored'] else stage
    require(authorization['source_variant'] == source_variant and authorization['authorized_stages'] == [f'{scenario}.{stage}'], 'stage not independently authorized')
    if stage != 'baseline':
        baseline_path = Path(authorization['baseline_receipt'])
        audit_path = Path(authorization['baseline_audit'])
        baseline_raw = baseline_path.read_bytes()
        baseline = json.loads(baseline_raw)
        baseline_audit = json.loads(audit_path.read_text())
        require(baseline['verdict'] == 'PASS' and baseline['tests'] == {FQNS[scenario]: 'passed'}, 'same-FQN passing baseline required')
        require(baseline['git']['head'] == binding['worker_head'], 'baseline candidate differs')
        require(baseline_audit['state'] == 'RESOURCE_VALID' and baseline_audit['scenario'] == scenario
            and baseline_audit['stage'] == 'baseline' and baseline_audit['receipt_sha256'] == digest(baseline_path), 'fresh complete archived baseline audit required')
        require(baseline_audit['artifact']['sha256'] and baseline_audit['artifact']['file_identity_unchanged_during_sha'] is True, 'baseline actual artifact identity missing')
        for name in ['plan.json', 'stdout.txt', 'stderr.txt']:
            regular(baseline_path.parent / name, baseline['artifacts'][name])
    cargo = ['cargo', 'test', '--offline', '--locked', '-p', 'durio-desktop', '--bin', 'durio-desktop',
        '--message-format=json', FQNS[scenario], '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    require(sys.argv[1:] == cargo, 'argv differs from exact bounded test scope')
    interrupted = {'signal': None}
    for signum in [signal.SIGTERM, signal.SIGINT, signal.SIGHUP]:
        signal.signal(signum, lambda number, _frame: interrupted.update(signal=number))
    emit('source_bound', source_pin=PIN, worker_head=binding['worker_head'], scenario=scenario, stage=stage,
        source_variant=source_variant, stable_binding_sha256=stable_binding_sha,
        root_authorization_sha256=authorization_sha, tool_environment=binding['environment'],
        normal_supervisor_entry='test_support::supervisor_program(); override variables rejected')
    started = time.monotonic()
    process = subprocess.Popen(cargo, cwd=worker, env=binding['environment'], stdin=subprocess.DEVNULL)
    initial = native_process(process.pid)
    require(initial is not None, 'owned Cargo Child lacks initial identity')
    owned = {process.pid: {**initial, 'owner_pid': os.getpid(), 'depth': 0, 'cwd': str(worker)}}
    emit('command_started', owned_cargo=owned[process.pid])
    timed_out = False
    while process.poll() is None and interrupted['signal'] is None:
        collect(owned)
        if time.monotonic() - started >= 900:
            timed_out = True
            break
        time.sleep(0.1)
    current = collect(owned)
    live = [item for pid, item in owned.items() if same(item, current.get(pid))]
    if timed_out or interrupted['signal'] is not None or live:
        sent, blocked = [], []
        roots = [worker, Path(binding['target_dir']), short]
        for old in sorted(live, key=lambda item: item['depth'], reverse=True):
            fresh = native_process(old['pid'])
            fresh_cwd = cwd_of(old['pid']) if same(old, fresh) else None
            safe_cwd = old['cwd'] is not None and any(Path(old['cwd']).is_relative_to(root) for root in roots)
            if not same(old, fresh):
                continue
            if not safe_cwd or fresh_cwd != old['cwd']:
                blocked.append({'initial': old, 'current': fresh, 'current_cwd': fresh_cwd})
                continue
            # Exact positive PID, actual microsecond start, proven descendant chain, twice-observed cwd.
            os.kill(old['pid'], signal.SIGTERM)
            sent.append(fresh)
        until = time.monotonic() + 5
        left = live
        while time.monotonic() < until:
            process.poll()
            current = collect(owned)
            left = [item for pid, item in owned.items() if same(item, current.get(pid))]
            if not left:
                break
            time.sleep(0.1)
        emit('command_invalid', timed_out=timed_out, interrupted=interrupted['signal'], signals_sent=sent, blocked=blocked, left=left)
        return 125, None
    require(process.returncode is not None and process.returncode >= 0, 'Cargo terminated by a signal')
    verify(binding, authorization)
    return process.returncode, {'scenario': scenario, 'stage': stage, 'source_variant': source_variant,
        'exit_code': process.returncode, 'signals_sent': 0, 'elapsed_seconds': time.monotonic() - started,
        'stable_binding_sha256': stable_binding_sha, 'root_authorization_sha256': authorization_sha}


def exclusive_write(path, raw):
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, 'wb') as stream:
        stream.write(raw)


def main():
    location = Path(os.environ.get('DURIO_MEASUREMENT56_BINDING', str(ARCHIVE / 'binding.template.json')))
    stable_raw = location.read_bytes()
    binding = json.loads(stable_raw)
    # Deny before resolving any worker/runtime/target or starting any subprocess.
    require(binding.get('runtime_authorized') is True, 'runtime_authorized=false; root must separately bind and authorize one stage')
    reject_injection(os.environ, ambient=True)
    worker = Path(binding['worker'])
    require(location == worker / '.measurement56/binding.json', 'stable binding must be an immutable harness input')
    auth_path = Path(binding['root_authorization_path'])
    require(auth_path.is_absolute() and auth_path.resolve(strict=True) == auth_path
        and not auth_path.is_relative_to(worker), 'mutable root authorization must be a separate external file')
    auth_stat = auth_path.stat()
    require(stat.S_ISREG(auth_stat.st_mode) and auth_stat.st_uid == os.getuid(), 'root authorization owner/type differs')
    auth_before = auth_path.read_bytes()
    authorization = json.loads(auth_before)
    binding_sha = hashlib.sha256(stable_raw).hexdigest()
    auth_sha = hashlib.sha256(auth_before).hexdigest()
    require(authorization['stable_binding_sha256'] == binding_sha, 'root grant does not bind this immutable harness')
    require(authorization.get('runtime_authorized') is True and authorization.get('exclusive_rust_window') is True,
        'separate root stage/window approval is required')
    require(authorization['source_pin'] == binding['source_pin'] and authorization['worker_head'] == binding['worker_head'], 'root authorization source/candidate differs')
    archive = Path(authorization['archive_directory'])
    archive_root = Path(binding['authorization_archive_root'])
    require(archive.is_absolute() and archive.resolve(strict=True) == archive and archive.is_dir()
        and archive.is_relative_to(archive_root) and not archive.is_relative_to(worker)
        and archive.stat().st_uid == os.getuid(), 'stage authorization archive is not the separate fresh evidence directory')
    exclusive_write(archive / 'authorization.before.json', auth_before)
    try:
        code, completion = execute_stage(binding, authorization, binding_sha, auth_sha)
    finally:
        auth_after = auth_path.read_bytes()
        exclusive_write(archive / 'authorization.after.json', auth_after)
        require(auth_after == auth_before, 'root stage authorization changed during the command')
        require(location.read_bytes() == stable_raw, 'immutable stable binding changed during the command')
    if completion is not None:
        emit('command_complete', **completion)
    return code


if __name__ == '__main__':
    try:
        raise SystemExit(main())
    except Exception as error:
        emit('command_invalid', reason=str(error), never_killed=True)
        raise SystemExit(125)
