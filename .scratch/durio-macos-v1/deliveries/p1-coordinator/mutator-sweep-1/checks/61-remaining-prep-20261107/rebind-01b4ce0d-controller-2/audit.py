"""Audit one completed exact-FQN receipt; never starts a process or sends signals.

Artifact reads are runtime work: use only inside the root's granted target window.
An archived audit retains the artifact SHA from that run, before the next mutation.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import stat
from authorization import validate as validate_authorization

ARCHIVE = Path(__file__).resolve().parent
BINDING = None
WORKER = None
FQN = None
PIN = None
META = None


def bind(binding_path, fqn):
    global BINDING, WORKER, FQN, PIN, META
    META = Path(binding_path).resolve().parent
    BINDING = json.loads(Path(binding_path).read_text())
    WORKER = Path(BINDING["worker_path"])
    PIN = BINDING["static_source_pin"]
    require(fqn in BINDING["exact_fqn_allowlist"], "FQN outside prepared groups")
    FQN = fqn



def sha(data):
    return hashlib.sha256(data).hexdigest()


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def read_receipt(file):
    raw = file.read_bytes()
    receipt = json.loads(raw)
    require(receipt.get('schemaVersion') == 1, 'unknown receipt schema')
    for name in ['plan.json', 'stdout.txt', 'stderr.txt']:
        require(sha((file.parent / name).read_bytes()) == receipt['artifacts'][name], f'artifact changed: {name}')
    require(json.loads((file.parent / 'plan.json').read_text()) == receipt['plan'], 'plan changed')
    return receipt, raw, (file.parent / 'stdout.txt').read_text(), (file.parent / 'stderr.txt').read_text()


def target_capture(stdout):
    lines = stdout.splitlines()
    headers = [i for i, line in enumerate(lines) if line == f'---- {FQN} stdout ----']
    require(len(headers) == 1, 'missing or ambiguous exact-target capture')
    start = headers[0] + 1
    end = next((i for i in range(start, len(lines))
        if re.match(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', lines[i])), len(lines))
    return lines[start:end]


def marker(lines, prefix):
    found = [json.loads(line[len(prefix):]) for line in lines if line.startswith(prefix)]
    require(len(found) == 1, f'missing or ambiguous {prefix}')
    return found[0]


def identity(value):
    require(isinstance(value, dict), 'missing process identity')
    require(isinstance(value.get('pid'), int) and value['pid'] > 0, 'nonpositive process PID')
    require(isinstance(value.get('started_micros'), int) and value['started_micros'] > 0, 'missing process start')


def measured_artifact(artifact):
    binding = json.loads((META / 'binding.json').read_text())
    require(binding['runtime_authorized'] is True, 'artifact read requires granted runtime window')
    target = Path(binding['target_dir'])
    executable = Path(artifact['executable'])
    require(executable.is_absolute() and executable.is_relative_to(target), 'executable outside granted target')
    require(executable.resolve(strict=True) == executable, 'artifact traverses alias or symlink')
    before = executable.stat()
    require(stat.S_ISREG(before.st_mode) and before.st_uid == os.getuid(), 'artifact identity or owner differs')
    with executable.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    after = executable.stat()
    fields = lambda item: (item.st_dev, item.st_ino, item.st_size, item.st_mtime_ns, item.st_mode, item.st_uid)
    require(fields(before) == fields(after), 'artifact changed while hashing')
    return {'executable': str(executable), 'sha256': digest, 'fresh': artifact['fresh'],
        'device': before.st_dev, 'inode': before.st_ino, 'bytes': before.st_size,
        'mode': stat.S_IMODE(before.st_mode), 'owner_uid': before.st_uid,
        'manifest_path': artifact['manifest_path'], 'src_path': artifact['target']['src_path'],
        'file_identity_unchanged_during_sha': True,
        'note': 'Cargo artifact provenance + exact selected binary resource proof + exclusive target window; mtime is recorded only as a drift check, never cache freshness proof.'}


def audit_authorization(file, receipt, bound, complete, variant):
    case = BINDING['case_for_fqn'][FQN]
    scope_path = META / 'scopes' / (case + '.json')
    scope_raw = scope_path.read_bytes(); scope_sha = sha(scope_raw)
    scope_key = str(scope_path.relative_to(WORKER))
    require(scope_key in receipt['plan']['inputs'], 'fixed semantic scope is absent from raw evidence inputs')
    require(receipt['inputs'].get(scope_key) == scope_sha == bound['semantic_scope_sha256'], 'fixed scope raw-input/source-bound identity differs')
    require(BINDING['semantic_scope_files'][case] == scope_sha, 'current scope binding differs')
    require(str(META.relative_to(WORKER))+'/root-authorization.json' not in receipt['plan']['inputs'], 'dynamic nonce/time incorrectly changes shared test input identity')
    snapshot = bound['authorization_snapshot']; expected_path = file.parent / 'root-authorization.json'
    require(snapshot['path'] == str(expected_path) and expected_path.resolve(strict=True) == expected_path, 'raw lease snapshot path differs')
    require(stat.S_ISREG(expected_path.lstat().st_mode), 'raw lease snapshot is not a regular file')
    raw = expected_path.read_bytes()
    require(snapshot['sha256'] == sha(raw) and snapshot['bytes'] == len(raw), 'raw lease snapshot SHA/size differs')
    scope = json.loads(scope_raw); lease = json.loads(raw)
    semantic_sha = validate_authorization(lease, scope, scope_sha, BINDING, FQN, variant, receipt['git']['head'])
    require(bound['authorization_semantic_sha256'] == complete['authorization_semantic_sha256'] == semantic_sha, 'raw lease semantic identity/normal completion differs')
    require(complete['authorization_sha256'] == snapshot['sha256'] and complete['authorization_unchanged'] is True, 'lease drift/no completed original-lease proof')
    require(complete['semantic_scope_sha256'] == scope_sha, 'completed fixed scope differs')
    for name, key in [('tool-manifest.json','tool_manifest_sha256'),('environment.json','environment_sha256')]:
        current_sha = sha((META/name).read_bytes())
        require(receipt['inputs'].get(str(META.relative_to(WORKER))+'/'+name) == current_sha == bound[key] == scope[key], 'raw tool/environment/fixed-scope binding differs')
    require(receipt['inputs'].get(str(META.relative_to(WORKER))+'/binding.json') == sha((META/'binding.json').read_bytes()), 'actual active binding differs from raw evidence input')
    return {'state':'RAW_DYNAMIC_LEASE_AND_FIXED_SCOPE_VALIDATED','snapshot':snapshot,
        'semantic_sha256':semantic_sha,'fixed_scope_sha256':scope_sha,'unchanged_through_normal_completion':True,
        'only_ignored_semantic_fields':['window_id','issued_at_utc','expires_at_utc']}


def audit(file, variant, hash_artifact=True):
    receipt, raw, stdout, stderr = read_receipt(file)
    process = receipt['process']
    require(receipt['root'] == str(WORKER), 'receipt root differs')
    require(receipt['git']['branch'] == BINDING['receipt_git_branch'], 'receipt branch differs')
    require(receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None, 'source drift')
    require(not process['timedOut'] and process['signal'] is None and process['error'] is None, 'timeout/signal/runner intervention')
    require(receipt['plan']['expectedTests'] == [FQN], 'expected target differs')
    expected_phase = 'red' if BINDING['case_for_fqn'][FQN] == 'F2-record-failure-terminal' else 'green' if variant in ['baseline', 'restored'] else 'mutant'
    require(receipt['plan']['phase'] == expected_phase, 'phase differs')
    if variant in BINDING.get('compile_only_points', []):
        return compile_control(receipt, raw, stdout, stderr, file, variant)
    require(receipt['verdict'] in (['PASS', 'TEST_FAILED'] if expected_phase in ['mutant', 'red'] else ['PASS']), 'test run is not usable')
    require(receipt['tests'] == {FQN: 'passed' if receipt['verdict'] == 'PASS' else 'failed'}, 'zero/extra/ambiguous targets')
    events = []
    artifacts = []
    for line in stdout.splitlines():
        if line.startswith('{'):
            try:
                item = json.loads(line)
            except json.JSONDecodeError:
                continue
            if 'measurement_61' in item:
                events.append(item)
            if item.get('reason') == 'compiler-artifact':
                artifacts.append(item)
    require(all(item['measurement_61'] in ['source_bound', 'command_started', 'command_complete'] for item in events), 'invalid/interrupted/runtime drift wrapper event')
    bound = [item for item in events if item['measurement_61'] == 'source_bound']
    completed = [item for item in events if item['measurement_61'] == 'command_complete']
    require(len(bound) == len(completed) == 1, 'missing normal source-bound/command_complete')
    source_variant = 'baseline' if variant == 'restored' else variant
    require(bound[0]['source_pin'] == PIN and bound[0]['worker_head'] == receipt['git']['head'], 'source pin or receipt Git seal differs')
    require(bound[0]['variant'] == completed[0]['source_variant'] == source_variant, 'source variant differs')
    require(completed[0]['signals_sent'] == 0 and completed[0]['exit_code'] == process['exitCode'], 'wrapper exit/intervention differs')
    authorization_proof = audit_authorization(file, receipt, bound[0], completed[0], source_variant)
    capture = target_capture(stdout)
    require(not any('measurement_61_fixture_invalid:' in line for line in capture), 'fixture resource proof is invalid')
    business = marker(capture, 'measurement_61_business_snapshot: ')
    proof = marker(capture, 'measurement_61_fixture_complete: ')
    for field in ['after_fx_shutdown', 'all_runs_terminal', 'no_inflight_attempts',
        'all_dispatched_file_commands_naturally_collected', 'supervisor_tmp_empty', 'no_terminals']:
        require(proof.get(field) is True, f'missing resource proof: {field}')
    require(proof.get('extra_pid_cleanup') is False, 'extra cleanup occurred')
    require(proof.get('buffer_gates_released') is True and proof.get('normal_release', {}).get('complete') is True, 'normal release incomplete')
    require(proof.get('case') == business.get('case') == BINDING['case_for_fqn'][FQN], 'wrong case proof')
    require(proof['owned_supervisor_identities_ended'], 'no actual Supervisor spawn registry')
    for owned in [*proof['owned_supervisor_identities_ended'], proof['gateway_identity_ended'], proof['upstream_identity_ended']]:
        require(owned['ended'] is True, 'owned child remains live')
        identity(owned['initial'])
        require(owned['initial']['group'] > 0, 'owned child group observation missing')
    for leader in proof['file_process_identities_ended']:
        identity(leader)
        require(leader['ended'] is True, 'command leader remains live')
    require(proof['registered_fakes']['none_running'] is True, 'registered fake remains live or unknown')
    for fake in proof['registered_fakes']['initial_identities']:
        identity(fake)
    runs = proof['resource_snapshot']['runs']
    expected_runs = BINDING['expected_runs_for_fqn'][FQN]
    require(proof.get('expected_runs') == len(runs) == expected_runs and all(run['status']['state'] in ['completed', 'failed', 'aborted'] for run in runs), 'Run count differs or remains active')
    require(business['run']['id'] in [run['id'] for run in runs], 'business/resource Run identity differs')
    if expected_runs > 1:
        require({run['id'] for run in business['runs']} == {run['id'] for run in runs}, 'multi-Run business/resource identities differ')
    require(proof.get('natural_commands_ended_before_stop') is True, 'normal stop began before natural commands ended')
    controls = proof.get('natural_fixture_controls', {})
    require(controls.get('complete') is True and controls.get('fifo_writers_closed') is True, 'FIFO or frame controls not normally released')
    require(controls.get('no_fixture_processes_created') is True and controls.get('frame_lanes', {}).get('complete') is True, 'frame lane actor remains active or unresolved')
    require(proof['resource_snapshot']['attempts'] > 0, 'no actual model Attempt observed')
    require(proof['actual_execution_events'], 'original dispatched/Finished outcome pairs missing')
    # Persistent ToolCall state is deliberately a business snapshot, including Running.
    expected_manifest = str(WORKER / 'apps/desktop/src-tauri/Cargo.toml')
    expected_source = str(WORKER / 'apps/desktop/src-tauri/src/main.rs')
    selected = [item for item in artifacts if item.get('manifest_path') == expected_manifest
        and item.get('target', {}).get('src_path') == expected_source
        and item.get('profile', {}).get('test') is True and item.get('executable')]
    require(len(selected) == 1 and isinstance(selected[0].get('fresh'), bool), 'selected compiler artifact identity is ambiguous or absent')
    result = {'state': 'RESOURCE_VALID', 'variant': variant, 'receipt': str(file),
        'receipt_sha256': sha(raw), 'receipt_git': receipt['git'], 'source_pin': PIN,
        'test_verdict': receipt['verdict'], 'exact_fqn': FQN, 'normal_command_complete': completed[0],
        'resource_proof': proof, 'business_snapshot': business, 'authorization': authorization_proof,
        'artifact': measured_artifact(selected[0]) if hash_artifact else None,
        'limitation': 'No K conclusion without project check:evidence compare and human failure-cause review; invalid, survived and failed originals remain.'}
    return result


def compile_control(receipt, raw, stdout, stderr, file, variant):
    """Actual compiler evidence only. This path can never produce RESOURCE_VALID/K/S."""
    require(receipt['verdict'] == 'COMPILE_ERROR' and receipt['tests'] == {}, 'compile control did not produce a clean compiler failure before any test')
    events = []
    diagnostics = []
    for line in stdout.splitlines():
        if not line.startswith('{'):
            continue
        try:
            item = json.loads(line)
        except json.JSONDecodeError:
            continue
        if 'measurement_61' in item:
            events.append(item)
        if item.get('reason') == 'compiler-message':
            message = item.get('message', {})
            code = message.get('code') or {}
            if code.get('code') == 'E0004' and 'non-exhaustive patterns' in message.get('message', ''):
                spans = [span for span in message.get('spans', []) if span.get('is_primary') and span.get('file_name', '').endswith('apps/desktop/src-tauri/src/run_manager.rs')]
                if spans:
                    diagnostics.append({'message': message['message'], 'code': code['code'], 'primary_spans': spans, 'rendered': message.get('rendered')})
    require(len(diagnostics) == 1, 'missing or ambiguous owning E0004 non-exhaustive match diagnostic')
    require(all(event['measurement_61'] in ['source_bound', 'command_started', 'command_complete'] for event in events), 'wrapper intervention/drift')
    bound = [event for event in events if event['measurement_61'] == 'source_bound']
    complete = [event for event in events if event['measurement_61'] == 'command_complete']
    require(len(bound) == len(complete) == 1, 'compile source/binary-command binding incomplete')
    require(bound[0]['variant'] == complete[0]['source_variant'] == variant and bound[0]['source_pin'] == PIN, 'compile variant differs')
    require(bound[0]['worker_head'] == receipt['git']['head'] and complete[0]['signals_sent'] == 0, 'compile Git seal or intervention differs')
    require(complete[0]['exit_code'] == receipt['process']['exitCode'] != 0, 'compile exit differs')
    authorization_proof = audit_authorization(file, receipt, bound[0], complete[0], variant)
    return {'state': 'INVALID_COMPILE', 'never_killed': True, 'variant': variant, 'receipt': str(file),
        'receipt_sha256': sha(raw), 'source_pin': PIN, 'exact_fqn': FQN,
        'actual_compiler_diagnostic': diagnostics[0], 'normal_command_complete': complete[0],
        'reason': 'isolated literal match-arm mutation failed actual compilation; no test or K/S result',
        'runtime_fixture_started': False, 'binary_identity': None, 'authorization': authorization_proof}


def verify_saved_baseline(receipt_file, audit_file):
    receipt, raw, stdout, _ = read_receipt(receipt_file)
    saved = json.loads(audit_file.read_text())
    require(saved.get('state') == 'RESOURCE_VALID' and saved.get('variant') == 'baseline', 'baseline audit did not pass')
    require(receipt['verdict'] == saved.get('test_verdict') == 'PASS', 'fresh baseline is not PASS')
    require(saved.get('receipt_sha256') == sha(raw), 'baseline audit binding differs')
    require(saved.get('artifact', {}).get('sha256') and saved['artifact']['file_identity_unchanged_during_sha'] is True, 'baseline lacks archived actual artifact SHA')
    events = []
    for line in stdout.splitlines():
        if line.startswith('{'):
            try: item = json.loads(line)
            except json.JSONDecodeError: continue
            if 'measurement_61' in item: events.append(item)
    bound = [event for event in events if event['measurement_61'] == 'source_bound']
    complete = [event for event in events if event['measurement_61'] == 'command_complete']
    require(len(bound) == len(complete) == 1, 'saved baseline lacks raw source-bound/completion lease facts')
    original = audit_authorization(receipt_file, receipt, bound[0], complete[0], 'baseline')
    require(original == saved.get('authorization'), 'saved baseline authorization audit differs from original raw bytes')
    return saved


def main():
    argument = argparse.ArgumentParser()
    argument.add_argument('binding', type=Path)
    argument.add_argument('fqn')
    argument.add_argument('receipt', type=Path)
    argument.add_argument('variant')
    argument.add_argument('output', type=Path)
    args = argument.parse_args()
    try:
        bind(args.binding, args.fqn)
        require(args.variant in ['baseline', 'restored', *BINDING['runnable_points']], 'variant lacks prepared scenario')
        if args.variant not in ['baseline', 'restored']:
            require(BINDING['case_for_point'][args.variant] == BINDING['case_for_fqn'][args.fqn], 'variant belongs to a different scenario')
        result = audit(args.receipt, args.variant)
    except Exception as error:
        result = {'state': 'INVALID', 'receipt': str(args.receipt), 'variant': args.variant,
            'reason': str(error), 'never_killed': True}
    with args.output.open('x') as stream:
        stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'state': result['state'], 'output': str(args.output), 'reason': result.get('reason')}, ensure_ascii=False))
    return 0 if result['state'] == 'RESOURCE_VALID' else 1


if __name__ == '__main__':
    raise SystemExit(main())
