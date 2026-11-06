"""Read-only static checks plus the explicit pre-runtime refusal. Never touches shared target."""

import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from tree_sitter_language_pack import get_parser


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    args = argparse.ArgumentParser()
    args.add_argument('bound', type=Path)
    args.add_argument('new_report', type=Path)
    options = args.parse_args()
    bound = options.bound.resolve()
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker_path'])
    meta = worker / '.measurement-61'
    source = json.loads((bound / 'source-manifest.json').read_text())
    runtime = json.loads((bound / 'runtime-manifest.json').read_text())
    assert binding['runtime_authorized'] is False
    assert json.loads((meta / 'binding.json').read_text())['runtime_authorized'] is False
    assert sha(bound / 'source-manifest.json') == binding['source_manifest_sha256']
    assert sha(bound / 'runtime-manifest.json') == binding['runtime_manifest_sha256']
    assert sha(bound / 'fixture.diff') == binding['fixture_sha256']
    rust = get_parser('rust')
    for name, expected in source['after'].items():
        path = worker / name
        assert not path.is_symlink() and sha(path) == expected['sha256'], name
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode'], name
        if name in source['changed_files'] and name.endswith('.rs'):
            assert not rust.parse(path.read_bytes()).root_node.has_error, name
    for name, expected in runtime['files'].items():
        assert sha(Path(name)) == expected, name
    for item in runtime['links']:
        path = Path(item['link'])
        assert path.is_symlink() and os.readlink(path) == item['target'], path
        assert str(path.resolve(strict=True)) == item['realpath'], path
    for path in [*Path(__file__).parent.glob('*.py'), *meta.glob('*.py')]:
        ast.parse(path.read_text())
    short = Path(binding['short_tmp'])
    identity = json.loads((bound / 'short-tmp-identity.json').read_text())
    info = short.lstat()
    assert short.resolve(strict=True) == short and not short.is_symlink()
    assert (info.st_dev, info.st_ino, info.st_uid, info.st_gid, stat.S_IMODE(info.st_mode)) == (
        identity['device'], identity['inode'], identity['owner_uid'], identity['owner_gid'], 0o700)
    assert max(identity['socket_path_template_utf8_lengths'].values()) < 104
    mappings = json.loads((bound / 'source-map.json').read_text())['rows']
    assert len(mappings) == 20 and len({row['ledger_id'] for row in mappings}) == 20
    patch_checks = []
    for row in mappings:
        path = worker / row['file']
        data = path.read_bytes()
        low, high = row['byte_range']
        assert data[low:high] == row['original_token'].encode()
        changed = data[:low] + row['replacement_token'].encode() + data[high:]
        assert hashlib.sha256(changed).hexdigest() == row['mutant_file_sha256']
        assert not rust.parse(changed).root_node.has_error
        patch = bound / 'mutants' / (row['ledger_id'] + '.diff')
        assert sha(patch) == row['diff_sha256']
        env = {**os.environ, 'GIT_CEILING_DIRECTORIES': str(worker.parent)}
        check = subprocess.run(['git', 'apply', '--check', '--unsafe-paths', str(patch)], cwd=worker, env=env, capture_output=True)
        assert check.returncode == 0, (row['ledger_id'], check.stderr)
        # A throwaway source-only copy tests reverse application. The actual worker remains baseline.
        with tempfile.TemporaryDirectory(prefix='static-reverse-', dir=bound) as tmp:
            reverse = Path(tmp)
            target = reverse / row['file']
            target.parent.mkdir(parents=True)
            target.write_bytes(changed)
            reversed_check = subprocess.run(['git', 'apply', '--check', '--reverse', '--unsafe-paths', str(patch)], cwd=reverse,
                env={**os.environ, 'GIT_CEILING_DIRECTORIES': str(reverse.parent)}, capture_output=True)
            assert reversed_check.returncode == 0, (row['ledger_id'], reversed_check.stderr)
        patch_checks.append(row['ledger_id'])
    plans = sorted((bound / 'plans').rglob('*.json'))
    cases = json.loads((bound / 'cases.json').read_text())
    assert len(plans) == sum(1 + 2 * len(case['points']) for case in cases.values())
    by_fqn = {}
    for path in plans:
        plan = json.loads(path.read_text())
        [fqn] = plan['expectedTests']
        assert fqn in binding['exact_fqn_allowlist']
        signature = {key: value for key, value in plan.items() if key != 'phase'}
        if fqn in by_fqn:
            assert by_fqn[fqn] == signature, 'baseline/mutant/restored parameters differ'
        by_fqn[fqn] = signature
    helpers = '\n'.join((worker / ('apps/desktop/src-tauri/src/run_manager/tests/' + name)).read_text() for name in ['measurement_file_remaining.rs', 'measurement_file_extension.rs', 'measurement_file_controls.rs'])
    assert '.receive_tool(' not in helpers and 'INSERT INTO tool_call' not in helpers
    assert 'gate.tools' not in (worker / 'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_extension.rs').read_text()
    fx = (worker / 'apps/desktop/src-tauri/src/run_manager/tests.rs').read_text()
    assert 'impl Drop for Fx' not in fx
    assert 'let home = account_home;' in fx and 'supervisors.test_account_home(account_home.clone());' in fx
    chosen = plans[0]
    # The called entry exits on runtime_authorized=false before any evidence/cargo/target access.
    refusal = subprocess.run([os.fspath(Path('/Users/nineofour/.local/share/uv/tools/mutator/bin/python')),
        '-B', str(meta / 'execute_one.py'), str(chosen), str(bound / 'SHOULD_NOT_BE_CREATED')], capture_output=True, text=True)
    assert refusal.returncode == 125 and 'REFUSED' in refusal.stdout
    assert not (bound / 'SHOULD_NOT_BE_CREATED').exists()
    report = {'state': 'STATIC_PASS_NOT_COMPILED_OR_RUN', 'source_pin': binding['static_source_pin'],
        'source_files_verified': len(source['after']), 'runtime_files_verified': len(runtime['files']),
        'runtime_links_verified': len(runtime['links']), 'single_point_forward_reverse_patch_checks': patch_checks,
        'same_parameter_plans': len(plans), 'exact_fqns': len(by_fqn), 'refusal': {
            'exit_code': refusal.returncode, 'stdout': refusal.stdout, 'stderr': refusal.stderr},
        'shared_target_accessed': False, 'rust_compiler_or_fixture_run': False, 'runtime_authorized': False,
        'limitations': ['Rust was syntax parsed only; no typecheck or baseline.', 'K/S requires actual fresh baseline, exact failure cause, artifact/resource audit and project compare.']}
    with options.new_report.open('x') as stream:
        json.dump(report, stream, ensure_ascii=False, indent=2)
        stream.write('\n')
    print(json.dumps({key: report[key] for key in ['state', 'source_files_verified', 'runtime_files_verified', 'runtime_links_verified', 'same_parameter_plans', 'exact_fqns', 'runtime_authorized']}))


if __name__ == '__main__':
    main()
