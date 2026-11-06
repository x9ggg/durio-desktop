"""After the archive commit, bind the ignored worker's real receipt HEAD; never authorize Rust."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def main():
    bound, report = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    assert not report.exists()
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker']); meta = worker / '.measurement55/binding.json'
    actual = json.loads(meta.read_text())
    assert actual == binding and actual['runtime_authorized'] is False
    root = subprocess.check_output(['git', '-C', str(worker), 'rev-parse', '--show-toplevel'], text=True).strip()
    assert not subprocess.check_output(['git', '-C', root, 'status', '--porcelain', '--untracked-files=no'], text=True)
    head = subprocess.check_output(['git', '-C', root, 'rev-parse', 'HEAD'], text=True).strip()
    subprocess.run(['git', '-C', root, 'merge-base', '--is-ancestor', binding['source_pin'], head], check=True)
    actual['receipt_head'] = head
    meta.write_text(json.dumps(actual, indent=2, ensure_ascii=False) + '\n')
    report.parent.mkdir(parents=True, exist_ok=True)
    report.write_text(json.dumps({'state': 'RECEIPT_HEAD_SEALED_RUNTIME_NOT_AUTHORIZED', 'head': head,
        'source_pin': binding['source_pin'], 'binding_sha256': hashlib.sha256(meta.read_bytes()).hexdigest(),
        'runtime_authorized': False, 'shared_target_accessed': False}, indent=2) + '\n')
    print(json.dumps({'head': head, 'report': str(report), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
