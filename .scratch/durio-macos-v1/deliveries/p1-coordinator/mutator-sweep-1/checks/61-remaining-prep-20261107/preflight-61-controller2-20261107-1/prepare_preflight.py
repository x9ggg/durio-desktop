"""Verify private source/runtime and version-only tools; prepare a false gate.

Never builds, runs a fixture, imports a runner, reads shared target, or activates.
"""

import ast
from datetime import datetime, timezone
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys


TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop')
BASE = TREE / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107'
OLD = BASE / 'bound-extension-01b4ce0d-controller-2'
OUT = BASE / 'bound-extension-01b4ce0d-controller-2-preflight-1'
WORKER = TREE / 'target/mutation-workers/61-extension-01b4ce0d-1'
OLD_META = WORKER / '.measurement-61-v2'
META = WORKER / '.measurement-61-v2-preflight-1'
PREP = Path(__file__).resolve().parent


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    raw = (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode()
    with path.open('xb') as stream:
        stream.write(raw)
    return sha(raw)


def copy(path, raw):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as stream:
        stream.write(raw)


def file_sha(path):
    before = path.lstat()
    assert stat.S_ISREG(before.st_mode), ('not a regular private file', str(path))
    with path.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    after = path.lstat()
    identity = lambda item: (item.st_dev, item.st_ino, item.st_size, item.st_mode, item.st_mtime_ns)
    assert identity(before) == identity(after), ('changed while hashing', str(path))
    return digest


def inventory(root):
    return {str(path.relative_to(root)): file_sha(path)
        for path in sorted(root.rglob('*')) if path.is_file()}


def query(name, argv, environment):
    assert name not in {'build', 'test'}
    result = subprocess.run(argv, cwd=WORKER, env=environment, capture_output=True, timeout=30)
    copy(PREP / (name + '.stdout.txt'), result.stdout)
    copy(PREP / (name + '.stderr.txt'), result.stderr)
    assert result.returncode == 0, (name, result.returncode)
    return {'argv': argv, 'exit_code': result.returncode,
        'stdout_sha256': sha(result.stdout), 'stderr_sha256': sha(result.stderr),
        'stdout': result.stdout.decode(), 'only_version_or_resolution_query': True}


def tool(path):
    path = Path(path)
    actual = path.resolve(strict=True)
    info = actual.stat()
    return {'invocation': str(actual), 'realpath': str(actual),
        'sha256': file_sha(actual), 'bytes': info.st_size, 'mode': stat.S_IMODE(info.st_mode)}


def main():
    assert not OUT.exists() and not META.exists(), 'preserve all previous attempts'
    preserved = {'old_archive_path': str(OLD), 'old_archive_files': inventory(OLD),
        'old_metadata_path': str(OLD_META), 'old_metadata_files': inventory(OLD_META)}
    binding = json.loads((OLD_META / 'binding.json').read_bytes())
    assert binding['runtime_authorized'] is False
    assert binding['worker_path'] == str(WORKER)
    source_raw = (OLD_META / 'source-manifest.json').read_bytes()
    assert sha(source_raw) == binding['source_manifest_sha256']
    source = json.loads(source_raw)
    assert len(source['after']) == 339
    source_results = {}
    for name, expected in source['after'].items():
        path = WORKER / name
        assert path.is_relative_to(WORKER) and '..' not in Path(name).parts
        info = path.lstat()
        digest = file_sha(path)
        assert digest == expected['sha256'] and info.st_size == expected['bytes']
        assert stat.S_IMODE(info.st_mode) == expected['mode']
        source_results[name] = {'sha256': digest, 'bytes': info.st_size, 'mode': stat.S_IMODE(info.st_mode)}
    actual_targets = {name: source_results[name]['sha256'] for name in source['target_files']}
    assert actual_targets == source['variants']['baseline'], 'source is not the baseline variant'

    runtime_raw = (OLD_META / 'runtime-manifest.json').read_bytes()
    assert sha(runtime_raw) == binding['runtime_manifest_sha256']
    runtime = json.loads(runtime_raw)
    inherited_raw = Path(runtime['base_manifest_path']).read_bytes()
    assert sha(inherited_raw) == runtime['base_manifest_sha256']
    inherited = json.loads(inherited_raw)
    assert inherited['frozen_root'] == runtime['frozen_root'] == binding['runtime_root']
    frozen = Path(runtime['frozen_root'])
    files = {**inherited['files'], **runtime['external_source_files']}
    allowed_external = {sys.executable, *runtime['external_source_files']}
    for name, expected in files.items():
        path = Path(name)
        assert path.is_relative_to(frozen) or name in allowed_external
        assert file_sha(path) == expected, ('runtime dependency differs', name)
    links = [*inherited['links'], *runtime['new_worker_links']]
    for item in links:
        path = Path(item['link'])
        assert path.is_relative_to(frozen) or path.is_relative_to(WORKER) or (
            path.is_relative_to(Path(runtime['protocol_owner']))
            and Path(item['realpath']).is_relative_to(frozen))
        assert path.is_symlink() and os.readlink(path) == item['target']
        assert str(path.resolve(strict=True)) == item['realpath']
    for item in inherited['dependency_trees'].values():
        path = Path(item['path'])
        assert path.is_relative_to(frozen)
        assert os.readlink(path) == item['link'] and str(path.resolve(strict=True)) == item['realpath']
    for name, expected in runtime['selected_leaf_observations'].items():
        path = frozen / name
        actual = path.resolve(strict=True)
        info = actual.stat()
        assert str(actual) == expected['realpath'] and file_sha(actual) == expected['sha256']
        assert info.st_size == expected['bytes'] and stat.S_IMODE(info.st_mode) == expected['mode']
    assert file_sha(Path(runtime['protocol_source_manifest_path'])) == runtime['protocol_source_manifest_sha256']

    blocked_names = {
        'DURIO_TEST_SUPERVISOR', 'RUSTDOCFLAGS', 'CARGO_BUILD_TARGET', 'RUSTFLAGS',
        'CARGO_ENCODED_RUSTFLAGS', 'RUSTC_WRAPPER', 'RUSTC_WORKSPACE_WRAPPER', 'RUSTC',
        'NODE_OPTIONS', 'CARGO_BUILD_RUSTFLAGS', 'PYTHONPATH', 'PYTHONHOME', 'NODE_PATH',
    }
    blocked = sorted(name for name in os.environ if name.startswith('DYLD_')
        or name in blocked_names or name.startswith('CARGO_TARGET_') and name.endswith('_RUSTFLAGS'))
    assert not blocked, ('environment injection variables present; values are not recorded', blocked)
    query_environment = dict(os.environ)
    query_environment.pop('CARGO_TARGET_DIR', None)
    rustup = shutil.which('rustup')
    assert rustup
    cargo_resolution = query('rustup-which-cargo', [rustup, 'which', 'cargo'], query_environment)
    rustc_resolution = query('rustup-which-rustc', [rustup, 'which', 'rustc'], query_environment)
    cargo_path = Path(cargo_resolution['stdout'].strip()).resolve(strict=True)
    rustc_path = Path(rustc_resolution['stdout'].strip()).resolve(strict=True)
    assert cargo_path.parent == rustc_path.parent
    tools = json.loads((OLD_META / 'tool-manifest.json').read_bytes())
    for name in ['python3', 'node']:
        current = tool(tools[name]['invocation'])
        assert current == tools[name], ('private runtime tool drift', name)
    tools['cargo'] = tool(cargo_path)
    tools['rustc'] = tool(rustc_path)
    for name, path in [('cargo', cargo_path), ('rustc', rustc_path)]:
        launcher = shutil.which(name)
        tools[name]['launcher'] = launcher
        tools[name]['launcher_realpath'] = str(Path(launcher).resolve(strict=True))
    cargo_version = query('cargo-version', [str(cargo_path), '--version', '--verbose'], query_environment)
    rustc_version = query('rustc-version', [str(rustc_path), '-vV'], query_environment)
    node_version = query('node-version', [tools['node']['invocation'], '--version'], query_environment)
    tools['cargo']['version'] = cargo_version['stdout']
    tools['rustc']['version'] = rustc_version['stdout']
    tools['state'] = 'ACTUAL_PRIVATE_TOOLS_VERSION_ONLY_VERIFIED_BEFORE_ACTIVATION'
    tools['historical_compiler_is_not_current_execution_identity'] = True
    environment = json.loads((OLD_META / 'environment.json').read_bytes())
    environment['PATH'] = str(cargo_path.parent) + os.pathsep + os.environ['PATH']
    assert shutil.which('rustc', path=environment['PATH']) == str(rustc_path)
    assert shutil.which('cargo', path=environment['PATH']) == str(cargo_path)

    OUT.mkdir()
    META.mkdir()
    dump(OUT / 'preserved-controller2.json', preserved)
    for name in ['source-manifest.json', 'source-map.json', 'cases.json', 'short-tmp-identity.json']:
        raw = (OLD_META / name).read_bytes()
        copy(OUT / name, raw)
        copy(META / name, raw)
    runtime['state'] = 'REUSED_FROZEN_PRIVATE_CLOSURE_FRESHLY_VERIFIED_BEFORE_ACTIVATION'
    runtime['full_closure_fresh_verification_performed'] = True
    runtime['fresh_verification_required_in_granted_window'] = False
    runtime['fresh_verification_record'] = str(OUT / 'preflight-report.json')
    runtime['reverify_for_input_drift_not_window_nonce_only'] = True
    runtime['runtime_authorized'] = False
    hashes = {'source_manifest_sha256': sha(source_raw)}
    for name, value, key in [('runtime-manifest.json', runtime, 'runtime_manifest_sha256'),
                            ('tool-manifest.json', tools, 'tool_manifest_sha256'),
                            ('environment.json', environment, 'environment_sha256')]:
        hashes[key] = dump(OUT / name, value)
        copy(META / name, (OUT / name).read_bytes())
    runners = ['command.py', 'audit.py', 'execute_one.py', 'runtime_manifest.py', 'authorization.py']
    for name in runners:
        raw = (OLD_META / name).read_bytes()
        ast.parse(raw)
        copy(META / name, raw)
    binding.update(hashes)
    binding.update({'metadata_path': str(META), 'worker_head': None,
        'runtime_authorized': False, 'root_scope_reviewed': False, 'compiler_cache_preflight': None,
        'compiler_identity': {name: tools[name] for name in ['cargo', 'rustc']},
        'execution_root': str(OUT / 'execution-root-1'),
        'root_authorization_path': str(META / 'root-authorization.json'), 'semantic_scope_files': {},
        'preflight_report_path': str(OUT / 'preflight-report.json'),
        'runtime_authorization_note': 'Preflight only; source-only seal and a separate exact group root lease remain required.',
        'remaining': ['normal archive commit and source-only seal', 'root exact-group sole lease',
            'fresh no-other-Rust/target-handles and >=4GiB new build gate',
            'actual compiler artifact and normal finite resource audit']})
    cases = json.loads((OUT / 'cases.json').read_bytes())
    for case in cases:
        scope = json.loads((OLD / 'scopes' / (case + '.json')).read_bytes())
        scope.update(hashes)
        path = OUT / 'scopes' / (case + '.json')
        binding['semantic_scope_files'][case] = dump(path, scope)
        copy(META / 'scopes' / (case + '.json'), path.read_bytes())
    dump(OUT / 'binding.pre-commit.json', binding)
    dump(META / 'binding.json', binding)
    lease = json.loads((OLD / 'root-authorization.template.json').read_bytes())
    lease.update(hashes)
    dump(OUT / 'root-authorization.template.json', lease)
    dump(META / 'root-authorization.json', lease)
    first_scope = json.loads((OUT / 'scopes/wire-first.json').read_bytes())
    first_lease = {**lease, 'semantic_scope_sha256': binding['semantic_scope_files']['wire-first'],
        'authorized_fqns': first_scope['authorized_fqns'], 'authorized_variants': first_scope['authorized_variants']}
    dump(OUT / 'root-authorization.wire-first.unauthorized.template.json', first_lease)
    generator_path = BASE / 'rebind-01b4ce0d-controller-2/plans.py'
    spec = importlib.util.spec_from_file_location('controller2_plan_metadata', generator_path)
    plans = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(plans)
    plans.PYTHON = tools['python3']['invocation']
    plans.CASES = cases
    rows = json.loads((OUT / 'source-map.json').read_bytes())['rows']
    plans.generate_plans(OUT, WORKER, META, binding['static_source_pin'], source['after'], rows, runtime)
    commands_path = OUT / 'commands.json'
    commands = json.loads(commands_path.read_bytes())
    for entry in commands['comparisons']:
        entry['single_patch'] = str(BASE / 'bound-extension-01b4ce0d-1/mutants' / (entry['point'] + '.diff'))
    commands_path.write_text(json.dumps(commands, ensure_ascii=False, indent=2) + '\n')
    source_reference = json.loads((OLD / 'source-reference.json').read_bytes())
    dump(OUT / 'source-reference.json', source_reference)
    group_plan_raw = (OLD / 'group-plan.json').read_text().replace(str(OLD), str(OUT)).replace(str(OLD_META), str(META))
    copy(OUT / 'group-plan.json', group_plan_raw.encode())
    assert inventory(OLD) == preserved['old_archive_files']
    assert inventory(OLD_META) == preserved['old_metadata_files']
    report = {'state': 'SOURCE_RUNTIME_TOOLS_PREFLIGHT_PASS_RUNTIME_FALSE',
        'completed_at_utc': datetime.now(timezone.utc).isoformat(),
        'source_files_verified': len(source_results), 'source_variant': 'baseline',
        'source_byte_mode_report': source_results, 'runtime_files_verified': len(files),
        'runtime_links_verified': len(links), 'runtime_dependency_trees_verified': len(inherited['dependency_trees']),
        'private_runtime_not_copied_or_modified': True, 'runtime_lock_limitation_preserved': True,
        'environment_blocked_variable_names': blocked,
        'inherited_environment_values_not_recorded': True, 'effective_environment_overrides': environment,
        'toolchain_resolution_queries': [cargo_resolution, rustc_resolution],
        'version_queries': [cargo_version, rustc_version, node_version], 'manifest_sha256': hashes,
        'semantic_scope_files': binding['semantic_scope_files'],
        'metadata_path': str(META), 'archive_path': str(OUT), 'source_files_copied': 0,
        'runtime_authorized': False, 'compiler_build_or_test_executed': False,
        'fixture_executed': False, 'shared_target_read_or_written': False,
        'guard_ps_handles_or_signals_executed': False, 'new_K_S_compile_INVALID': 0,
        'source_only_seal_pending_normal_commit': True, 'old_archive_and_metadata_byte_identical': True}
    dump(OUT / 'preflight-report.json', report)
    print(json.dumps({key: report[key] for key in ['state', 'source_files_verified',
        'runtime_files_verified', 'runtime_links_verified', 'manifest_sha256', 'semantic_scope_files',
        'metadata_path', 'archive_path', 'runtime_authorized']}, indent=2))


if __name__ == '__main__':
    main()
