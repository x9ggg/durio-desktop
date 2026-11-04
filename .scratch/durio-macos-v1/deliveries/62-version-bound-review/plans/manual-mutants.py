# 票 62 手工变异：在隔离副本（wt62m）中逐个施加、以 check:evidence 运行指定用例、比较、还原并 touch。
# 用法：python3 -I manual-mutants.py <副本根> <交付目录>
import json, os, pathlib, subprocess, sys

root, delivery = map(pathlib.Path, sys.argv[1:3])
out = delivery / 'checks' / 'manual-mutants'
RECORD = '''    fn record(self) {
        let recorded = review::record_result('''
MUTANTS = [
    ('m1-lease-released-before-result', 'apps/desktop/src-tauri/src/run_manager.rs', RECORD,
     '''    fn record(self) {
        let Self { lease, store, blobs, batch_id, run_id, root, secrets, notify } = self;
        drop(lease);
        let s = Self { lease: unreachable_lease(), store, blobs, batch_id, run_id, root, secrets, notify };
        let recorded = review::record_result(''',
     'run_manager::tests::a_batch_result_is_recorded_before_the_next_overlapping_writer_takes_ownership',
     ['while it still held ownership', 'not in the first batch']),
    ('m2-stale-view-not-checked', 'apps/desktop/src-tauri/src/review.rs', '        if now\n            != (DiskObject::Read {',
     '        if false && now\n            != (DiskObject::Read {',
     'review::tests::a_view_older_than_the_disk_records_no_acceptance', ['left == right']),
    ('m3-reads-through-replaced-directory', 'apps/desktop/src-tauri/src/review.rs', '        if !meta.is_dir() {',
     '        if false && !meta.is_dir() {',
     'review::tests::a_directory_replaced_by_a_link_is_not_read_through_the_link', ['outside the Workspace']),
    ('m4-save-during-batch-ignored', 'apps/desktop/src-tauri/src/review.rs', '    if during || yours {',
     '    if yours {',
     'review::tests::a_save_during_the_batch_marks_its_result_as_including_your_edits', ['left == right']),
]

def plan(test, phase):
    return {'argv': ['cargo', 'test', '-p', 'durio-desktop', '--', '--color', 'never', '--exact', test],
            'parser': 'cargo', 'phase': phase,
            'inputs': ['apps/desktop/src-tauri/src', 'crates', 'packages/gateway/src', 'scripts/fake-upstream'],
            'expectedTests': [test], 'timeoutMs': 900000,
            'environment': 'macOS 27.2 arm64；票 62 隔离副本 wt62m；真实 Gateway＋Pi SDK＋假上游（run_manager 用例），合成凭证'}

def evidence(name, p):
    pf = out / f'{name}.plan.json'
    pf.write_text(json.dumps(p, ensure_ascii=False, indent=2))
    r = subprocess.run(['node', 'scripts/agent-checks/evidence.mjs', 'run', str(pf), str(out / name)], cwd=root, capture_output=True, text=True)
    print(name, r.stdout.strip()[-200:], flush=True)

out.mkdir(parents=True, exist_ok=True)
only = sys.argv[3:] 
for name, rel, old, new, test, diag in MUTANTS:
    if only and name not in only:
        continue
    src = root / rel
    text = src.read_text()
    assert text.count(old) == 1, (name, text.count(old))
    evidence(f'{name}-baseline', plan(test, 'green'))
    try:
        mutated = text.replace(old, new)
        if name.startswith('m1'):
            # 变异体：先释放写入归属再捕获结果（其余不变）；s 只用于取回字段。
            mutated = mutated.replace('''        let s = Self { lease: unreachable_lease(), store, blobs, batch_id, run_id, root, secrets, notify };
        let recorded = review::record_result(
            &self.store,
            &self.blobs,
            &self.batch_id,
            &self.root,
            &self.secrets,
        );
        if let Err(e) = recorded {
            eprintln!("[durio] Change Batch {} 的结果没有记下：{e}", self.batch_id);
        }
        drop(self.lease);
        (self.notify)(UiEvent::RunChanged(RunChanged {
            run_id: self.run_id,
        }));''', '''        let _ = review::record_result(&store, &blobs, &batch_id, &root, &secrets);
        (notify)(UiEvent::RunChanged(RunChanged { run_id }));''')
            assert 'unreachable_lease' not in mutated
        src.write_text(mutated)
        evidence(f'{name}-mutant', plan(test, 'mutant'))
    finally:
        src.write_text(text)
        os.utime(src)
    cmp = {'baseline': str(out / f'{name}-baseline' / 'receipt.json'), 'mutant': str(out / f'{name}-mutant' / 'receipt.json'),
           'changedInputs': [rel], 'failureContains': diag}
    cf = out / f'{name}.compare.json'
    cf.write_text(json.dumps(cmp, ensure_ascii=False, indent=2))
    r = subprocess.run(['node', 'scripts/agent-checks/evidence.mjs', 'compare', str(cf), str(out / f'{name}.report.json')], cwd=root, capture_output=True, text=True)
    print(name, 'compare:', r.stdout.strip()[-300:], r.stderr.strip()[-300:], flush=True)
