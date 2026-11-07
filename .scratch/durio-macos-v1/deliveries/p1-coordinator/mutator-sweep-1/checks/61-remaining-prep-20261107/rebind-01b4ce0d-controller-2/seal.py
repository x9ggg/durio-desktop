"""Bind an ignored prepared worker to its actual parent HEAD; never authorizes runtime."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('bound', type=Path)
    options = parser.parse_args()
    archive = options.bound.resolve()
    initial = json.loads((archive / 'binding.pre-commit.json').read_text())
    tree = Path(initial['receipt_git_owner'])
    worker = Path(initial['worker_path'])
    meta = Path(initial['metadata_path'])
    assert subprocess.check_output(['git', 'status', '--porcelain=v1'], cwd=tree) == b'', 'commit the preparation normally before sealing'
    assert subprocess.check_output(['git', 'diff', '--name-only', initial['static_source_pin'], 'HEAD', '--', '.', ':!.scratch'], cwd=tree) == b'', 'source pin differs; prepare a new worker from the latest committed source'
    assert not (meta / 'sealed.json').exists(), 'preserve old seal; prepare/rebind explicitly into a new attempt'
    current = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=tree, text=True).strip()
    initial['worker_head'] = current
    initial['runtime_authorized'] = False
    initial['runtime_authorization_note'] = 'Sealed source identity only; root must independently approve exact stage/FQN and exclusive target window.'
    (meta / 'binding.json').write_text(json.dumps(initial, ensure_ascii=False, indent=2) + '\n')
    seal = {'worker_head': current, 'source_pin': initial['static_source_pin'], 'runtime_authorized': False,
        'binding_sha256': hashlib.sha256((meta / 'binding.json').read_bytes()).hexdigest()}
    with (meta / 'sealed.json').open('x') as stream:
        json.dump(seal, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps(seal))


if __name__ == '__main__':
    main()
