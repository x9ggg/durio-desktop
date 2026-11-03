"""票 53 RunManager 接入的手工变异：在隔离副本中逐个施加、用 check:evidence 记录 mutant 运行并与基线比较。
用法：python3 t53-manual-mutants.py <副本根> <证据输出目录>
"""
import json, os, shutil, subprocess, sys, time

root, out = sys.argv[1], sys.argv[2]
src = os.path.join(root, 'apps/desktop/src-tauri/src/run_manager.rs')
rel = 'apps/desktop/src-tauri/src/run_manager.rs'
tests = [
    'the_first_command_runs_only_after_a_change_batch_holds_a_complete_baseline_of_what_was_there',
    'a_run_in_an_overlapping_workspace_waits_for_write_ownership_then_takes_the_first_runs_result_as_its_baseline',
    'a_second_command_in_the_same_run_reuses_its_open_batch_instead_of_waiting_for_itself',
    'an_incomplete_baseline_blocks_the_batch_and_the_command_never_runs',
    'when_the_change_batch_cannot_be_recorded_the_command_never_runs',
    'when_the_baseline_cannot_be_recorded_the_command_never_runs_and_the_batch_shows_no_baseline',
    'a_queued_command_whose_call_is_cancelled_leaves_the_queue_and_never_runs',
]
plan = {
    'argv': ['cargo', 'test', '-p', 'durio-desktop', '--', '--color', 'never', *tests],
    'parser': 'cargo',
    'phase': 'green',
    'inputs': ['apps/desktop/src-tauri/src', 'crates', 'packages/gateway/src', 'scripts/fake-upstream',
               'Cargo.toml', 'Cargo.lock'],
    'expectedTests': ['run_manager::tests::' + t for t in tests],
    'timeoutMs': 900000,
    'environment': 'macOS 27.2 arm64；本机 Rust 1.99.1；票 53 工作区的隔离副本（rsync，git init 快照）；真实 Gateway＋Pi SDK 1.4.0＋假上游，合成凭证',
}

MUTANTS = {
    'm1-never-open-a-batch': (
        '        if held.is_none() {\n            let lease = tokio::select! {',
        '        if false {\n            let lease = tokio::select! {',
        'run_manager::tests::the_first_command_runs_only_after_a_change_batch_holds_a_complete_baseline_of_what_was_there',
        "one Change Batch for the Run's writes"),
    'm2-reacquire-for-every-command': (
        '        if held.is_none() {\n            let lease = tokio::select! {',
        '        if true {\n            let lease = tokio::select! {',
        'run_manager::tests::a_second_command_in_the_same_run_reuses_its_open_batch_instead_of_waiting_for_itself',
        "the second command ran under the Run's own write ownership"),
    'm3-incomplete-baseline-allowed': (
        '        if captured.complete() {\n            return Ok(lease);',
        '        if true {\n            return Ok(lease);',
        'run_manager::tests::an_incomplete_baseline_blocks_the_batch_and_the_command_never_runs',
        'nothing was written without a complete baseline'),
    'm4-batches-not-released': (
        '        self.write(run_id, |store| store.release_change_batches(run_id));\n',
        '',
        'run_manager::tests::the_first_command_runs_only_after_a_change_batch_holds_a_complete_baseline_of_what_was_there',
        'the Run ended and gave up write ownership'),
    'm5-queue-ignores-cancel': (
        '                why = self.until_halted(&key) => {',
        '                why = std::future::pending::<String>() => {',
        'run_manager::tests::a_queued_command_whose_call_is_cancelled_leaves_the_queue_and_never_runs',
        'never ended'),
    'm6-ownership-dropped-after-baseline': (
        '            *held = Some(\n                self.open_batch(&key, tool_call_id, redactor, &scope, lease)\n                    .await?,\n            );',
        '            drop(\n                self.open_batch(&key, tool_call_id, redactor, &scope, lease)\n                    .await?,\n            );',
        'run_manager::tests::a_run_in_an_overlapping_workspace_waits_for_write_ownership_then_takes_the_first_runs_result_as_its_baseline',
        'no batch before write ownership'),
}

def evidence(args):
    r = subprocess.run(['node', 'scripts/agent-checks/evidence.mjs', *args], cwd=root,
                       stdin=subprocess.DEVNULL, capture_output=True, text=True)
    print(r.stdout.strip(), r.stderr.strip()[-500:], flush=True)

os.makedirs(out, exist_ok=True)
plans = os.path.join(out, 'plans')
os.makedirs(plans, exist_ok=True)
base_plan = os.path.join(plans, 'baseline.json')
json.dump(plan, open(base_plan, 'w'), ensure_ascii=False, indent=2)
base_out = os.path.join(out, 'baseline')
if not os.path.exists(base_out):
    evidence(['run', base_plan, base_out])
original = open(src).read()
only = sys.argv[3:] or list(MUTANTS)
for name in only:
    old, new, test, diag = MUTANTS[name]
    assert original.count(old) == 1, name
    try:
        open(src, 'w').write(original.replace(old, new))
        mplan = dict(plan, phase='mutant')
        mp = os.path.join(plans, name + '.json')
        json.dump(mplan, open(mp, 'w'), ensure_ascii=False, indent=2)
        evidence(['run', mp, os.path.join(out, name)])
    finally:
        open(src, 'w').write(original)
        os.utime(src, None)
    comp = {
        'baseline': os.path.join(base_out, 'receipt.json'),
        'mutant': os.path.join(out, name, 'receipt.json'),
        'changedInputs': [rel],
        'failureContains': [diag],
    }
    cp = os.path.join(out, name + '-compare.json')
    json.dump(comp, open(cp, 'w'), ensure_ascii=False, indent=2)
    evidence(['compare', cp, os.path.join(out, name + '-report.json')])
