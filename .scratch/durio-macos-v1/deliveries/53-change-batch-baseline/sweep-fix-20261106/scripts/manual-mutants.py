"""只施加票 53 两个冻结存活操作符；每次比较保留原始证据，最终恢复字节与 mtime。"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[6]
delivery = Path(__file__).resolve().parents[1]
round_name = sys.argv[1] if len(sys.argv) > 1 else None
check_root = delivery / 'checks' / round_name if round_name else delivery / 'checks'
plan_root = delivery / 'plans' / round_name if round_name else delivery / 'plans'
baseline_name = 'baseline' if round_name else 'baseline-corrected'
source = root / 'apps/desktop/src-tauri/src/baseline.rs'
original = source.read_bytes()
sha = lambda data: hashlib.sha256(data).hexdigest()
plan = json.loads((plan_root / f'{baseline_name}.json').read_text())
plan['phase'] = 'mutant'
mutants = [
    ('exact-limit-ge', b'meta.len() > MAX_FILE_BYTES', b'meta.len() >= MAX_FILE_BYTES',
     'exactly 50,000,000 bytes are protected before the command can write'),
    ('ctime-or', b'&& (before.ctime(), before.ctime_nsec())', b'|| (before.ctime(), before.ctime_nsec())',
     'a ctime-only version change blocks the write batch'),
]
for name, *_ in mutants:
    for output in [check_root / name, check_root / f'{name}-report.json', plan_root / f'{name}.json', plan_root / f'{name}-comparison.json']:
        if output.exists():
            raise FileExistsError(f'preserve existing evidence: {output}')
if (check_root / 'restoration.json').exists():
    raise FileExistsError('preserve existing restoration receipt')
results = []
try:
    for name, before, after, diagnosis in mutants:
        assert original.count(before) == 1, name
        assert source.read_bytes() == original, 'input must be restored before each mutation'
        plan_path = plan_root / f'{name}.json'
        plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + '\n')
        source.write_bytes(original.replace(before, after))
        os.utime(source, None)
        outcome = subprocess.run(['pnpm', 'check:evidence', 'run', str(plan_path), str(check_root / name)], cwd=root)
        receipt = check_root / name / 'receipt.json'
        verdict = json.loads(receipt.read_text())['verdict']
        if verdict != 'TEST_FAILED':
            raise RuntimeError(f'{name}: expected attributable test failure, got {verdict}, exit {outcome.returncode}')
        comparison = {
            'baseline': str(check_root / baseline_name / 'receipt.json'),
            'mutant': str(receipt),
            'changedInputs': ['apps/desktop/src-tauri/src/baseline.rs'],
            'failureContains': [diagnosis],
        }
        comparison_path = plan_root / f'{name}-comparison.json'
        comparison_path.write_text(json.dumps(comparison, ensure_ascii=False, indent=2) + '\n')
        report_path = check_root / f'{name}-report.json'
        subprocess.run(['pnpm', 'check:evidence', 'compare', str(comparison_path), str(report_path)], cwd=root, check=True)
        results.append({'name': name, 'sourceSha256': sha(source.read_bytes()), 'report': str(report_path.relative_to(root))})
        source.write_bytes(original)
        os.utime(source, None)
finally:
    source.write_bytes(original)
    os.utime(source, None)
    restored = source.read_bytes()
    record = {'originalSha256': sha(original), 'restoredSha256': sha(restored), 'restored': restored == original, 'mutants': results}
    (check_root / 'restoration.json').write_text(json.dumps(record, ensure_ascii=False, indent=2) + '\n')
    assert restored == original
