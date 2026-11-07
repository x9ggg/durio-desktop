"""Read-only resource gate for the assigned wire-first window."""

from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys


META = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2-preflight-1')
OUT = Path(__file__).resolve().parent
EXPECTED_LEASE_SHA = 'dbea97e829625a46d829fe73ce64ccac8e4ea9f1953b0b59c4b17c334fe2d421'
MINIMUM_FREE = 4 * 1024 ** 3


def observe(stage):
    binding = json.loads((META / 'binding.json').read_bytes())
    lease_raw = (META / 'root-authorization.json').read_bytes()
    lease_sha = hashlib.sha256(lease_raw).hexdigest()
    lease = json.loads(lease_raw)
    target = Path(binding['target_dir']).resolve(strict=True)
    head = subprocess.check_output(['/usr/bin/git', 'rev-parse', 'HEAD'], cwd=binding['worker_path'], text=True).strip()
    observed = subprocess.run(['/bin/ps', '-axo', 'pid=,ppid=,lstart=,stat=,comm='], capture_output=True, text=True)
    rust = []
    for line in observed.stdout.splitlines():
        parts = line.split(maxsplit=8)
        if len(parts) != 9 or parts[7].startswith('Z'):
            continue
        command = Path(parts[8]).name.lower()
        if command in {'cargo', 'rustc', 'rustdoc', 'rustup', 'sccache'} or command.startswith(('cargo-', 'rustc-')):
            rust.append({'pid': int(parts[0]), 'ppid': int(parts[1]), 'start': ' '.join(parts[2:7]), 'command': parts[8]})
    handles = subprocess.run(['/usr/sbin/lsof', '-nP', '-Fpcn'], capture_output=True, text=True, errors='replace')
    owner = {}
    hits = []
    for line in handles.stdout.splitlines():
        if line.startswith('p'):
            owner = {'pid': line[1:]}
        elif line.startswith('c'):
            owner['command'] = line[1:]
        elif line.startswith('n'):
            path = line[1:].removeprefix('/System/Volumes/Data')
            if path == str(target) or path.startswith(str(target) + '/'):
                hits.append({**owner, 'path': path})
    private = json.loads((META / 'short-tmp-identity.json').read_bytes())
    short = Path(private['actual_path'])
    short_info = short.lstat()
    short_ok = (
        short.resolve(strict=True) == short and stat.S_ISDIR(short_info.st_mode)
        and short_info.st_uid == os.getuid() == private['owner_uid']
        and short_info.st_gid == private['owner_gid'] and short_info.st_dev == private['device']
        and short_info.st_ino == private['inode'] and stat.S_IMODE(short_info.st_mode) == private['mode'] == 0o700)
    entries = sorted(path.name for path in short.iterdir()) if short_ok else []
    blocked = sorted(name for name in os.environ if name.startswith('DYLD_') or name in {
        'DURIO_TEST_SUPERVISOR', 'RUSTDOCFLAGS', 'CARGO_BUILD_TARGET', 'RUSTFLAGS',
        'CARGO_ENCODED_RUSTFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER', 'RUSTC',
        'NODE_OPTIONS', 'CARGO_BUILD_RUSTFLAGS', 'PYTHONPATH', 'PYTHONHOME', 'NODE_PATH',
    } or name.startswith('CARGO_TARGET_') and name.endswith('_RUSTFLAGS'))
    free = {name: shutil.disk_usage(path).free for name, path in [('target', target), ('worker', binding['worker_path']), ('short_tmp', short)]}
    observed_at = datetime.now(timezone.utc)
    issued = datetime.fromisoformat(lease['issued_at_utc'])
    expires = datetime.fromisoformat(lease['expires_at_utc'])
    lease_remaining = (expires - observed_at).total_seconds()
    clear = (observed.returncode == handles.returncode == 0 and not observed.stderr and not handles.stderr
        and not rust and not hits and short_ok and not entries)
    build_allowed = (clear and not blocked and min(free.values()) >= MINIMUM_FREE
        and lease_sha == EXPECTED_LEASE_SHA and head == binding['worker_head'] == lease['worker_head']
        and issued <= observed_at and lease_remaining >= 930)
    return {'stage': stage, 'time_utc': observed_at.isoformat(), 'head': head,
        'source_pin': binding['static_source_pin'], 'target': str(target), 'lease_sha256': lease_sha,
        'lease_remaining_seconds': lease_remaining, 'rust_processes': rust, 'target_handles': hits,
        'ps_exit': observed.returncode, 'ps_stderr': observed.stderr,
        'lsof_exit': handles.returncode, 'lsof_stderr': handles.stderr,
        'short_tmp_identity_unchanged': short_ok, 'short_tmp_entries': entries,
        'blocked_injection_variable_names': blocked, 'free_bytes': free, 'minimum_free_bytes': MINIMUM_FREE,
        'resources_clear': clear, 'build_allowed': build_allowed,
        'runtime_authorized_at_observation': binding['runtime_authorized']}


if __name__ == '__main__':
    [stage] = sys.argv[1:]
    assert stage in {'before-baseline', 'before-rm52', 'before-rm54', 'release'}
    report = observe(stage)
    with (OUT / (stage + '.json')).open('x') as stream:
        json.dump(report, stream, indent=2)
        stream.write('\n')
    print(json.dumps(report, indent=2))
    raise SystemExit(0 if report['resources_clear' if stage == 'release' else 'build_allowed'] else 1)
