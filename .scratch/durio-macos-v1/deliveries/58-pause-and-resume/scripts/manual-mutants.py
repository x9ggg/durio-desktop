# 票 58 手工变异：逐个施加、以同一计划运行、还原（复制原字节并 touch）、比较。用法：mutate.py ROOT BASELINE_RECEIPT [名字...]
import json, os, pathlib, shutil, subprocess, sys, time
root = pathlib.Path(sys.argv[1])
baseline = sys.argv[2]
only = set(sys.argv[3:])
D = '.scratch/durio-macos-v1/deliveries/58-pause-and-resume'
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
PA = 'apps/desktop/src-tauri/src/run_manager/pause.rs'
MUTANTS = [
  ('m2-result-handed-back-while-paused', PA,
   '(!self.pause_holds(&key.0)).then(|| drop(tools.remove(key)))', 'Some(drop(tools.remove(key)))',
   ['the recorded result is not handed back while paused']),
  ('m3-no-hold-before-write-ownership', RM,
   '''        self.until_resumed(&key)
            .await
            .map_err(|why| self.not_started(&key, &tool_call_id, &redactor, why))?;
''', '', ['no write ownership is taken while paused']),
  ('m4-approval-wait-not-parked', RM,
   '        let _parked = Parked::new(self, key);\n', '', ['the run never reached a resumable boundary']),
  ('m5-resume-skips-execution-checks', PA,
   '        self.execution_basis().map_err(refuse)?;\n', '', ['the control is refused']),
  ('m6-run-end-keeps-the-pause', RM,
   '''            store.release_change_batches(run_id)?;
            store.end_open_pause(run_id)''', '''            store.release_change_batches(run_id)''', ['an ended run is no longer paused']),
  ('m7-pause-holds-after-a-gap', PA,
   'unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()',
   'unpoisoned(&self.gate.pauses).contains_key(run_id)', ['run did not finish']),
  ('m8-startup-keeps-old-pauses-2', RM,
   '''                s.stale_pending_approvals(RESTARTED)?;
                s.end_pauses_left_by_last_run()''', '''                s.stale_pending_approvals(RESTARTED).map(drop)''', ['left == right']),
  ('m9-repeated-pause-key-ignored', PA,
   '''            Some(Receipted::Same(pause_id)) => {
                return Ok((RunControlOutcome::Repeated, Some(pause_id)));
            }''', '''            Some(Receipted::Same(_)) => {}''', ['a late copy of the first pause does not pause again']),
]
os.chdir(root)
env = dict(os.environ)
for name, path, old, new, diag in MUTANTS:
    if only and name not in only:
        continue
    src = pathlib.Path(path)
    original = src.read_bytes()
    text = original.decode()
    assert text.count(old) == 1, (name, text.count(old))
    out = f'{D}/manual-mutants/{name}'
    try:
        src.write_text(text.replace(old, new))
        subprocess.run(['pnpm', '--silent', 'check:evidence', 'run', f'{D}/plans/mutant-2.json', out], env=env)
    finally:
        src.write_bytes(original)
        os.utime(src, None)
    cmp = {'baseline': baseline, 'mutant': f'{out}/receipt.json', 'changedInputs': [path], 'failureContains': diag}
    pathlib.Path(f'{out}.compare.json').write_text(json.dumps(cmp, ensure_ascii=False, indent=2))
    r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'compare', f'{out}.compare.json', f'{out}.report.json'], capture_output=True, text=True, env=env)
    rep = json.loads(pathlib.Path(f'{out}.report.json').read_text())
    print(name, rep['verdict'], rep.get('killedBy'), rep.get('reason') if rep['verdict'] != 'KILLED' else '', flush=True)
    assert subprocess.run(['git', 'diff', '--quiet', '--', path]).returncode in (0, 1)
