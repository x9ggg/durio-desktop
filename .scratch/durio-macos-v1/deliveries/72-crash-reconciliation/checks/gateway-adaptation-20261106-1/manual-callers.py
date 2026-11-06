#!/usr/bin/env python3
"""Verify both adapted callers in a private regular-file source copy."""
from pathlib import Path
import difflib
import hashlib
import json
import os
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[6]
OUT = Path(__file__).resolve().parent
COPY = ROOT / 'target' / 'gateway-adaptation-callers-copy'
SOURCE = 'apps/desktop/src-tauri/src/gateway.rs'
ENGINE = ROOT / 'scripts/agent-checks/evidence.mjs'
IGNORED = {'.git', 'target', '.scratch', '.metrics', 'node_modules', 'sidecars', 'dist', 'build', '.DS_Store'}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def prepare():
    if COPY.exists():
        raise RuntimeError(f'refusing to replace an existing copy: {COPY}')
    shutil.copytree(ROOT, COPY, ignore=lambda directory, names: set(names) & IGNORED, symlinks=True)
    for directory, subdirs, _files in os.walk(ROOT):
        subdirs[:] = [name for name in subdirs if name not in IGNORED]
        source = Path(directory)
        if (source / 'node_modules').is_dir():
            target = COPY / source.relative_to(ROOT) / 'node_modules'
            target.symlink_to(source / 'node_modules', target_is_directory=True)
    (COPY / 'apps/desktop/sidecars').symlink_to(ROOT / 'apps/desktop/sidecars', target_is_directory=True)
    write_json(OUT / 'manual-copy.json', {'sourceRoot': str(ROOT), 'copy': str(COPY), 'sourceSha256': digest(ROOT / SOURCE), 'excluded': sorted(IGNORED)})


def run(name, phase):
    plan = json.loads((OUT / 'plans/exit-ownership-green.json').read_text())
    plan['phase'] = phase
    plan['environment'] += '; private regular-file source copy; shared absolute CARGO_TARGET_DIR=<ticket>/target/mutator-target; timeout is not a kill'
    path = OUT / 'plans' / f'{name}.json'
    write_json(path, plan)
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / 'target/mutator-target'))
    result = subprocess.run(['node', str(ENGINE), 'run', str(path), str(OUT / name)], cwd=COPY, env=env, capture_output=True, text=True)
    (OUT / f'{name}.runner.txt').write_text(result.stdout + result.stderr)
    receipt = json.loads((OUT / name / 'receipt.json').read_text())
    print(name, receipt['verdict'], flush=True)
    return receipt


def replace_once(text, before, after):
    if text.count(before) != 1:
        raise RuntimeError(f'expected one exact anchor: {before!r}')
    return text.replace(before, after)


def main():
    prepare()
    original = (COPY / SOURCE).read_text()
    assert run('callers-baseline', 'green')['verdict'] == 'PASS'
    variants = [
        ('handshake-reaps',
         'exit = observe_child_exit(&platform, pid) => {\n            let (collection, exit) = collect_exited_child(&platform, &mut child, pid, exit).await;',
         'exit = child.wait() => {\n            let (collection, exit) = collect_exited_child(&platform, &mut child, pid, exit.map(|_| ())).await;'),
        ('channel-close-reaps',
         'match tokio::time::timeout(EXIT_AFTER_CLOSE, observe_child_exit(&platform, pid))\n                    .await\n                {\n                    Ok(exit) => {\n                        let (collection, exit) =\n                            collect_exited_child(&platform, &mut child, pid, exit).await;',
         'match tokio::time::timeout(EXIT_AFTER_CLOSE, child.wait())\n                    .await\n                {\n                    Ok(exit) => {\n                        let (collection, exit) =\n                            collect_exited_child(&platform, &mut child, pid, exit.map(|_| ())).await;'),
    ]
    summaries = []
    for name, before, after in variants:
        changed = replace_once(original, before, after)
        (OUT / f'{name}.patch').write_text(''.join(difflib.unified_diff(original.splitlines(True), changed.splitlines(True), fromfile=SOURCE, tofile=SOURCE)))
        (COPY / SOURCE).write_text(changed)
        try:
            receipt = run(name, 'mutant')
            comparison = {'baseline': str(OUT / 'callers-baseline/receipt.json'), 'mutant': str(OUT / name / 'receipt.json'), 'changedInputs': [SOURCE], 'failureContains': ["an exited gateway's finite descendant outlived collection"]}
            path = OUT / 'plans' / f'compare-{name}.json'
            report = OUT / f'compare-{name}.json'
            write_json(path, comparison)
            compared = subprocess.run(['node', str(ENGINE), 'compare', str(path), str(report)], cwd=ROOT, capture_output=True, text=True)
            (OUT / f'compare-{name}.runner.txt').write_text(compared.stdout + compared.stderr)
            summaries.append({'name': name, 'receipt': receipt['verdict'], 'comparison': json.loads(report.read_text())})
            print(name, compared.stdout.strip(), flush=True)
        finally:
            (COPY / SOURCE).write_text(original)
            (COPY / SOURCE).touch()
    restored = run('callers-restored', 'green')
    unchanged = digest(ROOT / SOURCE) == json.loads((OUT / 'manual-copy.json').read_text())['sourceSha256']
    write_json(OUT / 'manual-summary.json', {'variants': summaries, 'restored': restored['verdict'], 'productSourceUnchanged': unchanged})
    assert unchanged and restored['verdict'] == 'PASS'
    assert all(item['comparison']['verdict'] == 'KILLED' for item in summaries)


if __name__ == '__main__':
    main()
