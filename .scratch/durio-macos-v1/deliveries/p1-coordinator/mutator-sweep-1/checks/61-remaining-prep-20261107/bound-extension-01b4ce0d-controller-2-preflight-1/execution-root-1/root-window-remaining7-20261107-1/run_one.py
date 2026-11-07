"""Execute one granted plan and preserve its audit, restoration, and comparison."""

from datetime import datetime, timezone
import json
from pathlib import Path
import subprocess
import sys

from window_controller import control, issued, points


def capture(name, argv, worker, group, stage):
    result = subprocess.run(argv, cwd=worker, capture_output=True)
    control.save(group / f'{stage}.{name}.stdout.txt', result.stdout)
    control.save(group / f'{stage}.{name}.stderr.txt', result.stderr)
    if result.stdout:
        print(result.stdout.decode(errors='replace').rstrip(), flush=True)
    if result.stderr:
        print(result.stderr.decode(errors='replace').rstrip(), file=sys.stderr, flush=True)
    return result.returncode


def review(case, stage, case_root, audit, comparison):
    result = {
        'case': case,
        'stage': stage,
        'audit_state': audit['state'],
        'test_verdict': audit.get('test_verdict'),
        'artifact_sha256': (audit.get('artifact') or {}).get('sha256'),
        'business_facts': audit.get('business_snapshot', {}).get('facts'),
        'comparison_verdict': comparison.get('verdict') if comparison else None,
        'failure_diagnostic': comparison.get('failureContains') if comparison else None,
    }
    if comparison:
        lines = (case_root / (stage + '-1/stdout.txt')).read_text().splitlines()
        for offset, line in enumerate(lines):
            if any(needle in line for needle in comparison['failureContains']) and 'panicked' not in line:
                result['assertion_capture_excerpt'] = lines[offset:offset + 4]
                break
    control.report(control.directory(case) / (stage + '.driver-result.json'), result)


def main(action, case, stage):
    assert action in {'run', 'audit-existing'} and case in control.CASES
    group = control.directory(case)
    case_root = control.EXECUTION / case
    binding = control.read(group / 'activated-binding.json')
    assert (control.META / 'binding.json').read_bytes() == (group / 'activated-binding.json').read_bytes()
    assert (control.META / 'root-authorization.json').read_bytes() == issued(case)
    lease = json.loads(issued(case))
    assert stage in lease['authorized_variants']
    worker = Path(binding['worker_path'])
    plans = control.read(control.BOUND / 'commands.json')
    [entry] = [row for row in plans['commands'] if row['case'] == case and row['stage'] == stage]
    assert entry['fqn'] == lease['authorized_fqns'][0] and entry['cwd'] == str(worker)
    comparison_entry = None
    if stage != 'baseline':
        [comparison_entry] = [row for row in plans['comparisons'] if row['case'] == case and row['point'] == stage]
        assert action == 'run'
        points.main('apply', case, stage)
    elif action == 'run':
        gate = control.read(group / 'before-baseline.json')
        age = (datetime.now(timezone.utc) - datetime.fromisoformat(gate['time_utc'])).total_seconds()
        assert gate['build_allowed'] and 0 <= age <= 90
    if action == 'run':
        capture('execute', entry['command'], worker, group, stage)
    audit_exit = capture('audit', entry['audit_command'], worker, group, stage)
    audit = control.read(case_root / (stage + '.audit.json'))
    comparison = None
    if stage != 'baseline':
        may_restore = audit['state'] == 'RESOURCE_VALID'
        if not may_restore:
            may_restore = control.observe(case, 'before-restore-invalid-' + stage)['resources_clear']
        if may_restore:
            points.main('restore', case, stage)
        if audit_exit == 0 and audit['state'] == 'RESOURCE_VALID' and may_restore:
            capture('compare', comparison_entry['command'], worker, group, stage)
            comparison = control.read(case_root / (stage + '.comparison.json'))
    review(case, stage, case_root, audit, comparison)
    if stage == 'baseline':
        return 0 if audit_exit == 0 and audit['state'] == 'RESOURCE_VALID' and audit['test_verdict'] == 'PASS' else 1
    return 0 if comparison and comparison['verdict'] == 'KILLED' else 1


if __name__ == '__main__':
    raise SystemExit(main(*sys.argv[1:]))
