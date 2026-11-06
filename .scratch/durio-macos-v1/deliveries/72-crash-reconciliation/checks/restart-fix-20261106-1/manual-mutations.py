#!/usr/bin/env python3
"""Sequential evidence comparisons in a private regular-file source copy."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[6]
OUT = Path(__file__).resolve().parent
COPY = ROOT / 'target' / 'restart-fix-manual-copy'
SOURCE = 'apps/desktop/src-tauri/src/store/recovery.rs'
REVIEW = 'apps/desktop/src-tauri/src/review.rs'
ENGINE = ROOT / 'scripts/agent-checks/evidence.mjs'
IGNORED = {'.git', 'target', '.scratch', '.metrics', 'node_modules', 'sidecars', 'dist', 'build', '.DS_Store'}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def prepare():
    if COPY.exists():
        raise RuntimeError(f'refusing to replace an existing source copy: {COPY}')
    shutil.copytree(ROOT, COPY, ignore=lambda directory, names: set(names) & IGNORED, symlinks=True)
    for directory, subdirs, _files in os.walk(ROOT):
        subdirs[:] = [name for name in subdirs if name not in IGNORED]
        source = Path(directory)
        if (source / 'node_modules').is_dir():
            target = COPY / source.relative_to(ROOT) / 'node_modules'
            target.symlink_to(source / 'node_modules', target_is_directory=True)
    (COPY / 'apps/desktop/sidecars').symlink_to(ROOT / 'apps/desktop/sidecars', target_is_directory=True)
    write_json(OUT / 'manual-copy.json', {'root': str(ROOT), 'copy': str(COPY), 'sources': {name: sha(ROOT / name) for name in [SOURCE, REVIEW]}, 'excluded': sorted(IGNORED)})


def run_plan(name, phase):
    plan = json.loads((OUT / 'plans/recovery-green-3.json').read_text())
    plan['phase'] = phase
    plan['environment'] += '; regular-file source copy in ticket target; shared CARGO_TARGET_DIR=<ticket worktree>/target/mutator-target; no timeout is accepted as a kill'
    plan_path = OUT / 'plans' / f'{name}.json'
    write_json(plan_path, plan)
    env = os.environ.copy()
    env['CARGO_TARGET_DIR'] = str(ROOT / 'target/mutator-target')
    result = subprocess.run(['node', str(ENGINE), 'run', str(plan_path), str(OUT / name)], cwd=COPY, env=env, text=True, capture_output=True)
    (OUT / f'{name}.runner.txt').write_text(result.stdout + result.stderr)
    receipt = json.loads((OUT / name / 'receipt.json').read_text())
    print(name, receipt['verdict'], receipt['process'], flush=True)
    return receipt


def main():
    prepare()
    original = {name: (COPY / name).read_text() for name in [SOURCE, REVIEW]}
    baseline = run_plan('manual-baseline', 'green')
    if baseline['verdict'] != 'PASS':
        raise RuntimeError('the private-copy baseline must pass before any mutation')
    variants = [
        ('result-column', SOURCE, '|r| r.get(0),', '|r| r.get(1),', ['the batch result was recorded after the writer settled']),
        ('call-selection', SOURCE,
         "WHERE json_extract(collection, '$.state') = 'pending' ORDER BY rowid",
         "WHERE state = 'running' ORDER BY rowid",
         ['the UI still says held but the pending command no longer holds Workspace writes']),
        ('call-ownership', SOURCE,
         "WHERE json_extract(collection, '$.state') = 'pending'\n         OR (state = 'running'",
         "WHERE 0\n         OR (state = 'running'",
         ['the real exit stays recorded and the UI says pending, but restart released Workspace writes']),
        ('instance-selection', SOURCE,
         "WHERE json_extract(i.collection, '$.state') = 'pending' ORDER BY i.rowid",
         "WHERE i.ended_at IS NULL ORDER BY i.rowid",
         ['unresolved Run/job instances hold actual Workspace writes']),
        ('instance-ownership', SOURCE,
         "WHERE i.ended_at IS NULL OR json_extract(i.collection, '$.state') = 'pending'",
         "WHERE i.ended_at IS NULL OR 0",
         ['unresolved Run/job instances hold actual Workspace writes']),
        ('prior-result', SOURCE,
         "AND (NOT EXISTS (SELECT 1 FROM change_batch_result x WHERE x.batch_id = b.id)\n                OR b.run_id IN (SELECT run_id FROM unsettled_writer))",
         "AND NOT EXISTS (SELECT 1 FROM change_batch_result x WHERE x.batch_id = b.id)",
         ['unresolved Run/job instances hold actual Workspace writes']),
        ('outcome-preserved', SOURCE,
         "WHERE state = 'running' AND (handed_over_at IS NOT NULL OR process_leader IS NOT NULL)\",",
         "WHERE (state = 'running' OR json_extract(collection, '$.state') = 'pending') AND (handed_over_at IS NOT NULL OR process_leader IS NOT NULL)\",",
         ['assertion `left == right` failed', 'Unknown', 'exit_code: 5']),
        ('collected-excluded', SOURCE,
         "WHERE json_extract(i.collection, '$.state') = 'pending' ORDER BY i.rowid",
         "WHERE json_extract(i.collection, '$.state') IN ('pending', 'collected') ORDER BY i.rowid",
         ['Leftovers {']),
        ('result-guard', REVIEW,
         '''    if CoreStore::lock(store)?
        .batch_has_unsettled_writers(batch_id)
        .map_err(|e| format!("没能核对批次写入者的收束状态：{e}"))?
    {
        return Err("写入者收束尚未确认，批次结果继续等待核对".into());
    }
''', '',
         ['a result cannot be final while collection is Pending']),
    ]
    summaries = []
    for name, source, before, after, diagnostic in variants:
        text = original[source]
        if text.count(before) != 1:
            raise RuntimeError(f'{name}: replacement must be unique, found {text.count(before)}')
        (COPY / source).write_text(text.replace(before, after))
        (OUT / f'manual-{name}.diff.txt').write_text(subprocess.run(['diff', '-u', str(ROOT/source), str(COPY/source)], capture_output=True, text=True).stdout)
        try:
            receipt = run_plan(f'manual-{name}', 'mutant')
            comparison = {'baseline': str(OUT/'manual-baseline/receipt.json'), 'mutant': str(OUT/f'manual-{name}/receipt.json'), 'changedInputs': [source], 'failureContains': diagnostic}
            plan = OUT / 'plans' / f'compare-{name}.json'
            report = OUT / f'compare-{name}.json'
            write_json(plan, comparison)
            result = subprocess.run(['node', str(ENGINE), 'compare', str(plan), str(report)], cwd=ROOT, text=True, capture_output=True)
            (OUT/f'compare-{name}.runner.txt').write_text(result.stdout+result.stderr)
            summaries.append({'name': name, 'receipt': receipt['verdict'], 'comparison': json.loads(report.read_text())})
            print(name, result.stdout.strip(), flush=True)
        finally:
            (COPY / source).write_text(text)
            (COPY / source).touch()
    restored = run_plan('manual-restored', 'green')
    source_hashes = {name: sha(ROOT/name) for name in original}
    write_json(OUT/'manual-summary.json', {'variants': summaries, 'restored': restored['verdict'], 'sourceUnchanged': source_hashes == json.loads((OUT/'manual-copy.json').read_text())['sources']})
    if restored['verdict'] != 'PASS' or any(item['comparison']['verdict'] != 'KILLED' for item in summaries):
        sys.exit(1)


if __name__ == '__main__':
    main()
