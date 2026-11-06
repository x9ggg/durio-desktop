"""Audit exact expiry-record-failure receipts and the independently reviewed source/resource proof."""
import hashlib
import json
from pathlib import Path
import re

HEAD = '721ae547d43d4a3b73355fa5969adfce592d52a5'
SCOPE = 'expiry-record-failure'
TEST = 'run_manager::tests::approvals::measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch'
O = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def review(name, report=None):
    folder = O / 'runs' / SCOPE / name
    receipt = json.loads((folder / 'receipt.json').read_text())
    stdout = (folder / 'stdout.txt').read_text()
    stderr = (folder / 'stderr.txt').read_text()
    baseline = json.loads((O / 'plans' / (SCOPE + '.baseline.json')).read_text())
    expected = json.loads((O / 'plans' / (SCOPE + ('.mutant.json' if report else '.baseline.json'))).read_text())
    checks = {
        'artifacts_match': all(sha(folder / p) == v for p, v in receipt['artifacts'].items()),
        'fixed_real_git_head': receipt['git']['head'] == HEAD,
        'exact_frozen_plan': receipt['plan'] == expected,
        'same_argv_inputs_env_scope': all(receipt['plan'][k] == baseline[k] for k in ['argv', 'inputs', 'expectedTests', 'environment', 'timeoutMs']),
        'one_exact_target': set(receipt['tests']) == {TEST},
        'inputs_stable': receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None,
        'normal_process': receipt['process']['signal'] is None and not receipt['process']['timedOut'] and receipt['process']['error'] is None,
    }
    lines = stdout.splitlines()
    sections = []
    for i, line in enumerate(lines):
        if line != f'---- {TEST} stdout ----': continue
        end = i + 1
        while end < len(lines) and not re.match(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', lines[end]): end += 1
        sections.append(lines[i + 1:end])
    captured = sections[0] if len(sections) == 1 else []
    proof = [line for line in captured if line.startswith('measurement_approval_fixture_complete:')]
    checks['single_target_captured_proof'] = len(sections) == 1 and len(proof) == 1
    fields = ['after_fx_shutdown=true', 'all_runs_terminal=true', 'no_inflight_attempts=true', 'no_terminals=true', 'commands_allowlisted=true', 'tool_states_observed=true', 'all_dispatched_collected_unforced=true', 'registered_supervisors_not_live=true', 'supervisor_wait_signal_count=0', 'extra_pid_cleanup=false']
    checks['all_new_resource_fields'] = len(proof) == 1 and all(field in proof[0] for field in fields)
    match = re.search(r'dispatched_tool_count=(\d+) ', proof[0]) if proof else None
    dispatched = int(match.group(1)) if match else None
    persistent = [line for line in captured if line.startswith('measurement_approval_persistent_snapshot:')]
    supervisors = [line for line in captured if line.startswith('measurement_approval_supervisor_observation:')]
    checks['persistent_tool_facts_saved'] = bool(persistent)
    checks['dispatch_count_saved'] = dispatched is not None
    checks['positive_collected_and_exit_observations'] = dispatched == 0 or (bool(supervisors) and any('process=None' in line for line in supervisors) and any('collection: Some(Collected { forced: false })' in line for line in persistent) and 'not_live=true' in proof[0])
    checks['zero_dispatch_independent_facts'] = dispatched != 0 or ('no_dispatch_snapshot=Some(true)' in proof[0] and 'supervisor_exits=[]' in proof[0])
    invalid = ['measurement_approval_fixture_invalid:', 'measurement_fixture_invalid:', '"measurement14": "command_invalid"', 'private_tmp_invalid', 'runtime_dependency_invalid', 'wrapper_interrupted_invalid', 'run did not finish:']
    checks['no_invalid_or_wait_timeout'] = not any(marker in stdout + stderr for marker in invalid)
    events = []
    for line in lines:
        if not line.startswith('{'): continue
        try: item = json.loads(line)
        except json.JSONDecodeError: continue
        if 'measurement14' in item: events.append(item)
    complete = [e for e in events if e['measurement14'] == 'command_complete']
    checks['command_complete_no_extra_recovery'] = len(events) == 2 and events[0]['measurement14'] == 'command_started' and len(complete) == 1 and complete[0].get('signals_sent') == 0 and complete[0].get('exit_code') == receipt['process']['exitCode']
    comparison = json.loads(Path(report).read_text()) if report else None
    if report:
        checks['compare_failed_target_matches'] = comparison['verdict'] != 'KILLED' or (comparison['killedBy'] == [TEST] and receipt['verdict'] == 'TEST_FAILED' and receipt['tests'] == {TEST: 'failed'})
        decision = comparison['verdict'] if all(checks.values()) else 'INVALID'
    else:
        checks['passing_positive_baseline_or_restore'] = receipt['verdict'] == 'PASS' and receipt['tests'] == {TEST: 'passed'} and receipt['process']['exitCode'] == 0 and dispatched == 0
        common = {k: v for k, v in checks.items() if k != 'passing_positive_baseline_or_restore'}
        failed_business_baseline = (name == 'baseline' and all(common.values()) and receipt['verdict'] == 'TEST_FAILED' and receipt['tests'] == {TEST: 'failed'} and receipt['process']['exitCode'] == 101 and dispatched == 0)
        decision = 'PASS' if all(checks.values()) else ('BASELINE_FAILED_NEEDS_REVIEW' if failed_business_baseline else 'INVALID')
    result = {'name': name, 'receipt_sha256': sha(folder / 'receipt.json'), 'receipt_verdict': receipt['verdict'], 'measurement_decision': decision, 'startedAt': receipt['startedAt'], 'finishedAt': receipt['finishedAt'], 'real_git_head': receipt['git']['head'], 'tests': receipt['tests'], 'checks': checks, 'dispatched_tool_count': dispatched, 'fixture_proof': proof, 'persistent_snapshots': persistent, 'supervisor_observations': supervisors, 'outer_events': events, 'report_sha256': sha(report) if report else None, 'compare_verdict': comparison['verdict'] if comparison else None, 'killedBy': comparison.get('killedBy') if comparison else None}
    destination = Path(__file__).parent / (name + '.review.json')
    assert not destination.exists(), 'preserve prior audit'
    destination.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    return result


if __name__ == '__main__':
    import sys
    result = review(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
    print(json.dumps({k: v for k, v in result.items() if k not in ['fixture_proof', 'persistent_snapshots', 'supervisor_observations']}, ensure_ascii=False))
    raise SystemExit(0 if result['measurement_decision'] in {'PASS', 'KILLED'} else 1)
