"""Static-only F1 binding. No compiler, fixture, application, or shared-target access."""

import ast
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile

from tree_sitter_language_pack import get_parser

ARCHIVE = Path(__file__).resolve().parent
TREE = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-f1-measurement/Durio-desktop')
INT = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
OLD = Path('/private/tmp/durio-p1-61-file-measurement-prep-m36-20261106/attempt-2/F1')
PIN = 'a8b290b397b18782eeb06a55cb54f95dcaab6395'
M36 = '9a7e15f98c96efae1587924073c0e9f8237fe60c'
WORKER = TREE / 'target/mutation-workers/61-f1-current'
# A path proposal only. This program never stats, reads, lists, or creates it.
TARGET = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target'
PYTHON = '/Users/nineofour/.local/share/uv/tools/mutator/bin/python'
FQN = 'run_manager::tests::files::an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict'
TARGET_FILE = 'apps/desktop/src-tauri/src/run_manager/files.rs'
HELPER = 'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_conflict.rs'
parser = get_parser('rust')


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(*args, root=TREE):
    return subprocess.check_output(['git', *args], cwd=root)


def write(path, data):
    assert path.is_relative_to(ARCHIVE) or path.is_relative_to(WORKER)
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as stream:
        stream.write(data.encode() if isinstance(data, str) else data)


def dump(path, value):
    write(path, json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def file_record(path):
    metadata = path.lstat()
    assert stat.S_ISREG(metadata.st_mode), path
    data = path.read_bytes()
    return {'sha256': sha(data), 'bytes': len(data), 'mode': stat.S_IMODE(metadata.st_mode)}


def package_manifest():
    return {str(p.relative_to(OLD)): file_record(p) for p in sorted(OLD.rglob('*')) if p.is_file()}


def tree_entries(revision):
    entries = {}
    for item in git('ls-tree', '-rz', revision).split(b'\0'):
        if item:
            meta, name = item.split(b'\t', 1)
            mode, kind, oid = meta.decode().split()
            entries[name.decode()] = {'git_mode': mode, 'git_object': oid, 'kind': kind}
    return entries


def functions(data):
    found = {}
    def visit(node):
        if node.type == 'function_item':
            name = node.child_by_field_name('name').text.decode()
            found.setdefault(name, []).append((node.start_byte, node.end_byte))
        for child in node.children:
            visit(child)
    visit(parser.parse(data).root_node)
    return found


def full_function_lines(data, start, end):
    first = data[:start].count(b'\n') + 1
    last = data[:end].count(b'\n') + 1
    return b''.join(data.splitlines(keepends=True)[first - 1:last])


def apply_check(cwd, patch, label, reverse=False):
    argv = ['git', 'apply', '--check', '--unsafe-paths']
    if reverse:
        argv.append('--reverse')
    result = subprocess.run([*argv, str(patch)], cwd=cwd, capture_output=True,
        env={**os.environ, 'GIT_CEILING_DIRECTORIES': str(cwd.parent)})
    write(ARCHIVE / f'static/{label}.stdout.txt', result.stdout)
    write(ARCHIVE / f'static/{label}.stderr.txt', result.stderr)
    assert result.returncode == 0, (label, result.stderr)


assert ARCHIVE.is_relative_to(TREE / '.scratch/')
assert git('rev-parse', 'HEAD').decode().strip() == PIN
observed_int_head = git('rev-parse', 'HEAD', root=INT).decode().strip()
assert git('diff', '--name-only', PIN, observed_int_head, '--', '.', ':!.scratch', root=INT) == b''
assert git('status', '--porcelain=v1', root=INT) == b''
assert not WORKER.exists(), 'never overwrite a worker or an old measurement'
protected = package_manifest()
dump(ARCHIVE / 'old-package.before.json', {'path': str(OLD), 'files': protected})
write(ARCHIVE / 'historical/handoff.m36.json', (OLD.parent / 'handoff.json').read_bytes())
for name in ['source-map.m36.json', 'source-manifest.m36.json']:
    write(ARCHIVE / f'historical/{name}', (OLD / name).read_bytes())
for path in sorted((OLD / 'static').glob('*diff')):
    write(ARCHIVE / 'historical/static' / path.name, path.read_bytes())

entries = tree_entries(PIN)
index = {}
for item in git('ls-files', '--stage', '-z').split(b'\0'):
    if item:
        meta, name = item.split(b'\t', 1)
        mode, oid, stage = meta.decode().split()
        assert stage == '0'
        index[name.decode()] = (mode, oid)
assert index == {name: (item['git_mode'], item['git_object']) for name, item in entries.items()}
dump(ARCHIVE / 'sparse-index.before.json', {
    'head': PIN, 'head_tree': git('rev-parse', f'{PIN}^{{tree}}').decode().strip(),
    'tree_entries': len(entries), 'index_entries': len(index),
    'all_index_entries_match_head': True,
    'sparse_patterns': git('sparse-checkout', 'list').decode().splitlines(),
})
delta = git('diff', '--name-status', M36, PIN, '--', '.', ':!.scratch')
write(ARCHIVE / 'static/product-m36-to-current.diff', git('diff', M36, PIN, '--', '.', ':!.scratch'))
expected_owner = {
    'apps/desktop/src-tauri/src/buffers/frontend-owner.fixture.ts',
    'apps/desktop/src-tauri/src/buffers/tests.rs', 'apps/desktop/src/bufferView.test.ts',
    'apps/desktop/src/editorView.test.ts', 'apps/desktop/src/editorView.ts',
    'apps/desktop/src/turnContextView.test.ts',
}
assert {line.split('\t')[1] for line in delta.decode().splitlines()} == expected_owner

WORKER.mkdir(parents=True)
before = {}
for name, item in entries.items():
    if name.startswith('.scratch/'):
        continue
    assert item['kind'] == 'blob' and item['git_mode'] in ('100644', '100755'), name
    source = TREE / name
    data = source.read_bytes()
    assert hashlib.sha1(b'blob ' + str(len(data)).encode() + b'\0' + data).hexdigest() == item['git_object']
    dest = WORKER / name
    write(dest, data)
    dest.chmod(int(item['git_mode'][-3:], 8))
    before[name] = {**item, **file_record(dest)}
assert git('rev-parse', '--show-toplevel', root=WORKER).decode().strip() == str(TREE)
assert not (WORKER / '.git').exists()
assert (WORKER / 'apps/desktop/src-tauri/src/buffers/frontend-owner.fixture.ts').is_file()
old_manifest = json.loads((OLD / 'source-manifest.m36.json').read_text())
for item in old_manifest['before'] + old_manifest['reference_sources']:
    name = item['path']
    assert before[name]['sha256'] == item['sha256'], name
    section = 'before' if item in old_manifest['before'] else 'reference'
    write(ARCHIVE / f'sources/{section}' / name, (WORKER / name).read_bytes())
    assert git('show', f'{PIN}:{name}') == (WORKER / name).read_bytes()

fixture = OLD / 'fixture.diff'
assert sha(fixture.read_bytes()) == 'b0f1992e212efb71175c4ca8695bfc42e8fec791e30b315ee223bec7bdebcbb6'
write(ARCHIVE / 'fixture.diff', fixture.read_bytes())
apply_check(WORKER, fixture, 'fixture-forward')
result = subprocess.run(['git', 'apply', '--unsafe-paths', str(fixture)], cwd=WORKER, capture_output=True,
    env={**os.environ, 'GIT_CEILING_DIRECTORIES': str(WORKER.parent)})
assert result.returncode == 0, result.stderr
apply_check(WORKER, fixture, 'fixture-reverse', reverse=True)
for item in old_manifest['after']:
    name = item['path']
    assert file_record(WORKER / name)['sha256'] == item['sha256'], name
    assert not parser.parse((WORKER / name).read_bytes()).root_node.has_error, name
    write(ARCHIVE / 'sources/after' / name, (WORKER / name).read_bytes())
for name in ['measurement_file_conflict.rs', 'original-conflict-test.rs', 'conflict_test.rs']:
    write(ARCHIVE / name, (OLD / name).read_bytes())
assert (WORKER / HELPER).read_bytes() == (OLD / 'measurement_file_conflict.rs').read_bytes()

six = {}
for qualified, previous in old_manifest['six_target_functions_unchanged'].items():
    name, function = qualified.split('::', 1)
    data = (WORKER / name).read_bytes()
    [(start, end)] = functions(data)[function]
    assert sha(full_function_lines(data, start, end)) == previous['m36_sha256'], qualified
    six[qualified] = {'sha256': sha(full_function_lines(data, start, end)),
        'sha256_scheme': 'complete source lines including indentation and trailing newline',
        'ast_node_sha256': sha(data[start:end]), 'byte_range': [start, end],
        'lines': [data[:start].count(b'\n') + 1, data[:end].count(b'\n') + 1],
        'same_as_m36': True, 'file_sha256': sha(data)}
original_tests = (ARCHIVE / 'sources/before/apps/desktop/src-tauri/src/run_manager/tests/files.rs').read_bytes()
modified_tests = (WORKER / 'apps/desktop/src-tauri/src/run_manager/tests/files.rs').read_bytes()
for item in old_manifest['all_other_files_rs_functions_preserved']:
    [(start, end)] = functions(modified_tests)[item['name']]
    assert sha(modified_tests[start:end]) == item['sha256'], item['name']

target_bytes = (WORKER / TARGET_FILE).read_bytes()
variants = {'baseline': sha(target_bytes)}
rows = []
for previous in json.loads((OLD / 'source-map.m36.json').read_text())['rows']:
    point = previous['ledger_id']
    lo, hi = previous['current_byte_range']
    original = previous['original_token'].encode()
    replacement = previous['replacement_token'].encode()
    assert target_bytes[lo:hi] == original
    mutant = target_bytes[:lo] + replacement + target_bytes[hi:]
    assert not parser.parse(mutant).root_node.has_error, point
    patch = OLD / f'mutants/{point}.diff'
    generated = ''.join(difflib.unified_diff(target_bytes.decode().splitlines(keepends=True),
        mutant.decode().splitlines(keepends=True), fromfile='a/' + TARGET_FILE, tofile='b/' + TARGET_FILE)).encode()
    assert generated == patch.read_bytes(), point
    write(ARCHIVE / f'mutants/{point}.diff', generated)
    apply_check(WORKER, patch, point + '-forward')
    # A separate source-only snapshot tests reverse applicability; the worker stays baseline.
    snapshot = ARCHIVE / f'static/patch-snapshots/{point}'
    write(snapshot / TARGET_FILE, mutant)
    apply_check(snapshot, patch, point + '-reverse', reverse=True)
    variants[point] = sha(mutant)
    [(start, end)] = functions(mutant)[previous['form']]
    rows.append({'ledger_id': point, 'source_pin': PIN, 'file': TARGET_FILE,
        'function': previous['form'], 'line': previous['current_line'], 'byte_range': [lo, hi],
        'original_token': previous['original_token'], 'replacement_token': previous['replacement_token'],
        'original_file_sha256': sha(target_bytes), 'mutant_file_sha256': sha(mutant),
        'original_function_sha256': previous['current_function_sha256'],
        'mutant_function_sha256': sha(full_function_lines(mutant, start, end)), 'diff_sha256': sha(generated),
        'exact_fqn': FQN, 'baseline': 'NOT_RUN', 'mutant': 'NOT_RUN'})

after = {name: file_record(WORKER / name) for name in before}
after[HELPER] = file_record(WORKER / HELPER)
source = {'source_pin': PIN, 'source_tree': git('rev-parse', f'{PIN}^{{tree}}').decode().strip(),
    'observed_integration_head': observed_int_head, 'integration_non_scratch_product_matches_pin': True,
    'worker_path': str(WORKER), 'receipt_git_owner': str(TREE),
    'receipt_git_head': 'MUST_SEAL_AFTER_PREPARATION_COMMIT',
    'all_non_scratch_product_configuration_source_copied': True,
    'before': before, 'after': after, 'six_target_functions': six,
    'fixture_sha256': sha(fixture.read_bytes()), 'target_file': TARGET_FILE, 'variants': variants}
dump(ARCHIVE / 'source-manifest.json', source)
dump(ARCHIVE / 'source-map.json', {'source_pin': PIN, 'rows': rows, 'runtime_authorized': False})

# Link existing fixed installation read-only. Do not install or invoke Pi/providers.
links = []
for link, target in [
    (TREE / 'node_modules/prettier', INT / 'node_modules/prettier'),
    (TREE / 'apps/desktop/sidecars/node', INT / 'apps/desktop/sidecars/node'),
    (WORKER / 'node_modules', INT / 'node_modules'),
    (WORKER / 'apps/desktop/sidecars', INT / 'apps/desktop/sidecars'),
    (WORKER / 'packages/gateway/node_modules/@types', INT / 'packages/gateway/node_modules/@types'),
    (WORKER / 'packages/gateway/node_modules/.bin', INT / 'packages/gateway/node_modules/.bin'),
    (WORKER / 'packages/gateway/node_modules/@earendil-works', INT / 'packages/gateway/node_modules/@earendil-works'),
    (WORKER / 'packages/gateway/node_modules/@durio/protocol', WORKER / 'packages/protocol'),
]:
    assert target.is_dir() and not link.exists() and not link.is_symlink()
    link.parent.mkdir(parents=True, exist_ok=True)
    link.symlink_to(target, target_is_directory=True)
    links.append({'link': str(link), 'target': str(target), 'realpath': str(link.resolve(strict=True))})
runtime_files = {}
runtime_versions = {}
dependency_trees = {}
for package in ['pi-coding-agent', 'pi-ai']:
    package_path = INT / 'packages/gateway/node_modules/@earendil-works' / package
    real = package_path.resolve(strict=True)
    info = json.loads((package_path / 'package.json').read_text())
    assert info['version'] == '1.4.0'
    runtime_versions[package] = info['version']
    records = {}
    for path in sorted(real.rglob('*')):
        if path.is_file() and not path.is_symlink():
            record = file_record(path)
            records[str(path.relative_to(real))] = record
            runtime_files[str(path)] = record['sha256']
    dependency_trees[package] = {'path': str(package_path), 'realpath': str(real),
        'link': os.readlink(package_path), 'files': records,
        'manifest_sha256': sha(json.dumps(records, sort_keys=True).encode())}
node = INT / 'apps/desktop/sidecars/node/bin/node'
for path in [node, Path(PYTHON).resolve(strict=True), INT / 'pnpm-lock.yaml',
             INT / 'node_modules/.modules.yaml', INT / 'node_modules/.pnpm/lock.yaml']:
    runtime_files[str(path)] = file_record(path)['sha256']
runtime_versions['node'] = subprocess.check_output([str(node), '--version'], text=True).strip()
runtime_versions['python'] = sys.version
runtime = {'state': 'ACTUAL_STATIC_RUNTIME_BOUND_NOT_AUTHORIZED', 'source_pin': PIN,
    'files': runtime_files, 'links': links, 'versions': runtime_versions,
    'dependency_trees': dependency_trees, 'target_accessed': False,
    'compiler_identity': 'NOT_RUN: obtain cargo/rustc verbose versions only in root window',
    'runtime_authorized': False}
dump(ARCHIVE / 'runtime-manifest.json', runtime)

short = Path(tempfile.mkdtemp(prefix='d61f1-', dir='/private/tmp'))
short.chmod(0o700)
metadata = short.lstat()
assert short.resolve(strict=True) == short and not short.is_symlink()
assert stat.S_IMODE(metadata.st_mode) == 0o700 and metadata.st_uid == os.getuid()
sockets = {name: str(short / '.tmpXXXXXX/run' / name) for name in ['gateway.sock', 'supervisor.sock']}
identity = {'actual_path': str(short), 'owner_uid': metadata.st_uid, 'owner_gid': metadata.st_gid,
    'device': metadata.st_dev, 'inode': metadata.st_ino, 'mode': stat.S_IMODE(metadata.st_mode),
    'created': True, 'alias_used': False, 'reserved_for': '/root/prepare61_f1_runtime',
    'socket_path_template_utf8_lengths': {name: len(path.encode()) for name, path in sockets.items()},
    'socket_path_templates': sockets, 'macos_sun_path_limit_bytes': 104,
    'note': 'Template uses tempfile default 6-character name. Actual runtime paths must also be checked.'}
assert max(identity['socket_path_template_utf8_lengths'].values()) < 104
dump(ARCHIVE / 'short-tmp-identity.json', identity)
environment = json.loads((OLD / 'environment.proposed.json').read_text())
environment['TMPDIR'] = str(short) + '/'
dump(ARCHIVE / 'environment.json', environment)
binding = {'runtime_authorized': False, 'rebind_required': False, 'static_source_pin': PIN,
    'observed_integration_head_at_preparation': observed_int_head,
    'post72_integrated_head': PIN, 'measurement_baseline': 'F1-current-a8b290b3',
    'worker_path': str(WORKER), 'worker_head': None, 'worker_created': True,
    'receipt_git_owner': str(TREE), 'receipt_git_branch': 'codex/p1-61-f1-measurement',
    'head_binding_policy': 'Seal actual ignored worker binding after final preparation archive commit; source pin is not receipt HEAD.',
    'target_dir': TARGET, 'target_accessed': False, 'short_tmp': str(short), 'short_tmp_created': True,
    'fixture_sha256': sha(fixture.read_bytes()), 'source_manifest_sha256': sha((ARCHIVE / 'source-manifest.json').read_bytes()),
    'exact_fqn_allowlist': [FQN], 'root_authorization_path': str(WORKER / '.measurement-f1/root-authorization.json'),
    'synthetic_test_tls': {'existing_frozen_fixture_generates_in_memory_rcgen_ca_and_server_cert': True,
        'system_keychain_or_signing': False, 'scope_resolution_required_before_runtime': False,
        'authorization': 'User explicitly allowed this round of synthetic HTTPS tests, relayed by root on 2026-11-07; prospective only, not retroactive.',
        'allowed_scope': 'Ephemeral in-memory CA/localhost certificate, test-client trust and child environment only; no system trust/Keychain/app signing/real provider.'},
    'remaining': ['root review', 'root exclusive Rust/target window',
        'actual compiler/artifact identity', 'fresh exact baseline PASS and full resource proof'],
    'note': 'Static preparation is not baseline or mutant authorization. Archive binding has null HEAD deliberately; final local binding is in ignored worker metadata.'}
dump(ARCHIVE / 'binding.pre-commit.json', binding)

wrapper = (OLD / 'command.py').read_text()
wrapper = wrapper.replace('F1 M36 real edit conflict', 'F1 current real edit conflict')
wrapper = wrapper.replace("STATIC_PIN = '" + M36 + "'", "STATIC_PIN = '" + PIN + "'")
wrapper = wrapper.replace('assert len(args) == 13 and args[:6]', 'assert len(args) == 14 and args[:6]')
wrapper = wrapper.replace('assert args[6] in TESTS and args[7:] ==',
    'assert args[6] == "--message-format=json" and args[7] in TESTS and args[8:] ==')
wrapper = wrapper.replace('M36 source remapped; runtime binding and root execution window still required',
    'actual static binding is not runtime authorization; root review and exclusive execution window required')
wrapper = wrapper.replace('M36 source identity differs', 'current source identity differs')
wrapper = wrapper.replace('    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))', '''    variant = source_variant()
    authorization_path = Path(BINDING["root_authorization_path"])
    authorization = json.loads(authorization_path.read_text())
    if (variant is None or authorization.get("worker_head") != BINDING["worker_head"]
            or authorization.get("exclusive_target_window") is not True
            or authorization.get("synthetic_tls_scope_resolved") is not True
            or variant not in authorization.get("authorized_variants", [])):
        emit("binding_invalid", reason="source variant or separate root stage/window authorization differs")
        return 125
    emit("source_bound", variant=variant, source_pin=STATIC_PIN, worker_head=BINDING["worker_head"],
         authorization_sha256=hashlib.sha256(authorization_path.read_bytes()).hexdigest())
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))''')
wrapper = wrapper.replace('    emit("command_complete", exit_code=', '''    if source_variant() != variant:
        emit("binding_invalid", reason="worker source changed during command")
        return 125
    emit("command_complete", source_variant=variant, exit_code=''')
wrapper = wrapper.replace('    return True\n\n\ndef main():', '''    for item in manifest["links"]:
        link = Path(item["link"])
        if (not link.is_symlink() or os.readlink(link) != item["target"]
                or str(link.resolve(strict=True)) != item["realpath"]):
            emit("runtime_dependency_invalid", path=str(link), reason="link identity changed")
            return False
    for item in manifest["dependency_trees"].values():
        path = Path(item["path"])
        if os.readlink(path) != item["link"] or str(path.resolve(strict=True)) != item["realpath"]:
            emit("runtime_dependency_invalid", path=str(path), reason="package resolution changed")
            return False
    return True


def source_variant():
    path = ROOT / ".measurement-f1/source-manifest.json"
    if hashlib.sha256(path.read_bytes()).hexdigest() != BINDING["source_manifest_sha256"]:
        emit("binding_invalid", reason="source manifest identity differs")
        return None
    manifest = json.loads(path.read_text())
    target = manifest["target_file"]
    for name, item in manifest["after"].items():
        source = ROOT / name
        mode = stat.S_IMODE(source.lstat().st_mode)
        actual = hashlib.sha256(source.read_bytes()).hexdigest()
        if source.is_symlink() or mode != item["mode"] or (name != target and actual != item["sha256"]):
            emit("binding_invalid", path=name, reason="source or mode differs")
            return None
    target_hash = hashlib.sha256((ROOT / target).read_bytes()).hexdigest()
    variants = [name for name, expected in manifest["variants"].items() if target_hash == expected]
    return variants[0] if len(variants) == 1 else None


def main():''')
ast.parse(wrapper)
write(ARCHIVE / 'command.py', wrapper)
write(ARCHIVE / 'static/m36-to-current-wrapper.diff', ''.join(difflib.unified_diff(
    (OLD / 'command.py').read_text().splitlines(keepends=True), wrapper.splitlines(keepends=True),
    fromfile='a/command.py', tofile='b/command.py')))
for name in ['source-manifest.json', 'runtime-manifest.json', 'short-tmp-identity.json', 'environment.json', 'command.py']:
    write(WORKER / '.measurement-f1' / name, (ARCHIVE / name).read_bytes())
dump(WORKER / '.measurement-f1/binding.json', binding)
dump(WORKER / '.measurement-f1/root-authorization.json', {'worker_head': None,
    'exclusive_target_window': False, 'synthetic_tls_scope_resolved': True,
    'authorized_variants': [], 'state': 'NOT_AUTHORIZED'})

plan = json.loads((OLD / 'baseline.m36.proposed.plan.json').read_text())
plan['argv'][1] = str(WORKER / '.measurement-f1/command.py')
plan['argv'].insert(8, '--message-format=json')
assert plan['argv'][8] == '--message-format=json' and plan['argv'][9] == FQN
plan['inputs'].extend(['apps/desktop/src', 'packages/gateway/tsconfig.json',
    'package.json', 'pnpm-workspace.yaml', 'tsconfig.base.json', '.measurement-f1/source-manifest.json',
    '.measurement-f1/environment.json'])
plan['environment'] = (
    f'macOS arm64；F1 current source {PIN}; actual worker {WORKER}; separate receipt HEAD sealed after archive commit; '
    f'Node {runtime_versions["node"]}/Pi1.4.0 fixed read-only installation; exact real Pi edit-conflict; '
    'same argv/inputs/environment across baseline/single mutant/restored; cargo JSON compiler-artifact must identify this worker manifest/src; '
    'synthetic data/cache/account-home/Keychains only; frozen finite fake HTTP400 or true conflict; no FIFO/held response/user gate/Terminal/project script/model; '
    'existing second authorization seam writes USER_LINE; production OwnedChild policy preserved, extra Fx raw PID/group/DB cleanup omitted; '
    'each dispatched command requires original Finished Code/positive leader+start/Collected(forced=false); normal shutdown then terminal Run/non-InFlight Attempt/no Terminal; '
    'only registered owned Supervisor/Gateway/Fake and leaders observed not-live; active exec/unsettled empty before Drop, exec tmp empty; '
    'default capture/show-output; proposed exclusive shared target jobs2/incremental0/threads1/LC_ALL=C/TZ=UTC/RUST_BACKTRACE=0; wrapper900s; '
    'TERM only captured positive descendants with same start/cwd; any timeout/signal/intervention/drift/missing proof INVALID; '
    'runtime authorization is separate root stage/window state, initially false; prospective user authorization covers this round of ephemeral in-memory synthetic HTTPS only.'
)
dump(ARCHIVE / 'baseline.plan.json', plan)
dump(ARCHIVE / 'restored.plan.json', plan)
for row in rows:
    point = row['ledger_id']
    dump(ARCHIVE / f'mutants/{point}.plan.json', {**plan, 'phase': 'mutant'})
    dump(ARCHIVE / f'mutants/{point}.comparison.json', {
        'baseline': str(ARCHIVE / 'runs/baseline-1/receipt.json'),
        'mutant': str(ARCHIVE / f'runs/{point}-1/receipt.json'),
        'changedInputs': [TARGET_FILE],
        'failureContains': ['61 F1 real edit keeps the read identity and reports the actual changed file']})
policy = json.loads((OLD / 'comparison-policy.json').read_text())
policy.update(source_pin=PIN, measurement_baseline='F1-current-a8b290b3', runtime_authorized=False)
policy['must_before_any_mutant'] = [
    'root review actual static fixture/binding/runtime/resource plan', 'post-commit actual receipt Git HEAD seal',
    'root confirms synthetic TLS scope and exclusive Rust/shared target window',
    'fresh baseline PASS exactly one target with complete normal resource proof and command_complete',
    'root separately authorizes the requested single point; no auto queue']
policy['compiler_identity'] = 'Require compiler-artifact profile test=true, executable and exact current worker manifest_path/src_path; record fresh and actual artifact SHA with before/after file identity; resource proof must come from selected binary. Obtain actual cargo/rustc verbose versions in root window; manifest paths alone or mtime do not prove cache bytes.'
dump(ARCHIVE / 'comparison-policy.json', policy)
dump(ARCHIVE / 'rust-window-preflight.proposed.json', {
    'state': 'NOT_EXECUTED', 'cwd': str(WORKER), 'environment': environment,
    'argv': [['cargo', '--version', '--verbose'], ['rustc', '--version', '--verbose']],
    'target': TARGET, 'target_accessed': False,
    'requirement': 'root exclusive window first; record actual compiler identity and artifact provenance, never infer cache correctness from mtime.'})
assert package_manifest() == protected
dump(ARCHIVE / 'old-package.after.json', {'path': str(OLD), 'files': protected, 'all_bytes_and_modes_preserved': True})
dump(ARCHIVE / 'static-checks.json', {
    'source_pin': PIN, 'state': 'ACTUAL_STATIC_BOUND_NOT_RUNTIME_AUTHORIZED',
    'all_non_scratch_files_copied': len(before), 'head_index_entries_preserved': len(index),
    'only_six_owner_product_files_differ_since_m36': True,
    'five_existing_fixture_sources_and_nine_references_match_m36': True,
    'six_target_function_bytes_match_m36': True, 'other_file_test_functions_preserved': 19,
    'frozen_fixture_and_helper_byte_identical': True, 'fixture_sha256': sha(fixture.read_bytes()),
    'rust_tree_sitter_syntax': 'PASS: six fixture texts plus four single point texts',
    'fixture_and_all_single_points_forward_reverse_apply_check': 'PASS',
    'wrapper_python_ast': 'PASS', 'new_private_0700_short_root': str(short),
    'actual_node_version': runtime_versions['node'], 'actual_pi_versions': '1.4.0 / 1.4.0',
    'runtime_hashed_files': len(runtime_files), 'old_package_protected_files': len(protected),
    'old_package_unchanged': True, 'shared_target_read_write': False,
    'rust_cargo_rustc_rustfmt_native_or_fixture_started': False,
    'baseline': 'NOT_RUN', 'mutants': 0, 'runtime_authorized': False,
    'synthetic_tls_scope': 'User prospectively allowed this round of ephemeral in-memory test CA/localhost HTTPS, as relayed by root; no system trust/Keychain/app signing.'})
print(json.dumps({'worker': str(WORKER), 'archive': str(ARCHIVE), 'short_tmp': str(short),
    'non_scratch_product_files': len(before), 'runtime_hashed_files': len(runtime_files),
    'runtime_authorized': False}, ensure_ascii=False))
