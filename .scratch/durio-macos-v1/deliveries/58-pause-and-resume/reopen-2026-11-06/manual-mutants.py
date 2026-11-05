"""逐个手工复核冻结批次的 6 个存活与 4 个超时位点；原字节恢复后更新 mtime。"""

import json
import os
from pathlib import Path
import subprocess
import sys


BASE = Path('.scratch/durio-macos-v1/deliveries/58-pause-and-resume/reopen-2026-11-06')
PAUSE = Path('apps/desktop/src-tauri/src/run_manager/pause.rs')
STORE = Path('apps/desktop/src-tauri/src/store/pauses.rs')
MUTANTS = [
    ('parked-drop-stays-true', PAUSE,
     'self.manager.set_parked(self.key, false);',
     'self.manager.set_parked(self.key, true);',
     ['still pausing while work is in flight']),
    ('invalid-key-and', PAUSE,
     'idempotency_key.is_empty() || idempotency_key.len() > MAX_IDEMPOTENCY_KEY',
     'idempotency_key.is_empty() && idempotency_key.len() > MAX_IDEMPOTENCY_KEY',
     ['an invalid pause key is rejected before acceptance']),
    ('maximum-key-refused', PAUSE,
     'idempotency_key.len() > MAX_IDEMPOTENCY_KEY',
     'idempotency_key.len() >= MAX_IDEMPOTENCY_KEY',
     ['暂停请求缺少有效的幂等键']),
    ('live-is-ended', PAUSE,
     'if !self.is_live(run_id) {',
     'if self.is_live(run_id) {',
     ['Run 已结束，不能暂停']),
    ('pause-holds-or', PAUSE,
     'unpoisoned(&self.gate.pauses).contains_key(run_id) && self.not_running(run_id).is_none()',
     'unpoisoned(&self.gate.pauses).contains_key(run_id) || self.not_running(run_id).is_none()',
     ['a live unpaused step does not wait for a resume']),
    ('wait-inverted', PAUSE,
     'None => (!self.pause_holds(&key.0)).then_some(Ok(())),',
     'None => (self.pause_holds(&key.0)).then_some(Ok(())),',
     ['a live unpaused step does not wait for a resume']),
    ('wait-uses-call-id', PAUSE,
     'None => (!self.pause_holds(&key.0)).then_some(Ok(())),',
     'None => (!self.pause_holds(&key.1)).then_some(Ok(())),',
     ['a paused step waits for its run, not its tool-call id']),
    ('ended-watcher-waits', PAUSE,
     'if !current {\n                return true;\n            }',
     'if !current {\n                return false;\n            }',
     ['the pause watcher finishes when its pause has already ended']),
    ('settled-watcher-waits', PAUSE,
     'self.changed(run_id);\n        true\n    }',
     'self.changed(run_id);\n        false\n    }',
     ['the pause watcher finishes after recording the resumable boundary']),
    ('receipt-conflict-error-count', STORE,
     'return Err(rusqlite::Error::StatementChangedRows(0));',
     'return Err(rusqlite::Error::StatementChangedRows(1));',
     ['a key already used names no other pause']),
]


def invoke(*args):
    return subprocess.run(args, check=False)


def main():
    baseline = sys.argv[1]
    selected = set(sys.argv[2:])
    results = []
    for name, path, before, after, diagnostics in MUTANTS:
        if selected and name not in selected:
            continue
        original = path.read_bytes()
        source = original.decode()
        assert source.count(before) == 1, (name, source.count(before))
        output = BASE / 'checks' / name
        assert not output.exists(), output
        try:
            path.write_text(source.replace(before, after))
            patch = subprocess.check_output(['git', 'diff', '--', str(path)])
            invoke('pnpm', '--silent', 'check:evidence', 'run',
                   str(BASE / 'plans/mutant-focused.json'), str(output))
            (output / 'mutant.diff').write_bytes(patch)
        finally:
            path.write_bytes(original)
            os.utime(path, None)
            assert path.read_bytes() == original
        comparison = dict(baseline=baseline, mutant=str(output / 'receipt.json'),
                          changedInputs=[str(path)], failureContains=diagnostics)
        comparison_path = output.with_suffix('.compare.json')
        report_path = output.with_suffix('.report.json')
        comparison_path.write_text(json.dumps(comparison, ensure_ascii=False, indent=2) + '\n')
        invoke('pnpm', '--silent', 'check:evidence', 'compare', str(comparison_path), str(report_path))
        report = json.loads(report_path.read_text())
        results.append(dict(name=name, verdict=report['verdict'],
                            killedBy=report.get('killedBy'), reason=report.get('reason')))
        print(json.dumps(results[-1], ensure_ascii=False), flush=True)
    (BASE / 'checks/manual-summary.json').write_text(json.dumps(results, ensure_ascii=False, indent=2) + '\n')


if __name__ == '__main__':
    main()
