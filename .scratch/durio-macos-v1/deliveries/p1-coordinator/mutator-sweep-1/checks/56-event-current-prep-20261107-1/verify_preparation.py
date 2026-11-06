"""Static identities only; never reads the shared target or invokes Rust/fixtures."""

import ast
import hashlib
import json
from pathlib import Path
import stat
import subprocess

ARCHIVE = Path(__file__).resolve().parent
TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-56-event-measurement/Durio-desktop')
WORKER = TREE / 'target/mutation-workers/56-event-current'


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def verify():
    source = json.loads((ARCHIVE / 'source-manifest.json').read_text())
    scope = json.loads((ARCHIVE / 'scope.json').read_text())
    metadata = WORKER / '.measurement56'
    binding = json.loads((metadata / 'binding.json').read_text())
    runtime = json.loads((metadata / 'runtime-manifest.json').read_text())
    assert binding['runtime_authorized'] is False and binding['rebind_required'] is False
    assert binding['source_pin'] == source['source_pin'] == scope['source_pin'] == '017b0a5b1eb6da79bf5c81d1f42c77198632d477'
    for variant in ['before', 'after']:
        for name, item in source[variant].items():
            file = ARCHIVE / 'sources' / variant / name
            assert sha(file) == item['sha256'] and stat.S_IMODE(file.stat().st_mode) == item['mode'], name
    for name, item in source['after'].items():
        file = WORKER / name
        assert not file.is_symlink() and sha(file) == item['sha256'], name
    for name, item in runtime['files'].items():
        assert sha(Path(name)) == item['sha256'], name
    for name in ['command.py', 'audit.py', 'scope.json', 'source-manifest.json', 'runtime-manifest.json', 'harness-manifest.json']:
        assert (metadata / name).read_bytes() == (ARCHIVE / name).read_bytes(), name
    assert sha(metadata / 'source-manifest.json') == binding['source_manifest_sha256']
    assert sha(metadata / 'runtime-manifest.json') == binding['runtime_manifest_sha256']
    assert sha(metadata / 'harness-manifest.json') == binding['harness_manifest_sha256']
    harness = json.loads((metadata / 'harness-manifest.json').read_text())
    assert not {'harness-manifest.json', 'binding.json'} & set(harness['files'])
    for name, expected in harness['files'].items():
        assert sha(metadata / name) == expected, name
    short = Path(binding['short_tmp'])
    item = short.stat()
    identity = binding['short_tmp_identity']
    assert short.resolve() == short and not short.is_symlink()
    assert (item.st_uid, item.st_gid, item.st_dev, item.st_ino, stat.S_IMODE(item.st_mode)) == (
        identity['owner_uid'], identity['gid'], identity['device'], identity['inode'], 0o700)
    for scenario, spec in scope['scenarios'].items():
        plans = [json.loads((ARCHIVE / 'plans' / f'{scenario}.{stage}.plan.json').read_text()) for stage in ['baseline', spec['point'], 'restored']]
        assert plans[0] == plans[2] and plans[1] == {**plans[0], 'phase': 'mutant'}
        assert plans[0]['inputs'] == list(source['after']) + scope['stable_harness_inputs']
        assert plans[0]['argv'][:2] == [runtime['python_identity']['executable'], str(metadata / 'command.py')]
        assert plans[0]['expectedTests'] == [spec['fqn']]
        assert not any('<' in arg for arg in plans[0]['argv'])
    assert sha(ARCHIVE / 'fixture.diff') == 'cde393ff889fe564689741d096858700643c7f184b2f0c8202406952ac7db970'
    assert json.loads((ARCHIVE / 'old-prep-preserved.before.json').read_text()) == json.loads((ARCHIVE / 'old-prep-preserved.after.json').read_text())
    assert json.loads((ARCHIVE / 'abi-inheritance.json').read_text())['command_bytes_identical'] is True
    auth = json.loads(Path(binding['root_authorization_path']).read_text())
    assert auth['runtime_authorized'] is auth['exclusive_rust_window'] is False
    assert not Path(binding['root_authorization_path']).is_relative_to(WORKER)
    current_head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=WORKER, text=True).strip()
    if binding['worker_head'] is not None:
        assert current_head == binding['worker_head']
    for file in ARCHIVE.glob('*.py'):
        ast.parse(file.read_text(), filename=file.name)
    return {'state': 'STATIC_PASS', 'source_pin': source['source_pin'], 'worker_head': binding['worker_head'],
        'source_counts': {'before': len(source['before']), 'after': len(source['after'])},
        'each_plan_inputs': len(source['after']) + len(scope['stable_harness_inputs']),
        'runtime_files_verified': len(runtime['files']), 'private_node_only': True,
        'fixture_sha256': sha(ARCHIVE / 'fixture.diff'), 'runtime_authorized': False,
        'shared_target_accessed': False, 'rust_or_fixture_run': False, 'abi_repeated': False}


if __name__ == '__main__':
    print(json.dumps(verify(), ensure_ascii=False))
