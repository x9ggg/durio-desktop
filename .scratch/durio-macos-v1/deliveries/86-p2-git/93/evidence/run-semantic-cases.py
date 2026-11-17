"""Critical data-flow/string mutations in private overlays, one heavy command at a time."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import time
import uuid

ROOT = Path('/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging')
OUT = Path('/Users/nineofour/Durio-artifacts/p2-git-86/93')
kind, tag = sys.argv[1:3]
wanted = set(sys.argv[3:])
cases = [case for case in json.loads((OUT / 'manual-cases.json').read_text())
         if (case['source'].endswith('.ts')) == (kind == 'ts') and (not wanted or case['id'] in wanted)]
plan = json.loads((OUT / f'mutation-{kind}-plan.json').read_text())


def materialize(path, recursive=True):
    if path.is_symlink():
        linked = path.resolve()
        temporary = path.with_name(path.name + f'.materialized-{os.getpid()}')
        if linked.is_dir():
            subprocess.run(['cp', '-cR', str(linked), str(temporary)], check=True)
        else:
            shutil.copy2(linked, temporary)
        path.unlink()
        temporary.rename(path)
    if recursive and path.is_dir():
        for child in path.iterdir():
            materialize(child)


def run(cwd, source, label):
    while (OUT / 'PAUSE_HEAVY').exists():
        time.sleep(1)
    if shutil.disk_usage(ROOT).free < 4 * 1024**3:
        raise RuntimeError('DISK_BELOW_4_GIB: notify coordinator; no cleanup')
    runs = OUT / f'mutation-{kind}-runs'
    before = set(runs.glob('*/receipt.json'))
    with (OUT / f'manual-{label}-{tag}.log').open('w') as stream:
        result = subprocess.run([str(ROOT / 'scripts/agent-checks/heavy.sh'), 'python3',
                                 str(OUT / 'run-mutation-isolated.py'), source],
                                cwd=cwd, stdout=stream, stderr=subprocess.STDOUT)
    created = set(runs.glob('*/receipt.json')) - before
    if len(created) != 1:
        raise RuntimeError(f'missing or ambiguous receipt: {label}')
    receipt = created.pop()
    return result.returncode, receipt


assert cases
status, baseline = run(ROOT, cases[0]['source'], 'baseline-' + kind)
assert status == 0 and json.loads(baseline.read_text())['verdict'] == 'PASS'
records = []
for case in cases:
    worker = ROOT / 'target/mutation-workers' / f"manual-{case['id']}-{uuid.uuid4()}"
    worker.mkdir(parents=True)
    for child in ROOT.iterdir():
        if child.name != 'target':
            (worker / child.name).symlink_to(child, target_is_directory=child.is_dir())
    for relative in plan['inputs']:
        path = worker / relative
        for ancestor in reversed(path.parents):
            if ancestor != worker and worker in ancestor.parents and ancestor.is_symlink():
                materialize(ancestor, recursive=False)
        materialize(path)
    source = worker / case['source']
    original = source.read_text()
    assert original.count(case['old']) == 1, case['id']
    source.write_text(original.replace(case['old'], case['new'], 1))
    started = time.time()
    status, receipt = run(worker, case['source'], case['id'])
    data = json.loads(receipt.read_text())
    comparison = receipt.parent / 'comparison-result.json'
    if data['verdict'] == 'PASS':
        verdict = 'SURVIVED'
    elif comparison.exists() and json.loads(comparison.read_text())['verdict'] == 'KILLED':
        verdict = 'KILLED'
    else:
        verdict = 'INVALID-' + data['verdict']
    records.append({**case, 'worker': str(worker), 'exit': status, 'verdict': verdict,
                    'started': started, 'finished': time.time(), 'receipt': str(receipt)})
    (OUT / f'manual-batches-{kind}-{tag}.json').write_text(json.dumps(records, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'case': case['id'], 'verdict': verdict}), flush=True)
    if verdict != 'KILLED':
        raise SystemExit(3)
    time.sleep(10)
