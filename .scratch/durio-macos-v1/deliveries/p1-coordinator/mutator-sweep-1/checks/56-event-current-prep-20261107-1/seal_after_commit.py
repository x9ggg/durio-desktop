"""Seal actual parent HEAD into ignored worker/control only; never authorizes runtime."""

import hashlib
import json
from pathlib import Path
import subprocess

ARCHIVE = Path(__file__).resolve().parent
TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-56-event-measurement/Durio-desktop')
WORKER = TREE / 'target/mutation-workers/56-event-current'


def main():
    assert not subprocess.check_output(['git', 'status', '--porcelain=v1'], cwd=TREE).strip(), 'normal preparation commit must be clean first'
    head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=TREE, text=True).strip()
    file = WORKER / '.measurement56/binding.json'
    binding = json.loads(file.read_text())
    assert binding['runtime_authorized'] is False
    assert binding['worker_head'] in [None, head]
    binding['worker_head'] = head
    binding['pending'] = ['Root later activates stable runtime/synthetic-TLS flags before first baseline and grants one external stage window.']
    file.write_text(json.dumps(binding, ensure_ascii=False, indent=2) + '\n')
    auth_file = Path(binding['root_authorization_path'])
    auth = json.loads(auth_file.read_text())
    assert auth['runtime_authorized'] is auth['exclusive_rust_window'] is False
    auth['worker_head'] = head
    auth['stable_binding_sha256'] = hashlib.sha256(file.read_bytes()).hexdigest()
    auth_file.write_text(json.dumps(auth, ensure_ascii=False, indent=2) + '\n')
    requests = auth_file.parent / 'requests'
    requests.mkdir(exist_ok=False)
    for template in (ARCHIVE / 'requests').glob('*.json'):
        request = json.loads(template.read_text())
        assert request['runtime_authorized'] is request['exclusive_rust_window'] is False
        request['worker_head'] = head
        request['stable_binding_sha256'] = auth['stable_binding_sha256']
        with (requests / template.name).open('x') as stream:
            stream.write(json.dumps(request, ensure_ascii=False, indent=2) + '\n')
    result = {'state': 'SEALED_NOT_RUNTIME_AUTHORIZED', 'source_pin': binding['source_pin'], 'worker_head': head,
        'binding_path': str(file), 'binding_sha256': hashlib.sha256(file.read_bytes()).hexdigest(),
        'root_authorization': str(auth_file), 'runtime_authorized': False, 'shared_target_accessed': False}
    result['concrete_stage_requests'] = str(requests)
    seal = WORKER / '.measurement56/preparation-seal.json'
    with seal.open('x') as stream:
        stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps(result, ensure_ascii=False))


if __name__ == '__main__':
    main()
