"""Actual static binding only. No Cargo/rustc/fixture/shared-target command is run."""

import ast
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile
import tomllib

ARCHIVE = Path(__file__).resolve().parent
TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-56-event-measurement/Durio-desktop')
INT = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
OLD = Path('/private/tmp/durio-p1-56-event-measurement-prep-20261107')
PIN = '017b0a5b1eb6da79bf5c81d1f42c77198632d477'
WORKER = TREE / 'target/mutation-workers/56-event-current'
CONTROL = TREE / 'target/measurement56-control'
# A path string only. Root 73/57 own this target; do not stat/read/list it here.
TARGET = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target'
PYTHON = Path('/Users/nineofour/.local/share/uv/tools/mutator/bin/python').resolve(strict=True)
TOOLCHAIN = Path('/Users/nineofour/.rustup/toolchains/stable-aarch64-apple-darwin')
TARGET_FILE = 'apps/desktop/src-tauri/src/run_manager.rs'
FIXTURE_SHA = 'cde393ff889fe564689741d096858700643c7f184b2f0c8202406952ac7db970'


def sha(data):
    if isinstance(data, Path):
        data = data.read_bytes()
    return hashlib.sha256(data).hexdigest()


def file_record(path):
    before = path.stat()
    with path.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    after = path.stat()
    assert (before.st_dev, before.st_ino, before.st_size, before.st_mtime_ns) == (after.st_dev, after.st_ino, after.st_size, after.st_mtime_ns)
    return {'sha256': digest, 'bytes': before.st_size, 'mode': stat.S_IMODE(before.st_mode),
        'owner_uid': before.st_uid, 'device': before.st_dev, 'inode': before.st_ino}


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as stream:
        stream.write(data.encode() if isinstance(data, str) else data)


def dump(path, value):
    write(path, json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def git(*args):
    return subprocess.check_output(['git', *args], cwd=TREE)


assert git('rev-parse', 'HEAD').decode().strip() == PIN
status = git('status', '--porcelain=v1', '--untracked-files=all').decode().splitlines()
assert all(row.startswith('?? ' + str(ARCHIVE.relative_to(TREE)) + '/') for row in status), status
assert sha((OLD / 'fixture.diff').read_bytes()) == FIXTURE_SHA
old_manifest = json.loads((OLD / 'artifact-manifest.json').read_text())
for name, item in old_manifest['files'].items():
    assert sha((OLD / name).read_bytes()) == item['sha256'], name
dump(ARCHIVE / 'old-prep-preserved.before.json', {'path': str(OLD), 'artifact_manifest_sha256': sha((OLD / 'artifact-manifest.json').read_bytes()),
    'verified_files': len(old_manifest['files']), 'fixture_sha256': FIXTURE_SHA})

entries = []
for row in git('ls-tree', '-rz', PIN).split(b'\0'):
    if not row:
        continue
    meta, name = row.split(b'\t', 1)
    mode, kind, oid = meta.decode().split()
    name = name.decode()
    if name.startswith('.scratch/'):
        continue
    assert kind == 'blob' and mode in ['100644', '100755'], (name, mode, kind)
    entries.append((name, mode, oid))
objects = subprocess.check_output(['git', 'cat-file', '--batch'], input=('\n'.join(oid for _, _, oid in entries) + '\n').encode(), cwd=TREE)
before, offset = {}, 0
for name, mode, oid in entries:
    end = objects.index(b'\n', offset)
    actual_oid, kind, size = objects[offset:end].decode().split()
    offset = end + 1
    data = objects[offset:offset + int(size)]
    offset += int(size) + 1
    assert actual_oid == oid and kind == 'blob'
    before[name] = {'git_object': oid, 'git_mode': mode, 'sha256': sha(data), 'bytes': len(data), 'mode': int(mode, 8) & 0o777}
    for root in [ARCHIVE / 'sources/before', ARCHIVE / 'sources/after', WORKER]:
        write(root / name, data)
        (root / name).chmod(int(mode, 8) & 0o777)

old_source = json.loads((OLD / 'source-manifest.json').read_text())
for name in old_source['fixture_files']:
    original = ARCHIVE / 'sources/before' / name
    if name in old_source['before']:
        assert original.read_bytes() == (OLD / 'sources/before' / name).read_bytes(), name
    else:
        assert not original.exists(), name
    data = (OLD / 'sources/after' / name).read_bytes()
    for root in [ARCHIVE / 'sources/after', WORKER]:
        file = root / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(data)
        file.chmod(0o644)
write(ARCHIVE / 'fixture.diff', (OLD / 'fixture.diff').read_bytes())
assert (WORKER / TARGET_FILE).read_bytes() == (ARCHIVE / 'sources/before' / TARGET_FILE).read_bytes()

after = {}
for file in sorted((ARCHIVE / 'sources/after').rglob('*')):
    if file.is_file():
        item = file_record(file)
        after[str(file.relative_to(ARCHIVE / 'sources/after'))] = {k: item[k] for k in ['sha256', 'bytes', 'mode']}
source = {'schema_version': 1, 'source_pin': PIN, 'source_tree': str(INT), 'runtime_authorized': False,
    'before': before, 'after': after, 'before_file_count': len(before), 'after_file_count': len(after),
    'fixture_files': old_source['fixture_files'], 'fixture_diff_sha256': FIXTURE_SHA,
    'target_file': TARGET_FILE, 'variants': old_source['variants'],
    'note': 'Reconstructed current Git blobs; no old 329/330 source-count assumption. Fixture bytes unchanged.'}
dump(ARCHIVE / 'source-manifest.json', source)

drift = git('diff', '--name-only', old_source['source_pin'], PIN, '--', '.', ':(exclude).scratch').decode().splitlines()
assert all(name.endswith('.ts') for name in drift)
assert not any(name in source['fixture_files'] or name == TARGET_FILE for name in drift)
write(ARCHIVE / 'product-old-to-current.diff', git('diff', old_source['source_pin'], PIN, '--', '.', ':(exclude).scratch'))
dump(ARCHIVE / 'source-drift.json', {'from': old_source['source_pin'], 'to': PIN, 'files': drift,
    'rust_or_fixture_source_changed': False, 'research_or_abi_repeated': False})

mapping = json.loads((OLD / 'mutation-map.json').read_text())
mapping['source_pin'] = PIN
for point in mapping['points']:
    point['source_pin'] = PIN
    assert sha((WORKER / TARGET_FILE).read_bytes()) == point['source_sha256']
    write(ARCHIVE / 'mutants' / f'{point["point"]}.diff', (OLD / 'mutants' / f'{point["point"]}.diff').read_bytes())
    write(ARCHIVE / 'mutants' / point['point'] / TARGET_FILE, (OLD / 'mutants' / point['point'] / TARGET_FILE).read_bytes())
dump(ARCHIVE / 'mutation-map.json', mapping)

metadata = WORKER / '.measurement56'
metadata.mkdir(parents=True, exist_ok=False)
for source_name, name in [('command.draft.py', 'command.py'), ('audit.draft.py', 'audit.py')]:
    data = (OLD / source_name).read_bytes()
    ast.parse(data)
    write(ARCHIVE / name, data)
    write(metadata / name, data)
scope = json.loads((OLD / 'scope.json').read_text())
scope['source_pin'] = PIN
dump(ARCHIVE / 'scope.json', scope)
dump(metadata / 'scope.json', scope)
dump(metadata / 'source-manifest.json', source)

# Prove the actual selected Node graph before copying only the pinned executable.
serve = (WORKER / 'scripts/fake-upstream/serve.mjs').read_text()
fake = (WORKER / 'scripts/fake-upstream/fake-model.mjs').read_text()
assert "import { startFakeModel } from './fake-model.mjs';" in serve
import re
assert re.findall(r'^import .*? from [\'"]([^\'"]+)', fake, re.MULTILINE) == ['node:http', 'node:https']
assert not re.search(r'\b(?:import\s*\(|require\s*\(|eval\s*\(|new\s+Function\s*\()', fake + serve)
replay = (WORKER / 'apps/desktop/src-tauri/src/run_manager/tests/replay.rs').read_text()
fragment = replay[replay.index('fn measurement_gateway('):replay.index('#[tokio::test]', replay.index('fn measurement_gateway('))]
assert 'args: vec!["-e".into(), script.into()]' in fragment and 'restart: None' in fragment
assert sorted(set(re.findall(r"require\('([^']+)'\)", fragment))) == ['node:fs', 'node:net', 'node:readline']
guard_source = (WORKER / 'apps/desktop/src-tauri/src/test_support.rs').read_text()
guard = guard_source[guard_source.index('pub fn fake_guard_js('):guard_source.index('pub fn kill_fakes(')]
assert set(re.findall(r"require\('([^']+)'\)", guard)) == {'node:fs', 'node:path'}
node_source = INT / 'apps/desktop/sidecars/node/bin/node'
node = WORKER / 'apps/desktop/sidecars/node/bin/node'
node.parent.mkdir(parents=True, exist_ok=True)
node_before = file_record(node_source)
clone = subprocess.run(['/bin/cp', '-c', str(node_source), str(node)], capture_output=True)
assert clone.returncode == 0, clone.stderr.decode()
node_after = file_record(node_source)
assert node_before == node_after
assert file_record(node)['sha256'] == node_before['sha256']
node_version = subprocess.check_output([str(node), '--version'], text=True).strip()
python_version = subprocess.check_output([str(PYTHON), '--version'], text=True).strip()

short = Path(tempfile.mkdtemp(prefix='d56e-', dir='/private/tmp'))
short.chmod(0o700)
short_stat = short.stat()
short_identity = {'path': str(short), 'owner_uid': short_stat.st_uid, 'gid': short_stat.st_gid,
    'device': short_stat.st_dev, 'inode': short_stat.st_ino, 'mode': stat.S_IMODE(short_stat.st_mode)}
dump(ARCHIVE / 'short-tmp-identity.json', short_identity)
socket_paths = {name: str(short / '.tmpXXXXXX' / 'run' / name) for name in ['gateway.sock', 'supervisor.sock']}
assert max(len(value.encode()) for value in socket_paths.values()) < 104

channel = TOOLCHAIN / 'lib/rustlib/multirust-channel-manifest.toml'
channel_data = tomllib.loads(channel.read_text())
tool_files = {str(path.resolve()): file_record(path.resolve()) for path in [node, PYTHON, TOOLCHAIN / 'bin/cargo', TOOLCHAIN / 'bin/rustc', channel]}
compiler = {name: {'realpath': str((TOOLCHAIN / 'bin' / name).resolve()),
    **file_record((TOOLCHAIN / 'bin' / name).resolve()),
    'installed_channel_package_version': channel_data['pkg'][name]['version'],
    'version_verbose': 'NOT_EXECUTED: only installed manifest + actual executable identity read; no Rust command in preparation.'}
    for name in ['cargo', 'rustc']}
compiler['supervisor_entry'] = 'normal test_support::supervisor_program(); no override'
runtime = {'schema_version': 1, 'runtime_authorized': False, 'complete': True,
    'private_dependency_copy': True, 'dependency_scope': 'Builtin-only selected graph; private APFS-cloned Node, no Pi/npm runtime packages needed.',
    'files': tool_files, 'links': [], 'compiler_identity': compiler,
    'node_identity': {'executable': str(node), 'version': node_version, **file_record(node)},
    'python_identity': {'executable': str(PYTHON), 'version': python_version, **file_record(PYTHON)},
    'cache_policy': 'Normal Cargo/rustc/cache read-only reuse; no cache clone, install, override or Rust invocation.',
    'shared_target_path': TARGET, 'shared_target_accessed': False}
dump(ARCHIVE / 'runtime-manifest.json', runtime)
dump(metadata / 'runtime-manifest.json', runtime)
closure = {'state': 'STATIC_BUILTIN_CLOSURE_CONFIRMED', 'exact_fqns': {k: v['fqn'] for k, v in scope['scenarios'].items()},
    'gateway': {'entry': 'Node -e measurement_gateway inline script; GatewayLaunch::development args replaced, restart=None',
        'builtins': ['node:fs', 'node:net', 'node:readline', 'node:path'], 'source_sha256': source['after']['apps/desktop/src-tauri/src/run_manager/tests/replay.rs']['sha256']},
    'fake_upstream': {'entry': 'scripts/fake-upstream/serve.mjs -> ./fake-model.mjs', 'builtins': ['node:http', 'node:https'],
        'source_files': {name: source['after'][name]['sha256'] for name in ['scripts/fake-upstream/serve.mjs', 'scripts/fake-upstream/fake-model.mjs']}},
    'not_called': ['packages/gateway/src/main.ts', 'piRuns.ts', 'Pi SDK/npm imports', 'node_run_row', 'other test FQNs'],
    'copies': {'private_node': str(node), 'method': 'APFS cp -c', 'sha256': node_before['sha256'], 'pi_or_npm_package_files': 0},
    'limits': 'Selected test runtime graph only; separate commit hook uses read-only existing Prettier. No fixture executed.'}
dump(ARCHIVE / 'node-import-closure.json', closure)
dump(ARCHIVE / 'node-copy.json', {'source': str(node_source), 'destination': str(node), 'before': node_before,
    'source_after': node_after, 'copy': file_record(node), 'argv': ['/bin/cp', '-c', str(node_source), str(node)],
    'exit_code': clone.returncode, 'stdout_sha256': sha(clone.stdout), 'stderr_sha256': sha(clone.stderr)})

environment = {'PATH': os.pathsep.join([str(node.parent), str(TOOLCHAIN / 'bin'), '/opt/homebrew/bin', '/opt/homebrew/sbin', '/usr/bin', '/bin', '/usr/sbin', '/sbin']),
    'HOME': os.environ['HOME'], 'TMPDIR': str(short) + '/', 'CARGO_TARGET_DIR': TARGET,
    'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0', 'RUST_TEST_THREADS': '1',
    'CARGO_NET_OFFLINE': 'true', 'LC_ALL': 'C', 'TZ': 'UTC'}
CONTROL.mkdir(parents=True, exist_ok=False)
execution_root = ARCHIVE / 'execution-root-1'
execution_root.mkdir()
binding = json.loads((OLD / 'binding.template.json').read_text())
binding.update(state='ACTUAL_BOUND_NOT_RUNTIME_AUTHORIZED', runtime_authorized=False, source_pin=PIN,
    rebind_required=False, worker=str(WORKER), worker_head=None, target_dir=TARGET,
    source_manifest_sha256=sha((metadata / 'source-manifest.json').read_bytes()),
    runtime_manifest_sha256=sha((metadata / 'runtime-manifest.json').read_bytes()),
    short_tmp=str(short), short_tmp_identity=short_identity, environment=environment,
    normal_tool_environment={'HOME': os.environ['HOME']}, root_authorization_path=str(CONTROL / 'root-authorization.json'),
    authorization_archive_root=str(execution_root), synthetic_tls_scope_resolved=False,
    pending=['Normal preparation commit then ignored worker-head seal; no technical runtime dependency remains unbound.',
        'Root later activates stable runtime/synthetic-TLS flags before first baseline and grants one external stage window.'])
harness = {'schema_version': 1, 'files': {name: sha(metadata / name) for name in ['command.py', 'audit.py', 'scope.json', 'source-manifest.json', 'runtime-manifest.json']},
    'excluded_from_hash_list': ['harness-manifest.json', 'binding.json'],
    'note': 'Acyclic. Both excluded files are still stable evidence inputs; stage authorization is external.'}
dump(metadata / 'harness-manifest.json', harness)
dump(ARCHIVE / 'harness-manifest.json', harness)
binding['harness_manifest_sha256'] = sha((metadata / 'harness-manifest.json').read_bytes())
dump(metadata / 'binding.json', binding)
dump(ARCHIVE / 'binding.pre-commit.json', binding)
dump(ARCHIVE / 'environment.json', environment)

environment_note = f'macOS arm64; source {PIN}; builtin-only scripted protocol Gateway (not Pi SDK), private Node {node_version}; normal Cargo/rustc/cache; jobs2/incremental0/threads1/offline/locked; synthetic fixture home/TLS; runtime/stage authorization remain false until root grants a window.'
commands = {'runtime_authorized': False, 'cwd': str(WORKER), 'root_authorization': str(CONTROL / 'root-authorization.json'), 'scenarios': {}}
for scenario, item in scope['scenarios'].items():
    stages = []
    for stage in ['baseline', item['point'], 'restored']:
        plan = json.loads((OLD / 'plans' / f'{scenario}.{stage}.plan.json').read_text())
        plan['argv'][:2] = [str(PYTHON), str(metadata / 'command.py')]
        plan['inputs'] = list(after) + scope['stable_harness_inputs']
        plan['environment'] = environment_note
        plan_path = ARCHIVE / 'plans' / f'{scenario}.{stage}.plan.json'
        dump(plan_path, plan)
        output = execution_root / f'{scenario}.{stage}'
        request = {'state': 'PREPARED_NOT_GRANTED', 'runtime_authorized': False, 'exclusive_rust_window': False,
            'source_pin': PIN, 'worker_head': None, 'stable_binding_sha256': sha((metadata / 'binding.json').read_bytes()),
            'approval_id': None, 'scenario': scenario, 'stage': stage,
            'source_variant': stage if stage in ['m50', 'm51'] else 'baseline', 'authorized_stages': [],
            'baseline_receipt': str(execution_root / f'{scenario}.baseline/receipt.json'),
            'baseline_audit': str(execution_root / f'{scenario}.baseline.audit.json'), 'archive_directory': str(output)}
        dump(ARCHIVE / 'requests' / f'{scenario}.{stage}.json', request)
        stages.append({'stage': stage, 'source_variant': request['source_variant'], 'plan': str(plan_path),
            'request': str(ARCHIVE / 'requests' / f'{scenario}.{stage}.json'),
            'run_argv': [str(node), str(WORKER / 'scripts/agent-checks/evidence.mjs'), 'run', str(plan_path), str(output)],
            'audit_argv': [str(PYTHON), str(metadata / 'audit.py'), str(output / 'receipt.json'), str(metadata / 'binding.json'), scenario, stage, str(execution_root / f'{scenario}.{stage}.audit.json')]})
    comparison = {'baseline': str(execution_root / f'{scenario}.baseline/receipt.json'),
        'mutant': str(execution_root / f'{scenario}.{item["point"]}/receipt.json'),
        'changedInputs': [TARGET_FILE], 'failureContains': [item['first_business_diagnostic']]}
    comparison_path = ARCHIVE / 'plans' / f'{scenario}.comparison.json'
    dump(comparison_path, comparison)
    commands['scenarios'][scenario] = {'stages': stages, 'compare_argv': [str(node), str(WORKER / 'scripts/agent-checks/evidence.mjs'), 'compare', str(comparison_path), str(execution_root / f'{scenario}.compare.json')]}
dump(ARCHIVE / 'commands.json', commands)
first = json.loads((ARCHIVE / 'requests/live.baseline.json').read_text())
dump(CONTROL / 'root-authorization.json', first)

# Read-only hook dependency reuse is separate from the measurement runtime.
hook_node = TREE / 'apps/desktop/sidecars/node/bin/node'
hook_node.parent.mkdir(parents=True, exist_ok=True)
hook_node.symlink_to(node)
prettier = (INT / 'node_modules/prettier').resolve(strict=True)
(TREE / 'node_modules').mkdir(exist_ok=True)
(TREE / 'node_modules/prettier').symlink_to(prettier)
dump(ARCHIVE / 'commit-hook-dependency.json', {'scope': 'Read-only preparation-archive commit hook only, not measurement worker/runtime',
    'prettier': str(prettier), 'link': str(TREE / 'node_modules/prettier'), 'node_link': str(hook_node),
    'no_install_or_dependency_write': True, 'note': 'Only .scratch archive is staged; pre-commit must choose documents-only/SKIP and never pnpm check.'})

dump(ARCHIVE / 'cache-policy.json', {'shared_target': TARGET, 'shared_target_accessed': False, 'invalidations_executed': [],
    'minimum_free_bytes_before_each_build': 4 * 1024**3,
    'minimum_proposal': 'In the root-granted target window, invalidate only the selected current durio-desktop test-bin fingerprint markers if provenance requires a forced fixture rebuild. Preserve existing binary and dep-info; no Cargo clean or dependency/global fingerprint reset. Normal supervisor_program still builds/rechecks its own binary, never an override.',
    'rust_source_delta_from_old_pin': 'none; nine TS-only changes plus two added TS files already represented by current source manifest',
    'supervisor_binary_invalidation': 'Not requested by default: normal helper source is unchanged. Re-evaluate only on actual source/toolchain/provenance mismatch.'})
dump(ARCHIVE / 'socket-paths.json', {'short_tmp': str(short), 'default_tempfile_template': '.tmpXXXXXX',
    'estimated_paths': socket_paths, 'utf8_bytes': {name: len(value.encode()) for name, value in socket_paths.items()},
    'sun_path_limit': 104, 'actual_fixture_not_run': True})
dump(ARCHIVE / 'abi-inheritance.json', {'not_repeated': True, 'from': str(OLD / 'abi-self-check-1/receipt.json'),
    'receipt_sha256': sha((OLD / 'abi-self-check-1/receipt.json').read_bytes()),
    'command_bytes_identical': (OLD / 'command.draft.py').read_bytes() == (metadata / 'command.py').read_bytes(),
    'limit': 'Observer self ABI only; never watchdog lifecycle/timeout proof.'})
for name, item in old_manifest['files'].items():
    assert sha((OLD / name).read_bytes()) == item['sha256'], name
dump(ARCHIVE / 'old-prep-preserved.after.json', {'path': str(OLD), 'artifact_manifest_sha256': sha((OLD / 'artifact-manifest.json').read_bytes()),
    'verified_files': len(old_manifest['files']), 'fixture_sha256': FIXTURE_SHA})
print(json.dumps({'state': 'ACTUAL_STATIC_BOUND_NOT_RUNTIME_AUTHORIZED', 'tree': str(TREE), 'worker': str(WORKER),
    'archive': str(ARCHIVE), 'sources': {'before': len(before), 'after': len(after)}, 'plan_inputs': len(after) + len(scope['stable_harness_inputs']),
    'private_node': str(node), 'node_version': node_version, 'short_tmp': str(short), 'shared_target_accessed': False,
    'rust_or_fixture_run': False, 'runtime_authorized': False}, ensure_ascii=False))
