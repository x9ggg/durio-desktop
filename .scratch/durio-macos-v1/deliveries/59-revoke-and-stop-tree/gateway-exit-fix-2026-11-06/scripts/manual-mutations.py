#!/usr/bin/env python3
"""在本独立树串行验证定向变异；每轮恢复原字节并更新 mtime。不向进程发清理信号。"""
import difflib
import json
import os
from pathlib import Path
import subprocess

root = Path.cwd()
delivery = Path('.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/gateway-exit-fix-2026-11-06')
source = Path('apps/desktop/src-tauri/src/gateway.rs')
original = source.read_text()
if (delivery/'checks/manual-baseline').exists():
    raise SystemExit('existing evidence is immutable; copy this driver to a fresh delivery before rerunning')

def replace(text, old, new, count=1):
    if text.count(old) != count:
        raise RuntimeError(f'expected {count} exact mutation anchors: {old!r}')
    return text.replace(old, new)

def monitor_reaped(text):
    text = replace(text, 'exit = observe_child_exit(&platform, pid) => {', 'exit = child.wait() => {', 2)
    return replace(text, 'collect_exited_child(&platform, &mut child, pid, exit).await',
                   'collect_exited_child(&platform, &mut child, pid, exit.map(|_| ())).await', 2)

mutations = [
    ('without-recheck', lambda s: replace(s,
        'let stopped = confirm_after_exit(platform, pid, stopped).await;',
        'let stopped = stopped;'), 'a confirmed exit must retain the actual signal fact'),
    ('without-independent-wait', lambda s: replace(s,
        'let _ = tokio::time::timeout(KILL_WAIT, observe_child_exit(platform, pid)).await;',
        '// mutation: omitted independent wait'), 'a confirmed exit must retain the actual signal fact'),
    ('monitor-reaps-before-collection', monitor_reaped,
        "an exited gateway's finite descendant outlived collection"),
    ('wrong-forced-fact', lambda s: replace(replace(s,
        'GroupStop::Collected { forced: false } => Collected::OnTerminate,',
        'GroupStop::Collected { forced: false } => Collected::AfterKill,'),
        'GroupStop::Collected { forced: true } => Collected::AfterKill,',
        'GroupStop::Collected { forced: true } => Collected::OnTerminate,'),
        'a confirmed exit must retain the actual signal fact'),
    ('without-os-ownership', lambda s: replace(s,
        '    if let Err(error) = platform.child_exited(pid) {\n        return Collected::Unconfirmed(error.kind());\n    }\n',
        ''), 'an unverified child cannot pin a signal target'),
    ('inverse-owned-child-guard', lambda s: replace(s,
        'if child.id() != Some(pid) {', 'if child.id() == Some(pid) {'),
        'a reaped or different child does not own this group'),
]

plan = json.loads((delivery/'plans/manual-base.json').read_text())

def run(name, phase):
    current = dict(plan, phase=phase)
    path = delivery/'plans'/f'manual-{name}.json'
    path.write_text(json.dumps(current, ensure_ascii=False, indent=2)+'\n')
    out = delivery/'checks'/f'manual-{name}'
    result = subprocess.run(['pnpm', 'check:evidence', 'run', str(path), str(out)], check=False)
    receipt = json.loads((out/'receipt.json').read_text())
    print(json.dumps({'name': name, 'exit': result.returncode, 'verdict': receipt['verdict']}, ensure_ascii=False), flush=True)
    return out

try:
    baseline = run('baseline', 'green')
    if json.loads((baseline/'receipt.json').read_text())['verdict'] != 'PASS':
        raise RuntimeError('baseline must pass before mutation')
    for name, change, diagnostic in mutations:
        changed = change(original)
        patch = ''.join(difflib.unified_diff(original.splitlines(True), changed.splitlines(True),
                                            fromfile=str(source), tofile=str(source)))
        (delivery/'checks'/f'manual-{name}.patch').write_text(patch)
        source.write_text(changed)
        os.utime(source, None)
        try:
            out = run(name, 'mutant')
            comparison = {'baseline': str(baseline/'receipt.json'), 'mutant': str(out/'receipt.json'),
                          'changedInputs': [str(source)], 'failureContains': [diagnostic]}
            path = delivery/'plans'/f'compare-{name}.json'
            path.write_text(json.dumps(comparison, ensure_ascii=False, indent=2)+'\n')
            subprocess.run(['pnpm', 'check:evidence', 'compare', str(path),
                            str(delivery/'checks'/f'compare-{name}.json')], check=True)
        finally:
            source.write_text(original)
            os.utime(source, None)
    run('restored', 'green')
finally:
    source.write_text(original)
    os.utime(source, None)
