"""Read-only review of a future receipt; artifact/resource validity is separate from K/S."""
import hashlib
import json
from pathlib import Path
import re
import sys


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def main():
    bound, case, receipt_file, variant, report = Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]).resolve(), sys.argv[4], Path(sys.argv[5]).resolve()
    assert not report.exists(), 'preserve prior audit'
    failures = []
    receipt = json.loads(receipt_file.read_text())
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    execution_binding = json.loads((Path(binding['worker']) / '.measurement55/binding.json').read_text())
    info = next(row for row in json.loads((bound / 'source-map.json').read_text())['rows'] if row['case'] == case)
    source = json.loads((bound / 'source-manifest.json').read_text())
    def require(condition, reason):
        if not condition: failures.append(reason)
    require(receipt['root'] == binding['worker'], 'receipt was not run from the bound worker')
    require(bool(execution_binding.get('receipt_head')) and receipt.get('git', {}).get('head') == execution_binding['receipt_head'], 'receipt Git identity differs from the sealed actual worker HEAD')
    require(receipt['plan']['expectedTests'] == [info['fqn']], 'scope is not the exact FQN')
    require(receipt.get('verdict') in ['PASS', 'TEST_FAILED'], 'timeout/compile/zero-match/source/runner failure is INVALID')
    require(set(receipt.get('tests', {})) == {info['fqn']}, 'zero, extra or ambiguous test match')
    require(receipt.get('inputs') == receipt.get('inputsAfter'), 'input bytes drifted during execution')
    process = receipt.get('process', {})
    require(not process.get('timedOut') and not process.get('signal') and not process.get('error'), 'timeout/signal/runner failure')
    for name, expected in receipt['artifacts'].items():
        require(sha((receipt_file.parent / name).read_bytes()) == expected, 'artifact changed: ' + name)
    for name, expected in source['after'].items():
        want = source['variants'][variant][name] if name in source['target_files'] else expected['sha256']
        require(receipt['inputs'].get(name) == want, 'receipt source is not the exact recorded variant: ' + name)
    stdout = (receipt_file.parent / 'stdout.txt').read_text()
    require('measurement55_fixture_invalid:' not in stdout, 'fixture explicitly reported INVALID')
    proofs = re.findall(r'^measurement55_fixture_complete: (.+)$', stdout, re.MULTILINE)
    require(len(proofs) == 1, 'exactly one resource proof is required')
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
    if case == 'missing-node':
        require(count == 0 and proof.get('no_dispatch_snapshot') is True, 'missing-node lacks independent zero-dispatch proof')
    if count == 0:
        require(proof.get('no_dispatch_snapshot') is True, 'zero dispatch lacks independent side-effect and registration snapshot')
    else:
        leaders = proof.get('command_identities_ended', [])
        require(len(leaders) == 1 and all(item.get('ended') is True and item.get('pid', 0) > 0 and item.get('started_micros', 0) > 0 for item in leaders), 'actual command identity not normally collected')
    result = {'state': 'RESOURCE_ARTIFACT_VALID' if not failures else 'INVALID', 'case': case, 'variant': variant,
        'receipt': str(receipt_file), 'receipt_sha256': sha(receipt_file.read_bytes()), 'verdict': receipt.get('verdict'),
        'failures': failures, 'resource_proof': proof,
        'limit': 'This audit does not conclude K. Require fresh baseline PASS, same-case restored PASS, project compare and root review of the actual same-target failure.'}
    report.parent.mkdir(parents=True, exist_ok=True); report.write_text(json.dumps(result, indent=2, ensure_ascii=False) + '\n')
    print(json.dumps({'state': result['state'], 'report': str(report), 'failures': failures}, ensure_ascii=False))
    return 1 if failures else 0


if __name__ == '__main__':
    sys.exit(main())
