"""Read-only source/runtime/private-root validation; no compiler, fixture or target access."""

import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess

ARCHIVE = Path(__file__).resolve().parent
TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-f1-measurement/Durio-desktop')
WORKER = TREE / 'target/mutation-workers/61-f1-current'


def digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def verify(expected='baseline'):
    source = json.loads((ARCHIVE / 'source-manifest.json').read_text())
    metadata = WORKER / '.measurement-f1'
    binding = json.loads((metadata / 'binding.json').read_text())
    assert str(WORKER) == binding['worker_path']
    assert binding['static_source_pin'] == source['source_pin'] == 'a8b290b397b18782eeb06a55cb54f95dcaab6395'
    assert digest(metadata / 'source-manifest.json') == binding['source_manifest_sha256']
    for name, item in source['after'].items():
        file = WORKER / name
        assert not file.is_symlink() and stat.S_IMODE(file.lstat().st_mode) == item['mode'], name
        expected_hash = source['variants'][expected] if name == source['target_file'] else item['sha256']
        assert digest(file) == expected_hash, name
    for name in ['source-manifest.json', 'runtime-manifest.json', 'short-tmp-identity.json', 'environment.json', 'command.py']:
        assert (ARCHIVE / name).read_bytes() == (metadata / name).read_bytes(), name
    runtime = json.loads((metadata / 'runtime-manifest.json').read_text())
    for name, expected_hash in runtime['files'].items():
        assert digest(Path(name)) == expected_hash, name
    for item in runtime['links']:
        link = Path(item['link'])
        assert link.is_symlink() and os.readlink(link) == item['target'], item
        assert str(link.resolve(strict=True)) == item['realpath'], item
    for item in runtime['dependency_trees'].values():
        link = Path(item['path'])
        assert os.readlink(link) == item['link'] and str(link.resolve(strict=True)) == item['realpath'], item['path']
    identity = json.loads((metadata / 'short-tmp-identity.json').read_text())
    short = Path(identity['actual_path'])
    actual = short.lstat()
    assert short.resolve(strict=True) == short and short.is_dir() and not short.is_symlink()
    assert (actual.st_uid, actual.st_gid, actual.st_dev, actual.st_ino, stat.S_IMODE(actual.st_mode)) == (
        identity['owner_uid'], identity['owner_gid'], identity['device'], identity['inode'], identity['mode'])
    assert actual.st_uid == os.getuid() and identity['mode'] == 0o700
    baseline = json.loads((ARCHIVE / 'baseline.plan.json').read_text())
    assert baseline == json.loads((ARCHIVE / 'restored.plan.json').read_text())
    for point in ['r30', 'r32', 'r33', 'r34']:
        assert json.loads((ARCHIVE / f'mutants/{point}.plan.json').read_text()) == {**baseline, 'phase': 'mutant'}
    for name in baseline['inputs']:
        file = WORKER / name
        assert file.exists() and not file.is_symlink(), name
    for name in ['prepare.py', 'command.py', 'audit.py', 'execute_one.py', 'verify_static.py', 'seal_after_commit.py']:
        ast.parse((ARCHIVE / name).read_text())
    old = json.loads((ARCHIVE / 'old-package.before.json').read_text())
    old_after = json.loads((ARCHIVE / 'old-package.after.json').read_text())
    assert old['files'] == old_after['files']
    for name, item in old['files'].items():
        file = Path(old['path']) / name
        assert digest(file) == item['sha256'] and stat.S_IMODE(file.stat().st_mode) == item['mode'], name
    owner = subprocess.check_output(['git', 'rev-parse', '--show-toplevel'], cwd=WORKER, text=True).strip()
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=WORKER, text=True).strip()
    assert owner == str(TREE)
    if binding['worker_head'] is not None:
        assert binding['worker_head'] == head
    return {'state': 'STATIC_PASS', 'source_pin': source['source_pin'], 'receipt_git_head': head,
        'worker_head_sealed': binding['worker_head'] is not None, 'variant': expected,
        'source_files_verified': len(source['after']), 'runtime_files_verified': len(runtime['files']),
        'runtime_links_verified': len(runtime['links']), 'old_package_files_preserved': len(old['files']),
        'short_tmp': identity, 'shared_target_accessed': False, 'compiler_or_fixture_run': False,
        'runtime_authorized': binding['runtime_authorized']}


if __name__ == '__main__':
    argument = argparse.ArgumentParser()
    argument.add_argument('--variant', choices=['baseline', 'r30', 'r32', 'r33', 'r34'], default='baseline')
    argument.add_argument('--output', type=Path)
    args = argument.parse_args()
    result = verify(args.variant)
    if args.output:
        with args.output.open('x') as stream:
            stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps(result, ensure_ascii=False))
