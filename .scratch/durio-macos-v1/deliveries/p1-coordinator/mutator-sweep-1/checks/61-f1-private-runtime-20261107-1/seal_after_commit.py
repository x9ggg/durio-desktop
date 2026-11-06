"""Bind ignored worker metadata to the final clean preparation commit; never authorizes runtime."""

import hashlib
import json
from pathlib import Path
import subprocess

from verify_static import ARCHIVE, TREE, WORKER, verify


def write_new(path, value):
    with path.open('x') as stream:
        stream.write(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def main():
    assert subprocess.check_output(['git', 'status', '--porcelain=v1'], cwd=TREE) == b''
    assert subprocess.check_output(['git', 'branch', '--show-current'], cwd=TREE, text=True).strip() == 'codex/p1-61-f1-measurement'
    checked = verify()
    head = checked['receipt_git_head']
    metadata = WORKER / '.measurement-f1'
    assert not (metadata / 'preparation-seal.json').exists(), 'never replace an earlier seal'
    initial = (metadata / 'binding.json').read_bytes()
    binding = json.loads(initial)
    assert binding['runtime_authorized'] is False and binding['worker_head'] is None
    write_new(metadata / 'binding.before-seal.json', binding)
    binding['worker_head'] = head
    binding['head_binding_policy'] = 'Actual final preparation commit, obtained from parent worktree after normal docs hook commit; source pin is separate.'
    binding['remaining'] = ['root review', 'root exclusive Rust/shared-target window',
        'actual compiler/artifact identity', 'fresh exact baseline PASS and full resource proof']
    (metadata / 'binding.json').write_text(json.dumps(binding, ensure_ascii=False, indent=2) + '\n')
    approval = json.loads((metadata / 'root-authorization.json').read_text())
    write_new(metadata / 'root-authorization.before-seal.json', approval)
    approval['worker_head'] = head
    assert approval['exclusive_target_window'] is False and approval['authorized_variants'] == []
    (metadata / 'root-authorization.json').write_text(json.dumps(approval, ensure_ascii=False, indent=2) + '\n')
    seal = {'state': 'ACTUAL_STATIC_SEALED_NOT_RUNTIME_AUTHORIZED', 'source_pin': binding['static_source_pin'],
        'receipt_git_head': head, 'receipt_git_branch': 'codex/p1-61-f1-measurement',
        'receipt_git_owner': str(TREE), 'worker_path': str(WORKER), 'actual_binding': str(metadata / 'binding.json'),
        'actual_binding_sha256': hashlib.sha256((metadata / 'binding.json').read_bytes()).hexdigest(),
        'archive_path': str(ARCHIVE), 'source_manifest_sha256': binding['source_manifest_sha256'],
        'runtime_manifest_sha256': hashlib.sha256((metadata / 'runtime-manifest.json').read_bytes()).hexdigest(),
        'short_tmp_identity_sha256': hashlib.sha256((metadata / 'short-tmp-identity.json').read_bytes()).hexdigest(),
        'runtime_authorized': False, 'exclusive_target_window': False,
        'baseline': 'NOT_RUN', 'mutants': 0, 'shared_target_accessed': False,
        'note': 'Ignored post-commit seal avoids circularly claiming that a committed file contains its own commit SHA. Archive pre-commit binding intentionally has worker_head=null.'}
    write_new(metadata / 'preparation-seal.json', seal)
    checked = verify()
    write_new(metadata / 'static-after-seal.json', checked)
    assert subprocess.check_output(['git', 'status', '--porcelain=v1'], cwd=TREE) == b''
    print(json.dumps(seal, ensure_ascii=False))


if __name__ == '__main__':
    main()
