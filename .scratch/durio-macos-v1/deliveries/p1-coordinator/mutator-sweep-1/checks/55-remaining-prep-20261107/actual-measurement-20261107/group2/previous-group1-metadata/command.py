"""Finite controller v2: explicit root scope, 900s inner poll and captured per-PID TERM only.

Adapted from the previously exercised #61 controller at 021a6d84. The project evidence
runner timer must be 2147483647ms; this wrapper owns the bounded 900s completion path.
No killpg, group signal, SIGKILL, retry queue or cache mutation exists here.
"""
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import signal
import stat
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
META = ROOT / '.measurement55'
LIMIT_SECONDS = 900


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_static(binding):
    for name in ['source', 'runtime', 'tool']:
        assert sha(META / (name + '-manifest.json')) == binding[name + '_manifest_sha256']
    assert sha(META / 'source-map.json') == binding['source_map_sha256']
    assert sha(META / 'environment.json') == binding['environment_sha256']
    for name, expected in binding['runner_files'].items():
        assert sha(META / name) == expected, ('measurement runner drift', name)
    source = json.loads((META / 'source-manifest.json').read_text())
    targets = {}
    for name, expected in source['after'].items():
        path = ROOT / name
        assert not path.is_symlink() and path.is_file()
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
        if name in source['target_files']:
            targets[name] = sha(path)
        else:
            assert sha(path) == expected['sha256'], ('source drift', name)
    variants = [variant for variant, expected in source['variants'].items() if expected == targets]
    assert len(variants) == 1, 'source is not an exact baseline/single-point variant'
    runtime = json.loads((META / 'runtime-manifest.json').read_text())
    base = Path(runtime['root'])
    for name, expected in runtime['files'].items():
        path = base / name
        assert not path.is_symlink() and sha(path) == expected['sha256'], ('runtime drift', name)
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
    for link in runtime['links']:
        path = base / link['path']
        assert path.is_symlink() and os.readlink(path) == link['target']
        assert str(path.resolve(strict=True)) == link['realpath']
    for name in runtime['roots']:
        path = ROOT / name
        assert path.is_symlink() and str(path.resolve(strict=True)) == str(base / name)
    short = json.loads((META / 'short-tmp-identity.json').read_text())
    path = Path(short['path']); current = path.lstat()
    assert not path.is_symlink() and path.is_dir() and str(path.resolve(strict=True)) == short['realpath'] == str(path)
    assert (current.st_dev, current.st_ino, current.st_uid, current.st_gid, stat.S_IMODE(current.st_mode)) == (
        short['device'], short['inode'], short['uid'], short['gid'], short['mode'])
    assert short['mode'] == 0o700 and short['uid'] == os.getuid()
    tools = json.loads((META / 'tool-manifest.json').read_text())
    for key in ['cargo', 'rustc', 'python3']:
        path = Path(tools[key]['invocation'])
        assert str(path.resolve(strict=True)) == tools[key]['realpath'] and sha(path.resolve(strict=True)) == tools[key]['sha256']
    return variants[0], tools


def emit(event, **fields):
    print(json.dumps({'measurement55_controller': event, **fields}, ensure_ascii=False), flush=True)


def snapshot():
    raw = subprocess.check_output(['/bin/ps', '-axo', 'pid=,ppid=,lstart=,stat='], text=True)
    found = {}
    for line in raw.splitlines():
        parts = line.split()
        if len(parts) == 8:
            pid, ppid = int(parts[0]), int(parts[1])
            found[pid] = {'pid': pid, 'ppid': ppid, 'start': ' '.join(parts[2:7]), 'stat': parts[7]}
    return found


def cwd_of(pid):
    result = subprocess.run(['/usr/sbin/lsof', '-a', '-p', str(pid), '-d', 'cwd', '-Fn'], capture_output=True, text=True)
    paths = [line[1:] for line in result.stdout.splitlines() if line.startswith('n')]
    return paths[0] if len(paths) == 1 else None


def same_start(prior, current):
    return current is not None and current['pid'] == prior['pid'] and current['start'] == prior['start'] and not current['stat'].startswith('Z')


def inside_allowed(cwd, binding):
    if not cwd:
        return False
    path = Path(cwd)
    return any(path == root or path.is_relative_to(root) for root in [ROOT, Path(binding['target_dir']), Path(binding['short_tmp'])])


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


def main():
    binding = json.loads((META / 'binding.json').read_text())
    if binding.get('runtime_authorized') is not True or not binding.get('sole_rust_lease') or not binding.get('compiler_cache_preflight'):
        emit('execution_refused', reason='static preparation is not root authorization or a sole Rust lease')
        return 125
    assert binding['controller_version'] == 2 and binding['outer_evidence_timeout_ms'] == 2147483647
    argv = sys.argv[1:]
    assert len(argv) == 14
    assert argv[:7] == ['cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--message-format=json']
    assert argv[7] in binding['exact_fqns'].values()
    assert argv[8:] == ['--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    assert Path.cwd().resolve() == ROOT
    actual_head = subprocess.check_output(['/usr/bin/git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    assert actual_head == binding['receipt_head'], 'actual parent Git HEAD differs from the receipt seal'
    variant, tools = verify_static(binding)
    if variant != 'baseline':
        row = next(row for row in json.loads((META / 'source-map.json').read_text())['rows'] if row['id'] == variant)
        assert row['fqn'] == argv[7], 'single point belongs to another exact case'
    authorization_bytes = Path(binding['root_authorization_path']).read_bytes()
    authorization = json.loads(authorization_bytes)
    assert authorization.get('runtime_authorized') is True and authorization.get('exclusive_target_window') is True
    assert authorization.get('source_pin') == binding['source_pin'] and authorization.get('receipt_head') == actual_head
    assert authorization.get('sole_rust_lease') == binding['sole_rust_lease']
    assert authorization.get('source_manifest_sha256') == binding['source_manifest_sha256']
    assert authorization.get('runtime_manifest_sha256') == binding['runtime_manifest_sha256']
    assert argv[7] in authorization.get('authorized_fqns', []) and variant in authorization.get('authorized_variants', [])
    forbidden = {'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTDOCFLAGS', 'RUSTC_WRAPPER',
        'RUSTC_WORKSPACE_WRAPPER', 'RUSTC', 'CARGO_BUILD_TARGET', 'NODE_OPTIONS', 'DURIO_TEST_SUPERVISOR',
        'CARGO_BUILD_RUSTFLAGS', 'CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS'}
    assert not any(name in forbidden or name.startswith('DYLD_') for name in os.environ), 'unbound compiler/runtime injection'
    assert shutil.disk_usage(ROOT).free >= 4 * 1024**3, 'less than 4GiB before this new build; resource gate'
    env = dict(os.environ); env.update(json.loads((META / 'environment.json').read_text())); env.pop('NODE_TEST_CONTEXT', None)
    emit('source_bound', source_pin=binding['source_pin'], receipt_head=actual_head, variant=variant,
        fqn=argv[7], authorization_sha256=hashlib.sha256(authorization_bytes).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    stop = {'requested': False}
    def request_stop(*_):
        stop['requested'] = True
        emit('wrapper_interrupted_invalid')
    signal.signal(signal.SIGTERM, request_stop)
    signal.signal(signal.SIGINT, request_stop)
    started = time.monotonic()
    process = subprocess.Popen([tools['cargo']['invocation'], *argv[1:]], cwd=ROOT, env=env)
    current = snapshot(); anchor = current.get(os.getpid()); owned = {}
    initial = current.get(process.pid)
    if anchor and initial and process.pid > 0 and initial['ppid'] == anchor['pid']:
        owned[process.pid] = {**initial, 'cwd': cwd_of(process.pid), 'depth': 0}
    emit('command_started', pid=process.pid, cwd=str(ROOT), limit_seconds=LIMIT_SECONDS,
        initial=owned.get(process.pid), wrapper_anchor=anchor, identity_source='ps lstart; fresh parent/start/cwd is required for any TERM')
    if not owned:
        return finish_invalid(process, owned, anchor, binding, False, stop['requested'], 'owned Cargo root identity was not captured')
    while process.poll() is None and not stop['requested'] and time.monotonic() - started < LIMIT_SECONDS:
        collect(owned); time.sleep(0.25)
    command_seconds = time.monotonic() - started
    timed_out = not stop['requested'] and command_seconds >= LIMIT_SECONDS
    if timed_out or stop['requested']:
        return finish_invalid(process, owned, anchor, binding, timed_out, stop['requested'], 'inner deadline or wrapper interruption')
    current = collect(owned); until = time.monotonic() + 3
    while live_owned(owned, current) and time.monotonic() < until:
        time.sleep(0.1); current = collect(owned)
    if live_owned(owned, current):
        return finish_invalid(process, owned, anchor, binding, False, False, 'ordinary Cargo exit left captured processes; no extra cleanup')
    if process.returncode is None or process.returncode < 0:
        return finish_invalid(process, owned, anchor, binding, False, False, 'Cargo did not exit normally')
    after_variant, _ = verify_static(binding)
    assert after_variant == variant, 'source variant drifted during the command'
    if stop['requested']:
        return finish_invalid(process, owned, anchor, binding, False, True, 'interrupted during post-command verification')
    emit('command_complete', fqn=argv[7], source_variant=variant, exit_code=process.returncode,
        signals_sent=0, command_seconds=command_seconds, elapsed_seconds=time.monotonic() - started,
        captured_positive_pids=sorted(owned))
    return process.returncode


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (AssertionError, OSError, ValueError, KeyError) as error:
        emit('controller_invalid', reason=str(error))
        sys.exit(125)
