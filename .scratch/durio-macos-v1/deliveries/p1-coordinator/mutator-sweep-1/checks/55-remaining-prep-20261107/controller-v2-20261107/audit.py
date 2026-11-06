"""Read-only receipt audit: require actual zero-signal controller completion and exact target proof.

A nonzero ordinary Cargo exit with an actual failed target remains a business assertion failure.
Timeout, interruption, signal, compile/scope/drift/fixture failure is INVALID and never K.
"""
import hashlib
import json
from pathlib import Path
import re
import sys


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def target_capture(stdout, fqn):
    lines = stdout.splitlines()
    headers = [i for i, line in enumerate(lines) if line == f'---- {fqn} stdout ----']
    if len(headers) != 1:
        return None
    start = headers[0] + 1
    end = next((i for i in range(start, len(lines))
        if re.match(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', lines[i])), len(lines))
    return lines[start:end]


def audit(bound, case, receipt_file, variant):
    failures = []
    def require(condition, reason):
        if not condition:
            failures.append(reason)
    receipt = json.loads(receipt_file.read_text())
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker'])
    execution = json.loads((worker / '.measurement55/binding.json').read_text())
    info = next(row for row in json.loads((bound / 'source-map.json').read_text())['rows'] if row['case'] == case)
    require(variant in ['baseline', info['id']], 'source variant is outside this exact case')
    source = json.loads((bound / 'source-manifest.json').read_text())
    require(receipt.get('schemaVersion') == 1, 'unknown evidence receipt schema')
    require(receipt['root'] == str(worker), 'receipt was not run from the bound worker')
    require(execution.get('controller_version') == 2 and execution.get('runtime_authorized') is True, 'actual execution lacks the v2 runtime window')
    require(bool(execution.get('receipt_head')) and receipt.get('git', {}).get('head') == execution['receipt_head'], 'receipt Git identity differs from the actual sealed HEAD')
    require(receipt['plan']['expectedTests'] == [info['fqn']], 'scope is not the exact FQN')
    require(receipt['plan']['timeoutMs'] == execution['outer_evidence_timeout_ms'] == 2147483647, 'evidence group timer is not deferred to the maximum')
    require(receipt['plan']['argv'][:3] == [binding['runner_python'], '-B', str(worker / '.measurement55/command.py')], 'plan bypassed the v2 finite controller')
    require(receipt['plan']['phase'] == ('green' if variant == 'baseline' else 'mutant'), 'phase differs from the actual source variant')
    verdict = receipt.get('verdict')
    require(verdict in ['PASS', 'TEST_FAILED'], 'timeout/compile/zero-match/source/runner failure is INVALID')
    require(receipt.get('tests') == {info['fqn']: 'passed' if verdict == 'PASS' else 'failed'}, 'zero, extra or ambiguous test match')
    require(receipt.get('inputs') == receipt.get('inputsAfter') and receipt.get('snapshotError') is None, 'input bytes drifted during execution')
    process = receipt.get('process', {})
    require(not process.get('timedOut') and not process.get('signal') and not process.get('error'), 'outer runner timeout/signal/error occurred')
    for name in ['plan.json', 'stdout.txt', 'stderr.txt']:
        require(sha((receipt_file.parent / name).read_bytes()) == receipt['artifacts'][name], 'artifact changed: ' + name)
    require(json.loads((receipt_file.parent / 'plan.json').read_text()) == receipt['plan'], 'raw plan differs from receipt')
    for name, expected in source['after'].items():
        want = source['variants'][variant][name] if name in source['target_files'] else expected['sha256']
        require(receipt['inputs'].get(name) == want, 'receipt source is not the exact recorded variant: ' + name)
    for name, expected in execution['runner_files'].items():
        require(receipt['inputs'].get('.measurement55/' + name) == expected, 'controller file identity differs: ' + name)
    stdout = (receipt_file.parent / 'stdout.txt').read_text()
    events = []
    for line in stdout.splitlines():
        if not line.startswith('{'):
            continue
        try:
            value = json.loads(line)
        except ValueError:
            continue
        if isinstance(value, dict) and 'measurement55_controller' in value:
            events.append(value)
    require(all(event['measurement55_controller'] in ['source_bound', 'command_started', 'command_complete'] for event in events), 'controller reported refusal, timeout, interruption, drift or invalid state')
    groups = {kind: [event for event in events if event['measurement55_controller'] == kind]
        for kind in ['source_bound', 'command_started', 'command_complete']}
    require(all(len(group) == 1 for group in groups.values()), 'missing/ambiguous source-bound, actual start or normal command_complete')
    completed = None
    if all(len(group) == 1 for group in groups.values()):
        observed, started, completed = [groups[kind][0] for kind in ['source_bound', 'command_started', 'command_complete']]
        require(observed.get('source_pin') == binding['source_pin'] and observed.get('receipt_head') == receipt['git']['head'], 'controller source/Git binding differs')
        require(observed.get('fqn') == completed.get('fqn') == info['fqn'], 'controller completion names another target')
        require(observed.get('variant') == completed.get('source_variant') == variant, 'controller completed another source variant')
        auth_key = '.measurement55/runtime-authorization.json'
        require(observed.get('authorization_sha256') == receipt['inputs'].get(auth_key), 'root authorization was not the snapshotted stage/window scope')
        initial, anchor = started.get('initial') or {}, started.get('wrapper_anchor') or {}
        require(started.get('pid', 0) > 0 and initial.get('pid') == started.get('pid') and bool(initial.get('start')), 'actual Cargo PID/start was not captured')
        require(initial.get('ppid') == anchor.get('pid') and bool(anchor.get('start')) and initial.get('cwd') == str(worker), 'actual root parent/cwd identity was not captured')
        require(started.get('limit_seconds') == 900, 'inner child deadline differs')
        require(completed.get('signals_sent') == 0 and completed.get('exit_code') == process.get('exitCode'), 'actual wrapper exit or signals differ')
        require(isinstance(completed.get('command_seconds'), (int, float)) and 0 <= completed['command_seconds'] < 900, 'normal completion lacks a bounded ordinary child exit')
        require(process.get('exitCode') == 0 if verdict == 'PASS' else isinstance(process.get('exitCode'), int) and process['exitCode'] > 0, 'Cargo/test exit classification differs')
    capture = target_capture(stdout, info['fqn'])
    require(capture is not None, 'missing/ambiguous exact-target output capture')
    capture = capture or []
    require(not any('measurement55_fixture_invalid:' in line for line in capture), 'fixture explicitly reported INVALID')
    proofs = [line[len('measurement55_fixture_complete: '):] for line in capture if line.startswith('measurement55_fixture_complete: ')]
    require(len(proofs) == 1, 'exactly one same-target resource proof is required')
    proof = json.loads(proofs[0]) if len(proofs) == 1 else {}
    require(proof.get('case') == case, 'proof belongs to another case')
    for flag in ['after_fx_shutdown', 'normal_release', 'all_runs_terminal', 'no_inflight_attempts',
        'no_terminals', 'no_holds', 'all_dispatched_collected_unforced', 'registered_fakes_none_running', 'supervisor_tmp_empty']:
        require(proof.get(flag) is True, 'missing normal resource fact: ' + flag)
    require(proof.get('extra_pid_cleanup') is False, 'additional PID cleanup was used')
    for role in ['gateway_identity_ended', 'upstream_identity_ended']:
        value = proof.get(role, {})
        require(value.get('ended') is True and value.get('pid', 0) > 0 and value.get('started_micros', 0) > 0, 'missing owned PID/start: ' + role)
    supervisors = proof.get('supervisor_identities_ended', [])
    require(bool(supervisors), 'no owned self-check Supervisor proof')
    for entry in supervisors:
        identity = entry.get('identity', {})
        require(identity.get('ended') is True and identity.get('pid', 0) > 0 and identity.get('started_micros', 0) > 0, 'missing owned Supervisor PID/start')
    count = proof.get('dispatched_tool_count')
    require(count in [0, 1], 'finite case dispatched an unexpected command count')
    if case == 'missing-node' or count == 0:
        require(count == 0 and proof.get('no_dispatch_snapshot') is True, 'zero dispatch lacks independent side-effect and registration snapshot')
    if count == 1:
        leaders = proof.get('command_identities_ended', [])
        require(len(leaders) == 1 and all(item.get('ended') is True and item.get('pid', 0) > 0 and item.get('started_micros', 0) > 0 for item in leaders), 'actual command identity not normally collected')
    return {'state': 'RESOURCE_ARTIFACT_VALID' if not failures else 'INVALID', 'case': case, 'variant': variant,
        'receipt': str(receipt_file), 'receipt_sha256': sha(receipt_file.read_bytes()), 'verdict': verdict,
        'baseline_usable': not failures and variant == 'baseline' and verdict == 'PASS',
        'classification': 'INVALID' if failures else 'PASSED' if verdict == 'PASS' else 'BUSINESS_ASSERTION_FAILED',
        'normal_command_complete': completed, 'controller_events': events, 'failures': failures, 'resource_proof': proof,
        'limit': 'No K conclusion. A failed unmutated baseline stops the case; require passing baseline/restoration, exact single-point compare and root review of the same-target business failure.'}


def main():
    bound, case, receipt, variant, report = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]).resolve(), sys.argv[4], Path(sys.argv[5]).resolve()
    assert not report.exists(), 'preserve prior audit'
    try:
        result = audit(bound, case, receipt, variant)
    except Exception as error:
        result = {'state': 'INVALID', 'classification': 'INVALID', 'receipt': str(receipt),
            'case': case, 'variant': variant, 'failures': [str(error)], 'never_killed': True}
    report.parent.mkdir(parents=True, exist_ok=True)
    with report.open('x') as stream:
        stream.write(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
    print(json.dumps({'state': result['state'], 'report': str(report), 'failures': result['failures']}, ensure_ascii=False))
    return 1 if result['state'] == 'INVALID' else 0


if __name__ == '__main__':
    sys.exit(main())
