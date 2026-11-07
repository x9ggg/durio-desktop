#!/usr/bin/env python3
"""One frozen captured-work stop/refresh GREEN group; no cache edits."""
import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = next(p for p in Path(__file__).resolve().parents if (p / 'AGENTS.md').is_file())
BASE = Path(__file__).resolve().parents[1]
PACKET = BASE / sys.argv[1]
OUT = BASE / 'checks' / sys.argv[2]
assert PACKET.is_dir() and not OUT.exists()
OUT.mkdir()
shutil.copy2(__file__, OUT / 'executed-runner.py')
BINDING = json.loads((PACKET / 'binding.json').read_text())
RUNTIME = BASE / 'checks/admission-green-preflight-1'
CODES = json.loads((RUNTIME / 'dependency-code-binding.json').read_text())
LINKS = json.loads((RUNTIME / 'dependency-links.json').read_text())
NODE = ROOT / 'apps/desktop/sidecars/node/bin/node'
ENV = {**os.environ, 'PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN': 'error', 'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0', 'RUST_TEST_THREADS': '1'}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def guard(label):
    available = os.statvfs(ROOT).f_bavail * os.statvfs(ROOT).f_frsize
    source = [name for name, entry in BINDING['files'].items() if digest(ROOT / name) != entry['sha256']]
    code = [name for name, entry in CODES.items() if digest(ROOT / name) != entry['sha256']]
    links = [name for name, target in LINKS.items() if not (ROOT / name).is_symlink() or os.readlink(ROOT / name) != target]
    inject = [key for key in os.environ if key.startswith(('DYLD_', 'DURIO_', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER', 'CARGO_TARGET_DIR', 'CARGO_PROFILE_'))]
    record = {'at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'availableBytes': available, 'sourceFiles': len(BINDING['files']), 'sourceMismatch': source, 'dependencyCodeFiles': len(CODES), 'dependencyChanges': code, 'dependencyLinks': len(LINKS), 'linkChanges': links, 'injectionKeys': inject, 'nodeSha256': digest(NODE)}
    ps = subprocess.run(['ps', '-axo', 'pid=,ppid=,comm='], capture_output=True, text=True, check=True)
    active = [line.strip() for line in ps.stdout.splitlines() if len(parts := line.strip().split(None, 2)) == 3 and (Path(parts[2]).name in ['cargo', 'rustc', 'rustdoc'] or str(ROOT / 'target') in parts[2])]
    handles = subprocess.run(['lsof', '-nP', '+D', str(ROOT / 'target')], capture_output=True, text=True)
    record.update(rustOrTargetExecutors=active, targetHandlesExit=handles.returncode, targetHandles=handles.stdout, targetHandlesStderr=handles.stderr)
    (OUT / (label + '.json')).write_text(json.dumps(record, indent=2) + '\n')
    assert available >= 4 * 2**30, ('below new-build margin', available)
    assert not source and not code and not links and not inject, record
    assert record['nodeSha256'] == BINDING['fixedNode']['sha256']
    assert not active and handles.returncode == 1 and not handles.stdout and not handles.stderr, record
    print(json.dumps({'guard': label, 'availableBytes': available, 'pass': True}), flush=True)


def evidence(plan_name, name):
    guard('before-' + name)
    destination = OUT / name
    process = subprocess.run([str(NODE), 'scripts/agent-checks/evidence.mjs', 'run', str(PACKET / 'plans' / plan_name), str(destination)], cwd=ROOT, env=ENV)
    receipt = json.loads((destination / 'receipt.json').read_text())
    assert all(digest(destination / key) == sha for key, sha in receipt['artifacts'].items())
    assert receipt['inputs'] == receipt['inputsAfter']
    assert all(receipt['inputs'][name] == entry['sha256'] for name, entry in BINDING['files'].items())
    print(json.dumps({'run': name, 'verdict': receipt['verdict'], 'process': receipt['process'], 'tests': receipt['tests']}), flush=True)
    return destination, process.returncode, receipt


listing, status, receipt = evidence('candidate-list.json', 'list-1')
assert status == 0 and receipt['verdict'] == 'PASS'
first = json.loads((PACKET / 'plans/cancel-new-epoch-green.json').read_text())['expectedTests'][0]
assert (listing / 'stdout.txt').read_text().splitlines().count(first + ': test') == 1
worker = None
local = []
for line in (listing / 'stdout.txt').read_text().splitlines():
    try:
        artifact = json.loads(line)
    except ValueError:
        continue
    if artifact.get('reason') != 'compiler-artifact' or artifact['target']['name'] not in ['durio-desktop', 'durio_protocol', 'durio_platform', 'durio_supervisor']:
        continue
    assert Path(artifact['manifest_path']).is_relative_to(ROOT)
    local.append({key: artifact.get(key) for key in ['package_id', 'manifest_path', 'target', 'profile', 'features', 'filenames', 'executable', 'fresh']})
    if artifact['target']['name'] == 'durio-desktop' and artifact['profile']['test']:
        worker = Path(artifact['executable'])
assert worker and worker.is_file()
subprocess.run(['cp', '-c', '-p', str(worker), str(OUT / 'worker')], check=True)
worker_hash = digest(worker)
assert digest(OUT / 'worker') == worker_hash
(OUT / 'worker-binding.json').write_text(json.dumps({'worker': str(worker), 'sha256': worker_hash, 'sourceBindingSha256': digest(PACKET / 'binding.json'), 'localArtifacts': local, 'qualification': 'three new FQN and six direct original controls retain exact listing qualification; one new artifact list binds current worker'}, indent=2) + '\n')
results = []
for name in ['cancel-new-epoch-green', 'run-tool-review-control', 'model-review-control', 'job-confirm-control', 'terminal-cancel-control', 'unknown-history-control', 'released-history-control']:
    _, status, receipt = evidence(name + '.json', name)
    results.append({'name': name, 'verdict': receipt['verdict'], 'process': receipt['process'], 'tests': receipt['tests']})
    (OUT / 'results.json').write_text(json.dumps(results, indent=2) + '\n')
    assert status == 0 and receipt['verdict'] == 'PASS'
    assert digest(worker) == worker_hash
(OUT / 'summary.json').write_text(json.dumps({'greenCount': len(results), 'workerSha256': worker_hash, 'sourceFiles': len(BINDING['files']), 'results': results, 'qualification': 'only corrected third captured-work stop/refresh GREEN plus six previously unrun directly affected projection/cancel/job controls; first two earlier GREEN retained on unchanged functions/product/runtime, not rerun or reattributed. No additional history-kind/final/allJoin/full/native/commit inference'}, indent=2) + '\n')
