"""对工具不能产生的身份字段/SQL变异，串行运行保存证据；原字节恢复并touch，不使用组信号。"""
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path.cwd().resolve()
BASE = Path(__file__).resolve().parents[1]
SITES = json.loads((BASE / 'scripts/manual-mutants.json').read_text())
selected = set(sys.argv[1:])
PREFIX = os.environ.get('DURIO_PRICE_MUTATION_ROUND', 'manual')
SITES = [site for site in SITES if site['id'] in selected]
assert SITES, 'select explicit mutation ids'
os.environ.update(CARGO_TARGET_DIR=str(ROOT / 'target'), CARGO_INCREMENTAL='0', RUST_TEST_THREADS='4', CARGO_BUILD_JOBS='2')

def write(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + '\n')

def evidence(plan, name):
    file = BASE / 'plans' / (name + '.json')
    write(file, plan)
    out = BASE / 'checks' / name
    result = subprocess.run(['pnpm', 'check:evidence', 'run', str(file), str(out)], cwd=ROOT, capture_output=True)
    (BASE / 'checks' / (name + '.runner.txt')).write_bytes(result.stdout + result.stderr)
    receipt = json.loads((out / 'receipt.json').read_text())
    print(name, receipt['verdict'], flush=True)
    return receipt

plans = {scope: json.loads((BASE / 'plans' / ('green-' + scope + '.json')).read_text()) for scope in {s['scope'] for s in SITES}}
for scope, plan in plans.items():
    assert evidence(plan, PREFIX + '-baseline-' + scope)['verdict'] == 'PASS'
results = []
for site in SITES:
    path = ROOT / site['file']
    original = path.read_bytes()
    source = original.decode()
    assert source.count(site['old']) == 1, site['id']
    mutated = source.replace(site['old'], site['new'])
    name = PREFIX + '-' + site['id']
    (BASE / 'checks' / (name + '.patch')).write_text(''.join(difflib.unified_diff(source.splitlines(True), mutated.splitlines(True), fromfile=site['file'], tofile=site['file'])))
    try:
        path.write_text(mutated)
        receipt = evidence(dict(plans[site['scope']], phase='mutant'), name)
    finally:
        path.write_bytes(original)
        os.utime(path, None)
    assert path.read_bytes() == original
    comparison = {'baseline': str(BASE / 'checks' / (PREFIX + '-baseline-' + site['scope']) / 'receipt.json'),
                  'mutant': str(BASE / 'checks' / name / 'receipt.json'), 'changedInputs': [site['file']],
                  'failureContains': site['failureContains']}
    file = BASE / 'plans' / (name + '-compare.json')
    write(file, comparison)
    report = BASE / 'checks' / (name + '.report.json')
    result = subprocess.run(['pnpm', 'check:evidence', 'compare', str(file), str(report)], cwd=ROOT, capture_output=True)
    (BASE / 'checks' / (name + '.compare.txt')).write_bytes(result.stdout + result.stderr)
    row = dict(site, report=json.loads(report.read_text()), process=receipt['process'], restoredSha256=hashlib.sha256(original).hexdigest())
    results.append(row)
    print(name, row['report']['verdict'], flush=True)
    write(BASE / 'checks' / (PREFIX + '-results-' + '-'.join(sys.argv[1:]) + '.json'), results)
