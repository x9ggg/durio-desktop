#!/usr/bin/env python3
"""只运行合成／安全受控用例；逐项还原原字节并 touch，保存失败原始输出与比较。"""
import difflib
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path.cwd()
base = root / '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/repair-2026-11-06'
checks = base / 'checks'
group = 'crates/platform/src/group.rs'
macos = 'crates/platform/src/macos.rs'
relay = 'apps/desktop/src-tauri/src/relay.rs'
cases = {
    'kill-fact': (group, 'attempted = true;', 'attempted = false;', 'baseline-collection-final', ['the attempted kill must survive loss of observation']),
    'owned-group-proof': (group, 'if running_members(platform, group).is_ok_and(|running| running.is_empty()) {', 'if true {', 'baseline-collection-final', ['live descendant']),
    'supervisor-wait': ('crates/supervisor/src/main.rs', '    wait_for_exit(&mut exit).await;\n    (', '    let _ = &mut exit;\n    (', 'baseline-supervisor-final', ['the leader exited; collection: Pending']),
    'supervisor-recheck': ('crates/supervisor/src/main.rs', 'confirm_owned_group(&platform, leader, collection)', 'collection', 'baseline-supervisor-final', ['assertion `left == right` failed']),

    'grace-boundary': (group, 'tokio::time::Instant::now() < grace_ends', 'tokio::time::Instant::now() <= grace_ends', 'baseline-safe-3', ['grace ended exactly now']),
    'kill-boundary': (group, 'tokio::time::Instant::now() >= kill_ends', 'tokio::time::Instant::now() > kill_ends', 'baseline-safe-3', ['stop must end at the kill deadline']),
    'eintr': (macos, 'e.kind() == io::ErrorKind::Interrupted', 'e.kind() != io::ErrorKind::Interrupted', 'baseline-safe-3', ['called `Result::unwrap()` on an `Err` value']),
    'relay-final-check': (relay, 'if !open.contains_key(run_id) {', 'if open.contains_key(run_id) {', 'baseline-relay', ['assertion `left == right` failed']),
}
for name in sys.argv[1:]:
    key = name.removesuffix('-r2')
    if key == 'old-group-or' or key == 'old-group-and':
        file, baseline, diagnostics = group, 'baseline-safe-3', ['owned group member 43 is still running after a denied probe'] if key == 'old-group-or' else ['assertion failed: platform.signals.borrow().is_empty()']
        source = (root / file).read_text()
        start = source.index('pub fn running_members(')
        end = source.index('\nfn observed_running(', start)
        before = source[start:end]
        op = '||' if key == 'old-group-or' else '&&'
        after = '''pub fn running_members(platform: &impl Platform, group: u32) -> io::Result<Vec<u32>> {
    let running = listed_running(platform, group)?;
    if !running.is_empty() OP !matches!(platform.process_group_alive(group), Ok(true)) {
        return Ok(running);
    }
    listed_running(platform, group)
}
'''.replace('OP', op)
    else:
        file, before, after, baseline, diagnostics = cases[key]
    path = root / file
    original = path.read_bytes()
    text = original.decode()
    if text.count(before) != 1:
        raise RuntimeError(f'{name}: expected exactly one mutation site')
    mutated = text.replace(before, after, 1).encode()
    stem = checks / f'manual-{name}'
    if stem.exists():
        raise RuntimeError(f'do not overwrite {stem}')
    plan = json.loads((checks / f'{baseline}.plan.json').read_text())
    plan['phase'] = 'mutant'
    plan_path = stem.with_suffix('.plan.json')
    plan_path.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + '\n')
    stem.with_suffix('.diff.txt').write_text(''.join(difflib.unified_diff(text.splitlines(True), mutated.decode().splitlines(True), fromfile='a/'+file, tofile='b/'+file)))
    try:
        path.write_bytes(mutated)
        os.utime(path, None)
        result = subprocess.run(['pnpm', 'check:evidence', 'run', str(plan_path.relative_to(root)), str(stem.relative_to(root))], capture_output=True)
        stem.with_suffix('.tool.txt').write_bytes(result.stdout + result.stderr)
    finally:
        if path.read_bytes() != mutated:
            raise RuntimeError(f'{name}: source changed concurrently; refusing to overwrite')
        path.write_bytes(original)
        os.utime(path, None)
    comparison = {'baseline':str((checks/baseline/'receipt.json').relative_to(root)), 'mutant':str((stem/'receipt.json').relative_to(root)), 'changedInputs':[file], 'failureContains':diagnostics}
    comparison_path = stem.with_suffix('.compare.json')
    comparison_path.write_text(json.dumps(comparison,ensure_ascii=False,indent=2)+'\n')
    report = stem.with_suffix('.report.json')
    result = subprocess.run(['pnpm','check:evidence','compare',str(comparison_path.relative_to(root)),str(report.relative_to(root))],capture_output=True)
    stem.with_suffix('.compare-tool.txt').write_bytes(result.stdout+result.stderr)
    print(name, result.returncode, report.read_text(),flush=True)
    if result.returncode:
        raise RuntimeError(f'{name}: comparison needs review')
