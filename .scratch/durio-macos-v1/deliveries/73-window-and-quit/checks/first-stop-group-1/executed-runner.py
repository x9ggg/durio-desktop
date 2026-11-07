#!/usr/bin/env python3
"""Run the root-approved first-stop GREEN/control with fail-closed source/runtime guards."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'AGENTS.md').is_file())
BASE = Path(__file__).resolve().parents[1]
PACKET = BASE / 'host-first-stop-green-1'
BINDING = json.loads((PACKET / 'binding.json').read_text())
RUNTIME = BASE / 'checks/admission-green-preflight-1'
CODES = json.loads((RUNTIME / 'dependency-code-binding.json').read_text())
LINKS = json.loads((RUNTIME / 'dependency-links.json').read_text())
OUT = BASE / 'checks/first-stop-group-1'
assert not OUT.exists()
OUT.mkdir()
shutil.copy2(__file__, OUT / 'executed-runner.py')
NODE = ROOT / 'apps/desktop/sidecars/node/bin/node'
ENV = {**os.environ, 'PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN': 'error', 'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0', 'RUST_TEST_THREADS': '1'}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def guard(label, processes=False):
    available = os.statvfs(ROOT).f_bavail * os.statvfs(ROOT).f_frsize
    source = [name for name, entry in BINDING['files'].items() if digest(ROOT / name) != entry['sha256']]
    code = [name for name, entry in CODES.items() if digest(ROOT / name) != entry['sha256']]
    links = [name for name, target in LINKS.items() if not (ROOT / name).is_symlink() or os.readlink(ROOT / name) != target]
    inject = [key for key in os.environ if key.startswith(('DYLD_', 'DURIO_', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER', 'CARGO_TARGET_DIR'))]
    record = {'at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'availableBytes': available, 'sourceFiles': len(BINDING['files']), 'sourceMismatch': source, 'dependencyCodeFiles': len(CODES), 'dependencyChanges': code, 'dependencyLinks': len(LINKS), 'linkChanges': links, 'injectionKeys': inject, 'nodeSha256': digest(NODE)}
    if processes:
        ps = subprocess.run(['ps', '-axo', 'pid=,ppid=,comm='], capture_output=True, text=True, check=True)
        active = []
        for line in ps.stdout.splitlines():
            parts = line.strip().split(None, 2)
            if len(parts) == 3 and (Path(parts[2]).name in ['cargo', 'rustc', 'rustdoc'] or str(ROOT / 'target') in parts[2]):
                active.append(line.strip())
        handles = subprocess.run(['lsof', '-nP', '+D', str(ROOT / 'target')], capture_output=True, text=True)
        record.update(rustOrTargetExecutors=active, targetHandlesExit=handles.returncode, targetHandles=handles.stdout, targetHandlesStderr=handles.stderr)
    (OUT / (label + '.json')).write_text(json.dumps(record, indent=2) + '\n')
    assert available >= 4 * 2**30, ('below new-build margin', available)
    assert not source and not code and not links and not inject, record
    assert record['nodeSha256'] == BINDING['fixedNode']['sha256']
    if processes:
        assert not active and handles.returncode == 1 and not handles.stdout and not handles.stderr, record
    print(json.dumps({'guard': label, 'availableBytes': available, 'sources': len(BINDING['files']), 'dependencyFiles': len(CODES), 'links': len(LINKS), 'pass': True}), flush=True)


def preserve_and_invalidate():
    backup = ROOT / 'target/first-stop-green-preserved-20261107-1'
    assert not backup.exists()
    desktop = ROOT / 'target/debug/.fingerprint/durio-desktop-3dc79e5bfb07947a'
    protocol = ROOT / 'target/debug/.fingerprint/durio-protocol-b8346d533442dfe0'
    desktop_dep = ROOT / 'target/debug/deps/durio_desktop-3dc79e5bfb07947a.d'
    protocol_dep = ROOT / 'target/debug/deps/durio_protocol-b8346d533442dfe0.d'
    assert 'lifecycle.rs' not in desktop_dep.read_text()
    assert 'lifecycle.rs' not in protocol_dep.read_text()
    paths = list(desktop.iterdir()) + list(protocol.iterdir()) + [desktop_dep, protocol_dep, ROOT / 'target/debug/deps/durio_desktop-3dc79e5bfb07947a']
    paths += sorted((ROOT / 'target/debug/deps').glob('libdurio_protocol-b8346d533442dfe0.*'))
    manifest = {}
    for source in paths:
        assert source.is_file() and not source.is_symlink()
        rel = source.relative_to(ROOT / 'target')
        dest = backup / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(['cp', '-c', '-p', str(source), str(dest)], check=True)
        assert digest(source) == digest(dest)
        assert source.stat().st_mode == dest.stat().st_mode
        manifest[str(source.relative_to(ROOT))] = {'sha256': digest(source), 'bytes': source.stat().st_size, 'mode': source.stat().st_mode & 0o777, 'backup': str(dest.relative_to(ROOT))}
    receipt = {'at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'reason': 'selected normal desktop/protocol dep-info comes from57 source without73 lifecycle; exact two local fingerprint directories invalidated after verified byte/mode backups; executable, .d, protocol rlib/rmeta also physically preserved. Libraries and original executable remain, no clean/external dependencies/platform touched.', 'files': manifest, 'invalidated': [str(desktop.relative_to(ROOT)), str(protocol.relative_to(ROOT))]}
    (OUT / 'cache-preservation.json').write_text(json.dumps(receipt, indent=2) + '\n')
    for directory in [desktop, protocol]:
        for path in directory.iterdir():
            assert str(path.relative_to(ROOT)) in manifest
            path.unlink()
        directory.rmdir()
    print(json.dumps({'preservedFiles': len(manifest), 'invalidatedFingerprintDirectories': 2}), flush=True)


def evidence(name, plan):
    guard('before-' + name)
    destination = OUT / name
    process = subprocess.run([str(NODE), 'scripts/agent-checks/evidence.mjs', 'run', str(PACKET / 'plans' / plan), str(destination)], cwd=ROOT, env=ENV)
    receipt = json.loads((destination / 'receipt.json').read_text())
    assert all(digest(destination / name) == sha for name, sha in receipt['artifacts'].items())
    assert receipt['inputs'] == receipt['inputsAfter']
    assert all(receipt['inputs'][name] == entry['sha256'] for name, entry in BINDING['files'].items())
    assert process.returncode == 0 and receipt['verdict'] == 'PASS', receipt['verdict']
    print(json.dumps({'run': name, 'verdict': receipt['verdict'], 'tests': receipt['tests']}), flush=True)
    return destination


guard('preflight', True)
preserve_and_invalidate()
listing = evidence('list-1', 'first-stop-list.json')
name = json.loads((PACKET / 'plans/first-stop-green.json').read_text())['expectedTests'][0]
assert (listing / 'stdout.txt').read_text().splitlines().count(name + ': test') == 1
local = []
worker = None
for line in (listing / 'stdout.txt').read_text().splitlines():
    try:
        artifact = json.loads(line)
    except ValueError:
        continue
    if artifact.get('reason') != 'compiler-artifact' or artifact['target']['name'] not in ['durio-desktop', 'durio_protocol', 'durio_platform', 'durio_supervisor']:
        continue
    local.append({key: artifact.get(key) for key in ['package_id', 'manifest_path', 'target', 'profile', 'features', 'filenames', 'executable', 'fresh']})
    assert Path(artifact['manifest_path']).is_relative_to(ROOT)
    if artifact['target']['name'] == 'durio-desktop' and artifact['profile']['test']:
        worker = Path(artifact['executable'])
assert worker and worker.is_file()
subprocess.run(['cp', '-c', '-p', str(worker), str(OUT / 'worker')], check=True)
worker_hash = digest(worker)
assert digest(OUT / 'worker') == worker_hash
(OUT / 'worker-binding.json').write_text(json.dumps({'worker': str(worker), 'sha256': worker_hash, 'sourceBindingSha256': digest(PACKET / 'binding.json'), 'localArtifacts': local, 'qualification': 'new first-stop artifact list only; review-control exact list qualification reused; archived worker retained but tests run original target profile with normal supervisor_program'}, indent=2) + '\n')
evidence('first-stop-green', 'first-stop-green.json')
assert digest(worker) == worker_hash
evidence('review-control-green', 'review-control-green.json')
assert digest(worker) == worker_hash
(OUT / 'summary.json').write_text(json.dumps({'greenCount': 2, 'workerSha256': worker_hash, 'sourceFiles': len(BINDING['files']), 'qualification': 'only authorized first-stop GREEN and original review/cancel control; Ready test not applied by this script; no full/native'}, indent=2) + '\n')
