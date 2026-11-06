"""票 63 剩余归属位点的单 worker 批次；只运行安全的 Review/Restore 合成入口。"""
import hashlib
import importlib.metadata
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import time

W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
FROZEN = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
attrib = json.loads((FROZEN / 'checks/attrib-1d17fb81.json').read_text())
argv = ['cargo', 'test', '-p', 'durio-desktop', '--', 'restore::', 'review::',
        '--test-threads=1', '--color', 'never', '--skip', 'seed_a_settled_batch_for_a_desktop_check']
assert shutil.disk_usage(W).free > 5 * 1024**3
for rel, count in [('apps/desktop/src-tauri/src/restore.rs', 39),
                   ('apps/desktop/src-tauri/src/store/restore.rs', 17),
                   ('apps/desktop/src-tauri/src/host.rs', 2)]:
    source = W / rel
    original = source.read_bytes()
    assert original == subprocess.run(['git', 'show', f'1d17fb81:{rel}'], capture_output=True, check=True).stdout
    sites = [s for s in attrib[rel]['sites'] if s['ticket'] == '63']
    assert len(sites) == count, (rel, sites)
    key = 'store-restore' if '/store/' in rel else source.stem
    out = O / 'checks' / f'mutator-{key}.txt'
    assert not out.exists(), out
    env = dict(os.environ, CARGO_TARGET_DIR=str(W / 'target'), CARGO_INCREMENTAL='0',
               MS_ROOT=str(W), MS_LOG=str(out.with_suffix('.jsonl')), MS_REL=rel,
               MS_MIN_LIMIT='180', MS_LIMIT='900',
               MS_TIMEOUT_REASON='subsecond Rust tests do not budget incremental compilation: minimum 180 seconds, 60x baseline, max 900; timeout/compile error/signal are not assertion kills')
    cmd = [sys.executable, str(O / 'scripts/safe-mutator.py'), '--no-coverage', '--mutate-all',
           '--timeout-factor', '60', '--max-workers', '1', '--lines',
           ','.join(str(n) for n in sorted({s['line'] for s in sites})),
           '--test-command', shlex.join(argv), rel]
    os.utime(source, None)
    start = time.monotonic()
    with out.open('w') as handle:
        handle.write(json.dumps({'head': subprocess.run(['git', 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip(),
                                 'source': rel, 'source_sha256': hashlib.sha256(original).hexdigest(),
                                 'expectedSites': count, 'sites': sites, 'mutatorVersion': importlib.metadata.version('mutator'),
                                 'target': env['CARGO_TARGET_DIR'], 'factor': 60, 'maxWorkers': 1,
                                 'minimumCompileSeconds': 180, 'maxSeconds': 900, 'command': cmd}, ensure_ascii=False) + '\n')
        handle.flush()
        result = subprocess.run(cmd, cwd=W, env=env, stdout=handle, stderr=subprocess.STDOUT)
        assert source.read_bytes() == original, 'mutator changed original source'
        os.utime(source, None)
        handle.write(json.dumps({'finished': True, 'exit': result.returncode,
                                 'seconds': time.monotonic() - start,
                                 'restored_sha256': hashlib.sha256(source.read_bytes()).hexdigest()}) + '\n')
    events = [json.loads(line) for line in out.with_suffix('.jsonl').read_text().splitlines()]
    blocked = [e for e in events if e['event'] == 'BLOCKED']
    print(key, result.returncode, f'{time.monotonic() - start:.0f}s', 'BLOCKED' if blocked else 'finished', flush=True)
    if blocked:
        raise SystemExit(9)
