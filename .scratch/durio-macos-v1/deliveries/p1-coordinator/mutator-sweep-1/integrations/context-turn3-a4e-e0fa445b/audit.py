"""Read fixed Git blobs and predict an archive-only merge; no runtime tests."""
import ast
import datetime
import hashlib
import json
from pathlib import Path
import re
import subprocess

REPO = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
OUT = Path(__file__).resolve().parent
BASE = 'e0fa445bd12d3aaf8b54512d2687606a57f7e8d5'
SOURCE = '062ea4c00eab7b55fedb7de1b7aa0282866a8a88'
PREPARATION = '1ae0f66e5d0594c0627f17a6648b5e70956c8cfb'
ANCESTOR = 'e54f8687213a86251f6c284d2cdbc76db94e722b'
PIN = 'a4e346d4a4062e3635d6c511b0fdb0d4bd70158e'
SCOPE = '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/context-turn3-a4e/'
TEST = 'run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments'
MUTATED_FILE = 'apps/desktop/src-tauri/src/run_manager.rs'


def git(*args):
    return subprocess.check_output(['git', *args], cwd=REPO)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(name, value):
    (OUT / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def entries(ref, scope=None):
    args = ['ls-tree', '-rz', ref]
    if scope:
        args += ['--', scope]
    result = {}
    for record in git(*args).split(b'\0'):
        if not record:
            continue
        meta, path = record.split(b'\t', 1)
        mode, kind, oid = meta.decode().split()
        result[path.decode()] = {'mode': mode, 'type': kind, 'oid': oid}
    return result


def digest(tree):
    return sha(json.dumps(tree, sort_keys=True, separators=(',', ':')).encode())


def delta(a, b):
    return [line.split('\t') for line in git('diff', '--name-status', a, b).decode().splitlines()]


def raw(name):
    return blobs[SCOPE + name]


def obj(name):
    return json.loads(raw(name))


assert git('rev-parse', 'HEAD').decode().strip() == BASE
assert not git('status', '--porcelain')
assert git('merge-base', BASE, SOURCE).decode().strip() == ANCESTOR
part1, part2, combined = delta(ANCESTOR, PREPARATION), delta(PREPARATION, SOURCE), delta(ANCESTOR, SOURCE)
assert [len(part1), len(part2), len(combined)] == [51, 83, 134]
assert all(len(x) == 2 and x[0] == 'A' and x[1].startswith(SCOPE) for x in combined)
base_entries = entries(BASE)
source_entries = entries(SOURCE, SCOPE)
assert len(source_entries) == len(combined)
assert not set(base_entries).intersection(source_entries)
expected = {**base_entries, **source_entries}
merge = subprocess.run(['git', 'merge-tree', '--write-tree', BASE, SOURCE], cwd=REPO, capture_output=True)
(OUT / 'merge-tree.stdout.txt').write_bytes(merge.stdout)
(OUT / 'merge-tree.stderr.txt').write_bytes(merge.stderr)
assert merge.returncode == 0
expected_tree = merge.stdout.decode().strip()
assert re.fullmatch('[0-9a-f]{40}', expected_tree)
assert entries(expected_tree) == expected
blobs = {p: git('cat-file', 'blob', item['oid']) for p, item in source_entries.items()}
manifest = [{**{'path': p}, **item, 'sha256': sha(blobs[p])} for p, item in sorted(source_entries.items())]
dump('source-blobs.json', manifest)

summary = obj('context3-results.json')
assert summary['execution_head'] == PREPARATION and summary['source_pin'] == PIN
assert summary['mutants'] == {'KILLED': 3, 'SURVIVED': 0, 'INVALID': 0}
assert summary['baseline'] == summary['restored'] == 'PASS' and summary['cargo_invocations'] == 5
assert sha(raw('fixture.diff')) == summary['fixture_sha256']
source = obj('source-manifest.json')
assert source['source_pin'] == PIN
assert all(sha(git('show', PIN + ':' + p)) == h for p, h in source['source_pin_files'].items())
assert all(sha(git('show', ANCESTOR + ':' + p)) == h for p, h in source['root_files'].items())
root_to_pin_differences = sorted(p for p in set(source['root_files']) | set(source['source_pin_files']) if source['root_files'].get(p) != source['source_pin_files'].get(p))
worker = {**source['worker_files'], **source['added_helper']}
for f in source['fixture_files']:
    assert sha(raw('sources/before/' + f['file'])) == f['before_sha256']
    assert sha(raw('sources/after/' + f['file'])) == f['after_sha256'] == worker[f['file']]
    if f['file'] in source['source_pin_files']:
        assert f['before_sha256'] == source['source_pin_files'][f['file']]
for p, h in source['source_pin_files'].items():
    if p not in {x['file'] for x in source['fixture_files']}:
        assert worker[p] == h
baseline_plan = obj('baseline.plan.json')
mutant_plan = obj('mutant.plan.json')
assert all(baseline_plan[k] == mutant_plan[k] for k in baseline_plan if k != 'phase')
assert baseline_plan['expectedTests'] == [TEST]
assert baseline_plan['argv'][-5:] == ['--exact', '--color', 'never', '--test-threads=1', '--show-output']
assert '--exact' in baseline_plan['argv'] and '--show-output' in baseline_plan['argv']
assert '--nocapture' not in baseline_plan['argv']
runtime_hash = sha(raw('runtime-manifest.json'))
private_hash = sha(raw('short-tmp-identity.json'))
identity = obj('short-tmp-identity.json')
preflight = obj('execution-context3-1/preflight.json')
assert identity['mode'] == 0o700 and identity['is_symlink'] is False
assert all(preflight['private_root_identity'][k] == identity[k] for k in preflight['private_root_identity'])
assert preflight['gate_pass'] and preflight['execution_head'] == PREPARATION
assert preflight['source_fixture_runtime_hashes'] == 'PASS'
assert preflight['active_rust_or_target_processes'] == [] and preflight['target_lock_or_supervisor_open_handles'] == ''
baseline = obj('runs/baseline/receipt.json')
baseline_inputs = baseline['inputs']
assert not set(root_to_pin_differences).intersection(baseline_inputs)
for p, h in baseline_inputs.items():
    if p.startswith('.measurement-ordinary/'):
        assert sha(raw(p.removeprefix('.measurement-ordinary/'))) == h
    else:
        assert worker[p] == h
assert baseline_inputs['.measurement-ordinary/runtime-manifest.json'] == runtime_hash
assert baseline_inputs['.measurement-ordinary/short-tmp-identity.json'] == private_hash

verification = []
previous_finish = ''
gates = []
for item in summary['entries']:
    name = item['id']
    mutant = name not in ('baseline', 'restored')
    folder = 'runs/' + name + '/'
    receipt_raw = raw(folder + 'receipt.json')
    receipt = json.loads(receipt_raw)
    assert sha(receipt_raw) == item['receipt_sha256']
    assert receipt['git']['head'] == PREPARATION
    assert receipt['plan'] == (mutant_plan if mutant else baseline_plan)
    assert receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None
    assert receipt['verdict'] == item['receipt_verdict']
    assert receipt['tests'] == {TEST: 'failed' if mutant else 'passed'}
    assert receipt['process'] == {'exitCode': 101 if mutant else 0, 'signal': None, 'timedOut': False, 'error': None}
    assert receipt['artifacts'] == item['artifacts']
    assert len(receipt['artifacts']) == 3
    assert all(sha(raw(folder + p)) == h for p, h in receipt['artifacts'].items())
    assert receipt['startedAt'] == item['startedAt'] and receipt['finishedAt'] == item['finishedAt']
    assert previous_finish < receipt['startedAt'] < receipt['finishedAt']
    previous_finish = receipt['finishedAt']
    changes = sorted(p for p in set(baseline_inputs) | set(receipt['inputs']) if baseline_inputs.get(p) != receipt['inputs'].get(p))
    assert changes == item['inputs_changed_from_baseline'] == ([MUTATED_FILE] if mutant else [])
    output = raw(folder + 'stdout.txt').decode()
    errors = raw(folder + 'stderr.txt').decode()
    marker = '---- ' + TEST + ' stdout ----'
    assert output.count(marker) == 1
    body = output.split(marker + '\n', 1)[1]
    body = re.split(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', body, maxsplit=1, flags=re.M)[0]
    proofs = [line for line in body.splitlines() if line.startswith('measurement_fixture_complete:')]
    assert len(proofs) == 1
    proof = proofs[0]
    assert all(field in proof for field in ['after_fx_shutdown=true', 'all_runs_terminal=true', 'no_inflight_attempts=true', 'no_tools=true', 'no_terminals=true', 'extra_pid_cleanup=false'])
    runs = ast.literal_eval(re.search(r' runs=(.*?) registered_before=', proof).group(1))
    registered = ast.literal_eval(re.search(r' registered_after=(.*?) extra_pid_cleanup=false$', proof).group(1).replace('true', 'True').replace('false', 'False'))
    assert len(runs) == 2 and len({run_id for run_id, _ in runs}) == 2 and all(status == 'Completed' for _, status in runs)
    assert all(pid > 0 and not live for pid, live in registered)
    assert not any(x in output + errors for x in ['measurement_fixture_invalid', 'command_invalid', 'private_tmp_invalid', 'runtime_dependency_invalid', 'wrapper_interrupted_invalid', 'run did not finish:'])
    events = []
    for line in output.splitlines():
        try:
            event = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(event, dict) and 'measurement14' in event:
            events.append(event)
    assert len(events) == 2 and [e['measurement14'] for e in events] == ['command_started', 'command_complete']
    assert events[-1]['signals_sent'] == 0 and events[-1]['exit_code'] == receipt['process']['exitCode']
    reviewed = obj('execution-context3-1/' + name + '.review.json')
    assert all(reviewed['checks'].values()) and reviewed['fixture_proof'] == proofs
    assert reviewed['receipt_sha256'] == sha(receipt_raw) and reviewed['outer_events'] == events
    if mutant:
        report_raw = raw('runs/' + name + '.report.json')
        report = json.loads(report_raw)
        assert sha(report_raw) == item['report_sha256']
        assert report['verdict'] == 'KILLED' and report['killedBy'] == [TEST]
        assert report['actualChanges'] == changes and report['baseline']['sha256'] == summary['entries'][0]['receipt_sha256']
        assert report['mutant']['sha256'] == sha(receipt_raw)
        panic = re.search(r"thread '[^']+' \([^\n]*\) panicked at [^\n]*:\n(.*?)(?:\nnote:|\nstack backtrace:|\n\n|\Z)", body, re.S)
        assert panic and all(diagnostic in panic.group(1) for diagnostic in report['failureContains'])
        assert all(diagnostic in panic.group(1) for diagnostic in item['captured_designated_diagnostic'])
        assert all(any(diagnostic in captured for captured in item['captured_designated_diagnostic']) for diagnostic in report['failureContains'])
        source_change = obj('execution-context3-1/' + name + '.source.json')
        before = git('show', PIN + ':' + MUTATED_FILE)
        a, b = source_change['byte_range']
        assert before[a:b].decode() == source_change['original']
        mutated = before[:a] + source_change['replacement'].encode() + before[b:]
        assert sha(before) == source_change['before_sha256'] == baseline_inputs[MUTATED_FILE]
        assert sha(mutated) == source_change['mutant_sha256'] == receipt['inputs'][MUTATED_FILE]
        assert raw('mutants/' + name + '.diff') == raw('execution-context3-1/' + name + '.applied.diff')
        assert sha(raw('mutants/' + name + '.diff')) == source_change['diff_sha256']
        restored = obj('execution-context3-1/' + name + '.source-restored.json')
        assert restored['head'] == PREPARATION and restored['matches_original']
        assert restored['sha256'] == sha(before)
    if name != 'baseline':
        gate = obj('execution-context3-1/' + name + '.gate.json')
        assert gate['head'] == PREPARATION and gate['source_fixture_runtime_hashes_match']
        gates.append({k: gate[k] for k in ('environment_sha256', 'PATH_sha256')})
    verification.append({'id': name, 'receipt_sha256': sha(receipt_raw), 'artifact_hashes': receipt['artifacts'], 'head': receipt['git']['head'], 'inputs_count': len(receipt['inputs']), 'changed_inputs': changes, 'decision': item['measurement_decision'], 'proof': proof, 'wrapper_signals_sent': events[-1]['signals_sent'], 'diagnostic_in_same_target_panic': report['failureContains'] if mutant else [], 'all_checks': True})
assert len(verification) == 5 and all(x == gates[0] for x in gates)
release = obj('execution-context3-1/window-release.json')
assert release == summary['window_release']
assert release['execution_head'] == PREPARATION and release['window_released'] and release['no_further_rust_authorized']
assert release['all_worker_sources_restored'] and release['product_sources_unchanged'] and release['runtime_hashes_match'] and release['private_root_identity_unchanged']
assert release['active_rust_or_target_processes'] == [] and release['target_handles'] == ''
assert release['last_receipt_finishedAt'] == previous_finish
assert summary['original_preparation_and_old_raw_unchanged'] and summary['preserved_older_archive_count'] == 3022
dump('receipt-verification.json', {'audit_kind': 'Independent static audit of fixed Git blobs; no runtime invocation or current process inspection', 'receipts': verification, 'receipt_count': 5, 'raw_artifact_count': 15, 'comparison_count': 3, 'source_pin_files_verified': len(source['source_pin_files']), 'owning_root_manifest_matches': ANCESTOR, 'owning_root_to_worker_pin_differences': root_to_pin_differences, 'root_to_pin_differences_outside_receipt_inputs': True, 'runtime_manifest_sha256': runtime_hash, 'private_root_identity_sha256': private_hash, 'fixture_sha256': summary['fixture_sha256'], 'environment_gates_equal': True, 'window_release': release, 'all_checks': True})
dump('preflight.json', {'audited_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'base': BASE, 'source': SOURCE, 'preparation': PREPARATION, 'merge_base': ANCESTOR, 'source_pin': PIN, 'execution_head_preserved': PREPARATION, 'scope': SCOPE, 'preparation_additions': len(part1), 'measurement_additions': len(part2), 'total_additions': len(combined), 'only_additions_in_scope': True, 'base_entry_count': len(base_entries), 'all_base_entries_preserved': True, 'base_entries_digest': digest(base_entries), 'source_blob_count': len(source_entries), 'source_entries_digest': digest(source_entries), 'expected_tree': expected_tree, 'expected_entries_digest': digest(expected), 'merge_tree_matches_independent_union': True, 'all_outside_scratch_entries_unchanged': True, 'runtime_tests_run_by_merger': 0})
print(json.dumps({'out': str(OUT), 'expected_tree': expected_tree, 'base_entry_count': len(base_entries), 'additions': len(source_entries), 'receipts': len(verification), 'raw_artifacts': 15, 'comparisons': 3, 'all_checks': True}))
