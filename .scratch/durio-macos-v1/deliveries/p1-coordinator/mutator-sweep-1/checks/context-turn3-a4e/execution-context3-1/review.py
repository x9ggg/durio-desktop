"""Read-only receipt/proof audit for the separately authorized context3 execution."""
import ast
import hashlib
import json
from pathlib import Path
import re

HEAD = '1ae0f66e5d0594c0627f17a6648b5e70956c8cfb'
TEST = 'run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments'
O = Path(__file__).resolve().parents[1]


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def review(name, comparison=None):
    folder = O / 'runs' / name
    receipt = json.loads((folder / 'receipt.json').read_text())
    output = (folder / 'stdout.txt').read_text()
    errors = (folder / 'stderr.txt').read_text()
    baseline = json.loads((O / 'baseline.plan.json').read_text())
    expected_plan = json.loads((O / ('mutant.plan.json' if comparison else 'baseline.plan.json')).read_text())
    checks = {
        'artifacts_match': all(sha(folder / p) == v for p, v in receipt['artifacts'].items()),
        'fixed_head': receipt['git']['head'] == HEAD,
        'exact_plan': receipt['plan'] == expected_plan,
        'same_argv_scope_inputs': all(receipt['plan'][k] == baseline[k] for k in ['argv', 'inputs', 'expectedTests', 'environment']),
        'single_exact_test': set(receipt['tests']) == {TEST},
        'inputs_stable': receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None,
        'normal_process': receipt['process']['signal'] is None and not receipt['process']['timedOut'] and receipt['process']['error'] is None,
    }
    marker = f'---- {TEST} stdout ----'
    sections = []
    lines = output.splitlines()
    for i, line in enumerate(lines):
        if line != marker:
            continue
        end = i + 1
        while end < len(lines) and not re.match(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', lines[end]):
            end += 1
        sections.append(lines[i + 1:end])
    proof = [line for section in sections for line in section if line.startswith('measurement_fixture_complete:')]
    checks['proof_in_single_target_capture'] = len(sections) == 1 and len(proof) == 1
    checks['fixture_fields'] = bool(proof) and all(field in proof[0] for field in ['after_fx_shutdown=true', 'all_runs_terminal=true', 'no_inflight_attempts=true', 'no_tools=true', 'no_terminals=true', 'extra_pid_cleanup=false'])
    runs = []
    after = []
    registry_recorded = False
    if len(proof) == 1:
        runs_match = re.search(r' runs=(.*?) registered_before=', proof[0])
        registry_match = re.search(r' registered_after=(.*?) extra_pid_cleanup=false$', proof[0])
        if runs_match:
            runs = ast.literal_eval(runs_match.group(1))
        if registry_match:
            registry_recorded = True
            after = ast.literal_eval(registry_match.group(1).replace('true', 'True').replace('false', 'False'))
    checks['two_finite_completed_runs'] = len(runs) == 2 and all(status == 'Completed' for _, status in runs)
    checks['no_live_registered_fake'] = all(pid > 0 and not live for pid, live in after)
    checks['registered_fake_observation_present'] = registry_recorded
    invalid = ['measurement_fixture_invalid', 'command_invalid', 'private_tmp_invalid', 'runtime_dependency_invalid', 'wrapper_interrupted_invalid', 'run did not finish:']
    checks['no_invalid_or_wait_timeout'] = not any(text in output + errors for text in invalid)
    events = []
    for line in lines:
        if line.startswith('{'):
            try:
                event = json.loads(line)
            except json.JSONDecodeError:
                continue
            if 'measurement14' in event:
                events.append(event)
    started = [e for e in events if e['measurement14'] == 'command_started']
    complete = [e for e in events if e['measurement14'] == 'command_complete']
    checks['normal_command_complete_no_extra_cleanup'] = len(events) == 2 and len(started) == 1 and len(complete) == 1 and complete[0].get('signals_sent') == 0 and complete[0].get('exit_code') == receipt['process']['exitCode']
    report = json.loads(Path(comparison).read_text()) if comparison else None
    if comparison:
        measurement = report['verdict'] if all(checks.values()) else 'INVALID'
        checks['compare_same_failed_target'] = report['verdict'] != 'KILLED' or (report['killedBy'] == [TEST] and receipt['tests'][TEST] == 'failed' and receipt['verdict'] == 'TEST_FAILED')
        if not all(checks.values()):
            measurement = 'INVALID'
    else:
        checks['baseline_or_restore_pass'] = receipt['verdict'] == 'PASS' and receipt['tests'] == {TEST: 'passed'} and receipt['process']['exitCode'] == 0
        measurement = 'PASS' if all(checks.values()) else 'INVALID'
    result = {
        'name': name, 'receipt_sha256': sha(folder / 'receipt.json'),
        'receipt_verdict': receipt['verdict'], 'measurement_decision': measurement,
        'startedAt': receipt['startedAt'], 'finishedAt': receipt['finishedAt'],
        'head': receipt['git']['head'], 'tests': receipt['tests'], 'checks': checks,
        'fixture_proof': proof, 'settled_runs': runs, 'registered_after': after,
        'outer_events': events,
        'report_sha256': sha(comparison) if comparison else None,
        'report_verdict': report['verdict'] if report else None,
        'killedBy': report.get('killedBy') if report else None,
    }
    destination = Path(__file__).parent / (name + '.review.json')
    assert not destination.exists(), 'retain any prior review'
    destination.write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    return result


if __name__ == '__main__':
    import sys
    result = review(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
    print(json.dumps(result, ensure_ascii=False))
    raise SystemExit(0 if result['measurement_decision'] in {'PASS', 'KILLED'} else 1)
