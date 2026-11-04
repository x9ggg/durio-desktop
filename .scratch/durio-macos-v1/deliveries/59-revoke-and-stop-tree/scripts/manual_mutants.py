import json, os, shutil, subprocess, sys, time

ROOT = '/Users/nineofour/.codex/worktrees/durio-p1-t59/Durio-desktop'
D = '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree'
os.chdir(ROOT)
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
PAUSE = 'apps/desktop/src-tauri/src/run_manager/pause.rs'
RELAY = 'apps/desktop/src-tauri/src/relay.rs'

MUTANTS = {
    # 停止时不关中继端点：模型发送的最终判定看不到停止。
    'm1-stop-keeps-endpoint': (RM, '''                unpoisoned(&self.gate.pauses).remove(run_id);
                self.close_endpoint(run_id);
                Some(true)''', '''                unpoisoned(&self.gate.pauses).remove(run_id);
                Some(true)''', ['nothing reached the upstream after the stop']),
    # 中继的最终发送判定去掉。
    'm2-relay-no-final-check': (RELAY, '''        let open = self.grants();
        if !open.contains_key(run_id) {
            return Err(Unsent::Closed);
        }''', '''        let open = self.grants();''', ['nothing reached the upstream after the stop']),
    # halted 不看撤销。
    'm3-halted-ignores-revoked': (RM, '''                let source = tool.sources.iter().find(|s| revoked.contains(*s))?;''',
                                  '''                let source = tool.sources.iter().find(|s| revoked.contains(*s) && false)?;''',
                                  ['refused at the dispatch point']),
    # 停止不进 not_running：暂停照样扣住被停止 Run 的结果。
    'm4-stop-not-in-not-running': (PAUSE, '''        if let Some(why) = unpoisoned(&self.gate.stops).get(run_id) {
            return Some(format!("Run 已停止（{why}）"));
        }
        if let Some(gap)''', '''        if let Some(gap)''', ['the held reply reached the Provider']),
    # Run 结束时立即关闭监督器（不先协作停止在途命令）。
    'm5-release-closes-at-once': (RM, '''            if in_flight == 0 {
                supervisor.close();''', '''            if in_flight == 0 || true {
                supervisor.close();''', ["the command's real end is kept"]),
    # 收束未确认时不保持写入归属。
    'm6-no-hold': (RM, '''        if let Some((group, ProcessCollection::Pending { running, .. })) = process {''',
                   '''        if let Some((group, ProcessCollection::Pending { running, .. })) = process.filter(|_| false) {''',
                   ['the workspace stayed held']),
}

MUTANTS['m4b-pause-ignores-stop'] = (PAUSE, '''unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()''',
    '''unpoisoned(&self.gate.pauses).contains_key(run_id)
            && (unpoisoned(&self.gate.gaps).get(run_id).is_none() && self.is_live(run_id))''',
    ['the held reply reached the Provider'])
MUTANTS['m4c-stop-keeps-pause'] = (RM, '''                unpoisoned(&self.gate.pauses).remove(run_id);
                self.close_endpoint(run_id);''', '''                self.close_endpoint(run_id);''', ['the held reply reached the Provider'])
BASE = os.environ.get('BASE', 'base')
MUTANTS['m7-release-stops-other-runs'] = (RM, '''.filter(|(key, tool)| key.0 == run_id && tool.exec.is_some());''',
    '''.filter(|(key, tool)| key.0 == run_id || tool.exec.is_some());''', ["the other run's command was not touched"])
MUTANTS['m8-settled-forced-flipped'] = (RM, '''                forced: !running.is_empty(),''', '''                forced: running.is_empty(),''',
    ['found gone later'])
MUTANTS['m4b-pause-ignores-stop-round2'] = MUTANTS['m4b-pause-ignores-stop']
only = sys.argv[1:] or list(MUTANTS)
for name in only:
    path, old, new, contains = MUTANTS[name]
    original = open(path).read()
    assert original.count(old) == 1, (name, original.count(old))
    keep = f'/private/tmp/claude-501/-Users-nineofour-Durio-desktop/808ad549-c781-46a4-b39b-4dbe42dfdaa8/scratchpad/{name}.keep'
    shutil.copyfile(path, keep)
    try:
        open(path, 'w').write(original.replace(old, new))
        plan = json.load(open(f'{D}/plans/{BASE}.json'))
        plan['phase'] = 'mutant'
        json.dump(plan, open(f'{D}/plans/{name}.json', 'w'), ensure_ascii=False, indent=2)
        subprocess.run(['pnpm', '-s', 'check:evidence', 'run', f'{D}/plans/{name}.json', f'{D}/manual-mutants/{name}'])
    finally:
        shutil.copyfile(keep, path)
        os.utime(path, None)
    assert open(path).read() == original
    compare = {
        'baseline': f'{D}/manual-mutants/{BASE}/receipt.json',
        'mutant': f'{D}/manual-mutants/{name}/receipt.json',
        'changedInputs': [path],
        'failureContains': contains,
    }
    json.dump(compare, open(f'{D}/plans/compare-{name}.json', 'w'), ensure_ascii=False, indent=2)
    out = subprocess.run(['pnpm', '-s', 'check:evidence', 'compare', f'{D}/plans/compare-{name}.json',
                          f'{D}/manual-mutants/{name}.report.json'], capture_output=True, text=True)
    print(name, out.stdout.strip()[-200:], flush=True)
