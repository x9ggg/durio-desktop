"""Disabled resource/artifact audit draft; no mutation verdict is invented here.

Use only after root binds the actual private runtime and grants an exclusive stage.
No process is started, stopped or signalled by this audit.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat

ARCHIVE = Path(__file__).resolve().parent


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def marker(lines, prefix):
    matches = [json.loads(line[len(prefix):]) for line in lines if line.startswith(prefix)]
    require(len(matches) == 1, f'missing or ambiguous target marker: {prefix}')
    return matches[0]


def audit(receipt_path, binding_path, scenario, stage):
    binding = json.loads(binding_path.read_text())
    require(binding.get('runtime_authorized') is True,
        'static preparation has no runtime/artifact-read authorization')
    auth_before_raw = (receipt_path.parent / 'authorization.before.json').read_bytes()
    auth_after_raw = (receipt_path.parent / 'authorization.after.json').read_bytes()
    require(auth_before_raw == auth_after_raw, 'root stage authorization changed during execution')
    authorization = json.loads(auth_before_raw)
    require(authorization.get('runtime_authorized') is True and authorization.get('exclusive_rust_window') is True,
        'separate root stage/window approval is missing')
    require(authorization['stable_binding_sha256'] == sha(binding_path.read_bytes()), 'immutable binding differs from the stage grant')
    require(authorization['archive_directory'] == str(receipt_path.parent), 'authorization originals are not from this evidence directory')
    require(authorization.get('scenario') == scenario and authorization.get('stage') == stage,
        'stage differs from the separately approved root window')
    scope = json.loads((ARCHIVE / 'scope.json').read_text())
    fqn = scope['scenarios'][scenario]['fqn']
    worker = Path(binding['worker'])
    target = Path(binding['target_dir'])
    raw = receipt_path.read_bytes()
    receipt = json.loads(raw)
    for name in ['plan.json', 'stdout.txt', 'stderr.txt']:
        require(sha((receipt_path.parent / name).read_bytes()) == receipt['artifacts'][name], f'artifact drift: {name}')
    require(json.loads((receipt_path.parent / 'plan.json').read_text()) == receipt['plan'], 'receipt plan drift')
    require(receipt['root'] == str(worker) and receipt['git']['head'] == binding['worker_head'], 'actual worker Git identity differs')
    require(receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None, 'source drift')
    source = json.loads((ARCHIVE / 'source-manifest.json').read_text())
    require(receipt['plan']['inputs'] == list(source['after']) + scope['stable_harness_inputs'], 'immutable harness inputs are missing/extra')
    require(receipt['plan']['expectedTests'] == [fqn], 'exact test differs')
    require('--nocapture' not in receipt['plan']['argv'], 'interleaved output cannot prove target ownership')
    require(receipt['plan']['phase'] == ('mutant' if stage in ['m50', 'm51'] else 'green'), 'phase differs')
    process = receipt['process']
    require(process['signal'] is None and process['error'] is None and process['timedOut'] is False, 'timeout/signal/runner intervention')
    require(receipt['verdict'] in (['PASS', 'TEST_FAILED'] if stage in ['m50', 'm51'] else ['PASS']), 'unusable test result')
    require(receipt['tests'] == {fqn: 'passed' if receipt['verdict'] == 'PASS' else 'failed'}, 'missing/extra/skipped/ambiguous target')
    stdout = (receipt_path.parent / 'stdout.txt').read_text()
    lines = stdout.splitlines()
    headers = [index for index, line in enumerate(lines) if line == f'---- {fqn} stdout ----']
    require(len(headers) == 1, 'missing/ambiguous default-captured exact-target output')
    start = headers[0] + 1
    end = next((index for index in range(start, len(lines)) if re.match(
        r'^(?:---- .+ stdout ----|successes:|failures:|test result:)', lines[index])), len(lines))
    capture = lines[start:end]
    require(not any('measurement56_fixture_invalid:' in line for line in capture), 'fixture/consumption/resource proof invalid')
    business = marker(capture, 'measurement56_business_snapshot: ')
    proof = marker(capture, 'measurement56_fixture_complete: ')
    require(proof.get('after_normal_fx_shutdown') is True and proof.get('extra_pid_cleanup') is False,
        'normal owned shutdown or no-extra-cleanup proof missing')
    require(proof.get('supervisor_tmp_empty') is True, 'Supervisor tmp did not empty')
    for key, value in proof['before_shutdown'].items():
        require(type(value) is int and value == 0, f'active pre-shutdown resource: {key}')
    resources = proof['resource_snapshot']
    for key in ['tool_calls', 'model_requests', 'attempts', 'in_flight_attempts', 'terminals', 'unended_terminal_leaders']:
        require(type(resources[key]) is int and resources[key] == 0, f'unexpected activity: {key}')
    require(len(resources['runs']) == 1 and resources['runs'][0]['id'] == business['run']['id'], 'accepted Run identity differs')
    require(resources['runs'][0]['status']['state'] in ['completed', 'failed', 'aborted'], 'Run is not terminal')
    owned = []
    for key, role in [('owned_gateway', 'Gateway'), ('owned_fake_upstream', 'FakeUpstream'), ('owned_self_check_supervisor', 'ExecutionSupervisor')]:
        item = proof[key]
        require(item['role'] == role and item['ended'] is True and item['owner'], f'owned child proof missing: {key}')
        initial = item['initial']
        for field in ['pid', 'started_micros', 'group']:
            require(type(initial[field]) is int and initial[field] > 0, f'nonpositive actual process identity: {key}/{field}')
        owned.append((initial['pid'], initial['started_micros']))
    require(len(set(owned)) == 3 and proof['self_check_run_id'].startswith('self-check-'), 'owned identities/Hub self-check attribution differ')
    gateway = proof['owned_gateway']['initial']
    require(proof['registered_gateway_before']['pids'] == proof['registered_gateway_after']['pids'] == [gateway['pid']], 'registry not tied to owned Gateway')
    require(proof['registered_gateway_before']['running'] == gateway and proof['registered_gateway_after']['running'] is None, 'registered Gateway not observed live then ended')
    require(business['source_kind'] == 'scripted protocol Gateway, not Pi SDK', 'source overclaim')
    require(business['committed_consumption_seq'] == (3 if scenario == 'live' else 4), 'positive committed consumption boundary missing')
    require(business['observed_prior_ack'] == (2 if scenario == 'live' else 3), 'prior ACK identity differs')
    require(business['observed_prior_ack'] in business['host_acks'], 'prior ACK was not actually observed')
    expected = [[1, 'started'], [2, 'output'], [3, 'finished']]
    if scenario == 'completed':
        expected.append([4, 'output'])
        last = business['actual_gateway_run_frames'][-1]
        require(last == {'seq': 4, 'event': {'type': 'output', 'delta': 'AFTER_FINISH_SENTINEL'}}, 'actual sentinel frame differs')
    require(business['events'] == expected, 'committed frame set differs')
    require(business['tool_calls'] == business['model_requests'] == business['upstream_requests'] == 0, 'new execution/model activity occurred')
    events, artifacts = [], []
    for line in lines:
        if not line.startswith('{'):
            continue
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        if 'measurement56' in item:
            events.append(item)
        if item.get('reason') == 'compiler-artifact':
            artifacts.append(item)
    require([item['measurement56'] for item in events] == ['source_bound', 'command_started', 'command_complete'], 'missing normal wrapper completion or external intervention')
    require(events[0]['source_pin'] == scope['source_pin'] and events[0]['worker_head'] == receipt['git']['head'], 'source/worker seal differs')
    require(events[0]['tool_environment'] == binding['environment'], 'recorded actual tool environment differs')
    require(events[0]['normal_supervisor_entry'] == 'test_support::supervisor_program(); override variables rejected', 'normal Supervisor build entry was not used')
    expected_variant = stage if stage in ['m50', 'm51'] else 'baseline'
    for item in [events[0], events[-1]]:
        require(item['scenario'] == scenario and item['stage'] == stage and item['source_variant'] == expected_variant, 'wrapper stage differs')
        require(item['root_authorization_sha256'] == sha(auth_before_raw)
            and item['stable_binding_sha256'] == authorization['stable_binding_sha256'], 'stage originals/immutable harness hash differ')
    require(events[-1]['signals_sent'] == 0 and events[-1]['exit_code'] == process['exitCode'], 'wrapper intervention/exit differs')
    if receipt['verdict'] == 'TEST_FAILED':
        require(any(scope['scenarios'][scenario]['first_business_diagnostic'] in line for line in capture), 'failure did not reach the predeclared business assertion')
    selected = [item for item in artifacts if item.get('manifest_path') == str(worker / 'apps/desktop/src-tauri/Cargo.toml')
        and item.get('target', {}).get('src_path') == str(worker / 'apps/desktop/src-tauri/src/main.rs')
        and item.get('profile', {}).get('test') is True and item.get('executable')]
    require(len(selected) == 1 and type(selected[0].get('fresh')) is bool, 'selected Cargo test artifact is missing/ambiguous')
    artifact = selected[0]
    executable = Path(artifact['executable'])
    require(executable.is_absolute() and executable.is_relative_to(target) and executable.resolve(strict=True) == executable, 'artifact outside actual target or aliases')
    before = executable.stat()
    require(stat.S_ISREG(before.st_mode) and before.st_uid == os.getuid(), 'actual artifact owner/type differs')
    with executable.open('rb') as stream:
        artifact_sha = hashlib.file_digest(stream, 'sha256').hexdigest()
    after = executable.stat()
    fields = lambda item: (item.st_uid, item.st_dev, item.st_ino, item.st_mtime_ns, item.st_mode, item.st_size)
    require(fields(before) == fields(after), 'artifact changed during SHA measurement')
    # Normal supervisor_program() builds the sibling program from the same selected target/profile.
    # No DURIO_TEST_SUPERVISOR override is accepted. Capture its real bytes before the next build.
    supervisor = executable.parent.parent / 'durio-supervisor'
    require(supervisor.is_relative_to(target) and supervisor.resolve(strict=True) == supervisor,
        'normal Supervisor artifact aliases or escapes the selected target')
    supervisor_before = supervisor.stat()
    require(stat.S_ISREG(supervisor_before.st_mode) and supervisor_before.st_uid == os.getuid(), 'normal Supervisor artifact owner/type differs')
    with supervisor.open('rb') as stream:
        supervisor_sha = hashlib.file_digest(stream, 'sha256').hexdigest()
    supervisor_after = supervisor.stat()
    require(fields(supervisor_before) == fields(supervisor_after), 'normal Supervisor artifact changed during SHA measurement')
    return {'state': 'RESOURCE_VALID', 'scenario': scenario, 'stage': stage, 'exact_fqn': fqn,
        'receipt': str(receipt_path), 'receipt_sha256': sha(raw), 'git': receipt['git'], 'test_verdict': receipt['verdict'],
        'resource_proof': proof, 'business_snapshot': business,
        'artifact': {'executable': str(executable), 'sha256': artifact_sha, 'fresh': artifact['fresh'],
            'owner_uid': before.st_uid, 'device': before.st_dev, 'inode': before.st_ino, 'bytes': before.st_size,
            'mode': stat.S_IMODE(before.st_mode), 'file_identity_unchanged_during_sha': True},
        'normal_supervisor_artifact': {'executable': str(supervisor), 'sha256': supervisor_sha,
            'owner_uid': supervisor_before.st_uid, 'device': supervisor_before.st_dev,
            'inode': supervisor_before.st_ino, 'bytes': supervisor_before.st_size,
            'file_identity_unchanged_during_sha': True,
            'build_entry': 'normal test_support::supervisor_program(); no override',
            'source_manifest_sha256': sha((ARCHIVE / 'source-manifest.json').read_bytes()),
            'provenance_limit': 'Same bound source/toolchain and normal nested Cargo build entry; this post-run file hash does not independently prove cache freshness.'},
        'root_authorization_sha256': sha(auth_before_raw),
        'limitation': 'RESOURCE_VALID only. K needs fresh same-FQN PASS baseline, exact single token, project compare and failure-cause review. No runtime was executed during preparation.'}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('receipt', type=Path)
    parser.add_argument('binding', type=Path)
    parser.add_argument('scenario', choices=['live', 'completed'])
    parser.add_argument('stage', choices=['baseline', 'm50', 'm51', 'restored'])
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    try:
        result = audit(args.receipt, args.binding, args.scenario, args.stage)
    except Exception as error:
        result = {'state': 'INVALID', 'reason': str(error), 'never_killed': True}
    with args.output.open('x') as stream:
        stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'state': result['state'], 'output': str(args.output)}, ensure_ascii=False))
    raise SystemExit(0 if result['state'] == 'RESOURCE_VALID' else 1)
