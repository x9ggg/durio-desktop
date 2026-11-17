"""One serialized queue of bounded mutator groups, with receipt validation after each group."""
from pathlib import Path
import collections
import hashlib
import json
import shutil
import subprocess
import sys
import time

ROOT = Path('/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging')
OUT = Path('/Users/nineofour/Durio-artifacts/p2-git-86/93')
kind, tag = sys.argv[1:3]
skip = set(int(line) for line in sys.argv[3:])
scope = json.loads((OUT / 'mutation-current-sites.json').read_text())
grouped = collections.defaultdict(list)
for row in scope['changed']:
    target_kind = 'ts' if row['source'].endswith(('.ts', '.tsx')) else ('supervisor' if row['source'].startswith('crates/supervisor/') else 'rust')
    if target_kind == kind and row['line'] not in skip:
        grouped[row['source']].append(row)
records = []
for source, sites in grouped.items():
    lines = sorted(set(row['line'] for row in sites))
    for offset in range(0, len(lines), 4):
        while (OUT / 'PAUSE_HEAVY').exists():
            time.sleep(1)
        selected = lines[offset:offset + 4]
        if shutil.disk_usage(ROOT).free < 4 * 1024**3:
            raise RuntimeError('DISK_BELOW_4_GIB: notify coordinator; no cleanup')
        current = hashlib.sha256((ROOT / source).read_bytes()).hexdigest()
        if current != scope['sources'][source]['currentSha256']:
            raise RuntimeError(f'source changed after the site scan: {source}')
        runs = OUT / f'mutation-{kind}-runs'
        before = set(runs.glob('*/receipt.json'))
        label = f'{kind}-{Path(source).stem}-{selected[0]}-{tag}'
        command = ['scripts/agent-checks/heavy.sh', 'mutator', '--no-coverage', '--mutate-all',
                   '--lines', ','.join(map(str, selected)), '--timeout-factor', '3', '--max-workers', '1',
                   '--verbose', '--test-command', f'python3 {OUT}/run-mutation-isolated.py {source}', source]
        started = time.time()
        with (OUT / f'mutator-{label}.log').open('w') as log:
            result = subprocess.run(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
        snapshot = OUT / f'metrics-{label}'
        shutil.copytree(ROOT / '.metrics', snapshot)
        verdicts = []
        for receipt in sorted(set(runs.glob('*/receipt.json')) - before):
            data = json.loads(receipt.read_text())
            wrapper = json.loads((receipt.parent / 'wrapper.json').read_text())
            if wrapper['originalSha256'] == wrapper['candidateSha256']:
                verdicts.append({'receipt': str(receipt), 'verdict': 'BASELINE-' + data['verdict']})
                continue
            comparison = receipt.parent / 'comparison-result.json'
            if data['verdict'] == 'PASS':
                verdict = 'SURVIVED'
            elif comparison.exists() and json.loads(comparison.read_text())['verdict'] == 'KILLED':
                verdict = 'KILLED'
            else:
                verdict = 'INVALID-' + data['verdict']
            verdicts.append({'receipt': str(receipt), 'verdict': verdict,
                             'candidateSha256': wrapper['candidateSha256']})
        expected = sum(row['line'] in selected for row in sites)
        candidates = [item for item in verdicts if not item['verdict'].startswith('BASELINE-')]
        record = {'source': source, 'lines': selected, 'expectedSites': expected, 'command': command,
                  'started': started, 'finished': time.time(), 'exit': result.returncode,
                  'log': str(OUT / f'mutator-{label}.log'), 'metrics': str(snapshot), 'runs': verdicts}
        records.append(record)
        (OUT / f'mutation-batches-{kind}-{tag}.json').write_text(json.dumps(records, indent=2) + '\n')
        print(json.dumps({'group': label, 'counts': dict(collections.Counter(row['verdict'] for row in verdicts))}), flush=True)
        if len(candidates) != expected or result.returncode not in (0, 3):
            raise RuntimeError(f'incomplete or invalid tool run: {label}')
        if any(item['verdict'].startswith('INVALID') for item in candidates):
            raise RuntimeError(f'invalid candidate: {label}')
        if any(item['verdict'] == 'SURVIVED' for item in candidates):
            raise SystemExit(3)
        time.sleep(10)
