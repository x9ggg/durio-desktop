"""Read-only archive/integration audit. Never enters target or starts a test runner."""
import datetime
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[7]
SOURCE = Path('/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop')
OUT = Path(__file__).resolve().parent
SWEEP = Path('.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1')
D = SWEEP / 'checks/approvals57-9a56'
INT = '21cfa6240a349b14922cd568acb951fc4b99e935'
TIP = '721ae547d43d4a3b73355fa5969adfce592d52a5'
EXEC = '9adbb0683a75d0e1f56839d524fa17276a924cd8'
FQN = 'run_manager::tests::approvals::an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved'
MUTATED = 'apps/desktop/src-tauri/src/run_manager.rs'


def git(*args, cwd=ROOT):
    return subprocess.check_output(['git', *args], cwd=cwd)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def read(name, root=SOURCE):
    return json.loads((root / D / name).read_bytes())


def write(name, value):
    (OUT / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def tree(ref):
    entries = {}
    for entry in git('ls-tree', '-r', '-z', ref).split(b'\0'):
        if not entry:
            continue
        meta, path = entry.split(b'\t', 1)
        mode, kind, oid = meta.decode().split()
        entries[path.decode()] = {'mode': mode, 'kind': kind, 'oid': oid}
    return entries


def content(ref, path):
    return git('show', f'{ref}:{path}')


def capture(text):
    lines = text.splitlines()
    sections = []
    for i, line in enumerate(lines):
        if line != f'---- {FQN} stdout ----':
            continue
        end = i + 1
        while end < len(lines) and not re.match(r'^(?:---- .+ stdout ----|failures:|successes:|test result:)', lines[end]):
            end += 1
        sections.append(lines[i + 1:end])
    assert len(sections) == 1, 'missing/ambiguous exact-target capture'
    return sections[0]


def measurement_audit():
    summary = read('approved6-results.json')
    binding = read('binding-plan.json')
    manifest = read('source-manifest.json')
    for field, name in {
        'source_manifest_sha256': 'source-manifest.json',
        'fixture_sha256': 'fixture.diff',
        'resource_delta_sha256': 'resource-proof.delta.diff',
        'command_sha256': 'command.py',
        'command_delta_sha256': 'command-binding.delta.diff',
        'environment_sha256': 'environment.json',
        'runtime_manifest_sha256': 'runtime-manifest.json',
        'private_identity_sha256': 'short-tmp-identity.json',
    }.items():
        assert sha((SOURCE / D / name).read_bytes()) == binding[field], name
    for name, digest in binding['frozen_plans_drivers_comparisons'].items():
        assert sha((SOURCE / D / name).read_bytes()) == digest, name
    assert len(manifest['source_pin_files']) == 306
    products = {}
    for path, digest in manifest['source_pin_files'].items():
        for ref in [binding['source_pin'], binding['product_pin'], binding['final_int_pin'], INT]:
            assert sha(content(ref, path)) == digest, (ref, path)
        assert sha((ROOT / path).read_bytes()) == digest, path
        products[path] = {'sha256': digest, 'mode': manifest['source_pin_modes'][path]}
    for fixture in manifest['fixture_files']:
        for stage in ['before', 'after']:
            assert sha((SOURCE / D / 'sources' / stage / fixture['file']).read_bytes()) == fixture[f'{stage}_sha256']
    assert summary['real_receipt_git_head'] == EXEC
    assert summary['fixture_sha256'] == binding['fixture_sha256']
    baseline = read('runs/approved/baseline/receipt.json')
    baseline_plan = read('plans/approved.baseline.json')
    rows = []
    previous_end = None
    for entry in summary['entries']:
        name = entry['id']
        folder = SOURCE / D / 'runs/approved' / name
        raw = (folder / 'receipt.json').read_bytes()
        receipt = json.loads(raw)
        assert sha(raw) == entry['receipt_sha256']
        assert receipt['git'] == {'head': EXEC, 'branch': 'codex/p1-mutator-sweep'}
        assert receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None
        assert receipt['process']['signal'] is None and not receipt['process']['timedOut'] and receipt['process']['error'] is None
        expected_plan = read('plans/approved.baseline.json' if name in ['baseline', 'restored'] else 'plans/approved.mutant.json')
        assert receipt['plan'] == expected_plan
        for key in ['argv', 'inputs', 'expectedTests', 'environment', 'timeoutMs']:
            assert receipt['plan'][key] == baseline_plan[key]
        for artifact, digest in receipt['artifacts'].items():
            assert sha((folder / artifact).read_bytes()) == digest == entry['artifacts'][artifact]
        for filename, field in [('command.py', 'command_sha256'), ('runtime-manifest.json', 'runtime_manifest_sha256'), ('short-tmp-identity.json', 'private_identity_sha256')]:
            assert receipt['inputs'][f'.measurement-ordinary/{filename}'] == binding[field]
        changed = [p for p in set(baseline['inputs']) | set(receipt['inputs']) if baseline['inputs'].get(p) != receipt['inputs'].get(p)]
        positive = name in ['baseline', 'restored']
        assert changed == ([] if positive else [MUTATED])
        assert receipt['tests'] == {FQN: 'passed' if positive else 'failed'}
        assert receipt['verdict'] == ('PASS' if positive else 'TEST_FAILED')
        assert receipt['process']['exitCode'] == (0 if positive else 101)
        assert receipt['startedAt'] < receipt['finishedAt']
        if previous_end is not None:
            assert previous_end < receipt['startedAt']
        previous_end = receipt['finishedAt']
        stdout = (folder / 'stdout.txt').read_text()
        stderr = (folder / 'stderr.txt').read_text()
        captured = capture(stdout)
        proof = [line for line in captured if line.startswith('measurement_approval_fixture_complete:')]
        assert len(proof) == 1
        for field in ['after_fx_shutdown=true', 'all_runs_terminal=true', 'no_inflight_attempts=true', 'no_terminals=true', 'commands_allowlisted=true', 'tool_states_observed=true', 'all_dispatched_collected_unforced=true', 'registered_supervisors_not_live=true', 'supervisor_wait_signal_count=0', 'extra_pid_cleanup=false']:
            assert field in proof[0], (name, field)
        dispatched = int(re.search(r'dispatched_tool_count=(\d+) ', proof[0]).group(1))
        assert dispatched == entry['dispatched_tool_count']
        persistent = [line for line in captured if line.startswith('measurement_approval_persistent_snapshot:')]
        assert persistent
        if dispatched:
            assert any('collection: Some(Collected { forced: false })' in line and re.search(r'process_leader: Some\([1-9][0-9]*\)', line) for line in persistent)
            observations = [line for line in captured if line.startswith('measurement_approval_supervisor_observation:')]
            assert observations and all(re.search(r'pid=[1-9][0-9]* sources=', line) and 'process=None' in line for line in observations)
            assert 'not_live=true' in proof[0]
        else:
            assert 'no_dispatch_snapshot=Some(true)' in proof[0] and 'supervisor_exits=[]' in proof[0]
        assert not any(marker in stdout + stderr for marker in ['measurement_approval_fixture_invalid:', 'measurement_fixture_invalid:', 'command_invalid', 'wrapper_interrupted_invalid', 'run did not finish:'])
        events = [json.loads(line) for line in stdout.splitlines() if line.startswith('{"measurement14":')]
        assert len(events) == 2 and events[0]['measurement14'] == 'command_started'
        assert events[1]['measurement14'] == 'command_complete' and events[1]['signals_sent'] == 0 and events[1]['exit_code'] == receipt['process']['exitCode']
        diagnostics = []
        if not positive:
            report_path = SOURCE / D / 'runs/approved' / f'{name}.report.json'
            report = json.loads(report_path.read_bytes())
            assert sha(report_path.read_bytes()) == entry['report_sha256']
            assert report['verdict'] == 'KILLED' and report['killedBy'] == [FQN]
            assert report['baseline']['sha256'] == summary['entries'][0]['receipt_sha256']
            assert report['mutant']['sha256'] == entry['receipt_sha256'] and report['actualChanges'] == [MUTATED]
            body = '\n'.join(captured)
            assert f"thread '{FQN}'" in body and 'panicked at ' in body
            panic = body.split(f"thread '{FQN}'", 1)[1]
            for diagnostic in report['failureContains']:
                assert diagnostic in panic, (name, 'diagnostic is not owned by this panic')
            diagnostics = report['failureContains']
            source = read(f'execution-approved-1/{name}.source.json')
            restored = read(f'execution-approved-1/{name}.source-restored.json')
            assert source['before_sha256'] == baseline['inputs'][MUTATED] == restored['sha256']
            assert source['mutant_sha256'] == receipt['inputs'][MUTATED]
            a, b = source['byte_range']
            original = content(binding['source_pin'], MUTATED)
            assert original[a:b] == source['original'].encode()
            mutated = original[:a] + source['replacement'].encode() + original[b:]
            assert sha(mutated) == source['mutant_sha256']
            assert sha((SOURCE / D / 'execution-approved-1' / f'{name}.applied.diff').read_bytes()) == source['diff_sha256']
            assert restored['matches_original'] and restored['head'] == EXEC
            assert read(f'execution-approved-1/{name}.compare-process.json')['exit_code'] == 0
        rows.append({'id': name, 'receipt_sha256': sha(raw), 'verdict': receipt['verdict'], 'dispatches': dispatched, 'same_target_panic_diagnostics': diagnostics, 'artifacts': receipt['artifacts'], 'startedAt': receipt['startedAt'], 'finishedAt': receipt['finishedAt']})
    assert len(rows) == 8 and summary['KILLED'] == 6 and summary['SURVIVED'] == summary['INVALID'] == 0
    sequence = read('execution-approved-1/sequence-complete.json')
    assert sequence['head'] == sequence['head_after'] == EXEC and sequence['status'] == 'COMPLETE'
    assert sequence['all_worker_sources_restored'] and sequence['restored_receipt_sha256'] == rows[-1]['receipt_sha256']
    release = read('execution-approved-1/window-release.json')
    assert release['actual_git_head'] == EXEC and release['window_released'] and release['no_further_rust_authorized']
    assert not release['active_rust_or_target_processes'] and not release['target_handles']
    assert release['last_receipt_finishedAt'] == rows[-1]['finishedAt'] < release['checked_at']
    failure = read('archive-write-first-failure.json')
    assert failure['runtime_already_completed_and_released'] and failure['runtime_verdicts_not_rewritten'] and not failure['measurements_rerun']
    remaining = read('remaining-after-approved6.json')
    assert remaining['remaining_fx'] == 33 and remaining['home'] == 1 and not remaining['runtime_authorized']
    write('measurement-audit.json', {'status': 'PASS', 'method': 'recomputed archived SHA256, exact plans/input deltas, same-target captured natural panic, source mutation/restoration and archived resource proof; no test invocation and no target/runtime access', 'real_execution_git': EXEC, 'product_source': binding['source_pin'], 'fixture_sha256': binding['fixture_sha256'], 'runtime_binding_sha256': binding['runtime_manifest_sha256'], 'entries': rows, 'receipt_count': 8, 'artifact_count': 24, 'compare_count': 6, 'source_product_file_count': 306, 'resource_interpretation': 'normal consuming Fx.shutdown; dispatched commands Collected forced=false with positive leaders and registered fixture-owned supervisor observation not live; zero-dispatch persistent business state assessed independently; no extra cleanup/wrapper signals', 'window_release': release, 'remaining_fx': 33, 'home': 1, 'limitations': 'archived runtime/preflight/fixture facts bound byte-for-byte; no fresh runtime, target, native, model, actual recovery or user-release validation'})
    return products


def before():
    assert git('rev-parse', 'HEAD').decode().strip() == INT
    assert git('branch', '--show-current').decode().strip() == 'codex/merger57-approved-archive'
    assert git('rev-parse', 'HEAD', cwd=SOURCE).decode().strip() == TIP
    assert not git('status', '--porcelain=v1', '--untracked-files=all', cwd=SOURCE)
    int_tree = tree(INT)
    source_tree = tree(TIP)
    base = git('merge-base', INT, TIP).decode().strip()
    changes = git('diff', '--name-status', f'{base}..{TIP}').decode().splitlines()
    assert len(changes) == 297 and all(row.startswith('A\t' + str(SWEEP) + '/') for row in changes)
    additions = []
    for row in changes:
        path = row.split('\t')[1]
        raw = (SOURCE / path).read_bytes()
        assert raw == content(TIP, path)
        additions.append({'path': path, **source_tree[path], 'bytes': len(raw), 'sha256': sha(raw)})
    for path, value in source_tree.items():
        if path.startswith(str(SWEEP) + '/') and path in int_tree:
            assert value == int_tree[path], ('existing archive drift', path)
    write('int-before-tree.json', int_tree)
    write('source-sweep-tree.json', {p: v for p, v in source_tree.items() if p.startswith(str(SWEEP) + '/')})
    write('source-added-files.json', additions)
    write('int-product-before.json', measurement_audit())
    write('preflight.json', {'checked_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'integration_before': INT, 'source_tip': TIP, 'source_branch': 'codex/p1-mutator-sweep', 'merge_base': base, 'merger_branch': 'codex/merger57-approved-archive', 'source_clean': True, 'source_added_count': 297, 'source_commits_added_counts': {'6fd9ed27': 79, '9adbb068': 85, '721ae547': 133}, 'int_tracked_count': len(int_tree), 'all_shared_existing_sweep_entries_identical': True, 'hook_path': git('config', '--get', 'core.hooksPath').decode().strip(), 'no_test_runtime_started': True})
    print(json.dumps({'status': 'PASS', 'stage': 'before', 'source_additions': len(additions), 'int_tracked_count': len(int_tree), 'receipts': 8, 'raw_artifacts': 24, 'compare_reports': 6, 'product_files': 306}))


def after(stage):
    prior = json.loads((OUT / 'int-before-tree.json').read_bytes())
    current = tree('HEAD') if stage == 'committed' else tree(git('write-tree').decode().strip())
    allowed = {'.scratch/durio-macos-v1/README.md', '.scratch/durio-macos-v1/SYNC.md'}
    assert all(current.get(p) == v for p, v in prior.items() if p not in allowed)
    additions = json.loads((OUT / 'source-added-files.json').read_bytes())
    for row in additions:
        path = row['path']
        assert current[path] == {k: row[k] for k in ['mode', 'kind', 'oid']}
        assert sha((ROOT / path).read_bytes()) == row['sha256']
    source_sweep = json.loads((OUT / 'source-sweep-tree.json').read_bytes())
    assert all(current.get(p) == v for p, v in source_sweep.items())
    products = json.loads((OUT / 'int-product-before.json').read_bytes())
    for path, row in products.items():
        assert current[path] == prior[path] and sha((ROOT / path).read_bytes()) == row['sha256']
    assert git('rev-parse', 'HEAD', cwd=SOURCE).decode().strip() == TIP
    assert not git('status', '--porcelain=v1', '--untracked-files=all', cwd=SOURCE)
    result = {'status': 'PASS', 'stage': stage, 'integration_before': INT, 'head': git('rev-parse', 'HEAD').decode().strip(), 'all_prior_tracked_entries_preserved_except_authorized_README_SYNC': len(prior) - len(allowed), 'source_added_entries_preserved': len(additions), 'all_source_sweep_entries_preserved': len(source_sweep), 'product_entries_unchanged': len(products), 'source_branch_tip_unchanged_and_clean': True, 'rust_full_native_invocations': 0}
    write(f'preservation-{stage}.json', result)
    print(json.dumps(result))


if __name__ == '__main__':
    before() if sys.argv[1] == 'before' else after(sys.argv[1])
