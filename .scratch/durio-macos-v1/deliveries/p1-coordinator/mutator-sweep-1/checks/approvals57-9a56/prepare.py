"""Read fixed72 source and prepare57 only; no Rust/test/native execution or sweep FF."""
import ast
from collections import Counter
import datetime
import difflib
import hashlib
import io
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

from mutator.crapper_link import ensure_crapper
from mutator.functions import project_functions, sites_in_file

W = Path.cwd()
A = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
O = A / 'checks/approvals57-9a56'
OLD = A / 'checks/approvals57-a4e'
PIN = '9a569dbeca10dec31ea7865307722a48147fd8fc'
PRODUCT = '93e596a949f8928774d907c101f8b15f53918a01'
OLD_PIN = 'a4e346d4a4062e3635d6c511b0fdb0d4bd70158e'
HEAD = '6fd9ed2717933db4450c969ea0a87d6402fca6b2'
WORKER = W / 'target/mutation-workers/approvals57-9a56'
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
TESTS = 'apps/desktop/src-tauri/src/run_manager/tests.rs'
SUPERVISOR = 'apps/desktop/src-tauri/src/supervisor.rs'
APPROVALS = 'apps/desktop/src-tauri/src/run_manager/tests/approvals.rs'
HELPER = 'apps/desktop/src-tauri/src/run_manager/tests/measurement_approvals.rs'


def git(*args):
    return subprocess.check_output(['git', *args], cwd=W)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')


def unified(file, before, after):
    return ''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True), fromfile='a/' + file if before else '/dev/null', tofile='b/' + file))


def body(text, fn):
    return ''.join(text.splitlines(True)[fn.start_line - 1:fn.end_line])


def owner(text, file, name, namespace):
    found = [f for f in project_functions(text, W / file, W) if f.name == name and f.namespace == namespace]
    assert len(found) == 1, (file, name, namespace)
    return found[0]


def committed_files(pin):
    entries = []
    for item in git('ls-tree', '-r', '-z', pin).split(b'\0'):
        if not item:
            continue
        meta, raw = item.split(b'\t', 1)
        path = raw.decode()
        if path.startswith('.scratch/'):
            continue
        mode, kind, oid = meta.decode().split()
        assert kind == 'blob' and mode in {'100644', '100755'}, (path, mode, kind)
        assert not Path(path).is_absolute() and '..' not in Path(path).parts
        entries.append((path, mode, oid))
    response = subprocess.run(['git', 'cat-file', '--batch'], cwd=W, input=''.join(oid + '\n' for _, _, oid in entries).encode(), capture_output=True, check=True)
    stream = io.BytesIO(response.stdout)
    content = {}
    for path, mode, oid in entries:
        actual, kind, size = stream.readline().decode().strip().split()
        assert actual == oid and kind == 'blob'
        data = stream.read(int(size))
        assert len(data) == int(size) and stream.read(1) == b'\n'
        content[path] = data
    assert not stream.read()
    return content, {path: mode for path, mode, _ in entries}


assert git('rev-parse', 'HEAD').decode().strip() == HEAD
assert not git('status', '--porcelain', '--untracked-files=no')
assert not WORKER.exists() and not (O / 'ready.json').exists(), 'preserve existing preparation attempt'
assert not git('diff', PIN, PRODUCT, '--', '.', ':!.scratch'), 'fixed source must be archive-only on product93'
assert not git('diff', OLD_PIN, PIN, '--', 'AGENTS.md', 'docs/agents', 'GLOSSARY.md', 'docs/adr')
protected = {str(p.relative_to(A)): sha(p.read_bytes()) for p in A.rglob('*') if p.is_file() and O not in p.parents}
dump(O / 'preserved-archive-before.json', protected)
root_tracked = [p.decode() for p in git('ls-files', '-z').split(b'\0') if p and not p.startswith(b'.scratch/')]
root_bytes = {p: (W / p).read_bytes() for p in root_tracked}
originals, modes = committed_files(PIN)
drift_names = git('diff', '--name-status', OLD_PIN, PIN, '--', '.', ':!.scratch').decode()
(O / 'source-drift.names.txt').write_text(drift_names)
(O / 'source-drift.diff').write_bytes(git('diff', OLD_PIN, PIN, '--', '.', ':!.scratch'))
dump(O / 'source-drift.json', {'previous_pin': OLD_PIN, 'new_pin': PIN, 'product_pin': PRODUCT, 'source_vs_product_nonarchive_diff': False, 'changed_nonarchive_paths': drift_names.splitlines(), 'all_nonscratch_product_files_loaded_from_fixed_commit': len(originals), 'owning_worktree_not_ffed': True, 'applicable_instructions_unchanged': True})
WORKER.mkdir(parents=True)
for file, data in originals.items():
    path = WORKER / file
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    path.chmod(0o755 if modes[file] == '100755' else 0o644)

changes = {}
for file in [TESTS, SUPERVISOR, APPROVALS]:
    assert originals[file] == (OLD / 'sources/before' / file).read_bytes(), ('fixture-base-drift', file)
    changes[file] = (originals[file], (OLD / 'sources/after' / file).read_bytes())
changes[HELPER] = (b'', (O / 'measurement_approvals.rs').read_bytes())
fixture = ''
for file, (before, after) in changes.items():
    path = WORKER / file
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(after)
    for label, content in [('before', before), ('after', after)]:
        path = O / 'sources' / label / file
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)
    fixture += unified(file, before, after)
(O / 'fixture.diff').write_text(fixture)
(O / 'resource-proof.delta.diff').write_text(unified(HELPER, (OLD / 'measurement_approvals.rs').read_bytes(), changes[HELPER][1]))

old_text = git('show', OLD_PIN + ':' + RM).decode()
new_text = originals[RM].decode()
old_sites = sites_in_file(old_text, W / RM, W, RM)
new_sites = sites_in_file(new_text, W / RM, W, RM)
mapped = []
for row in json.loads((OLD / 'source-map.json').read_text())['rows']:
    a = owner(old_text, RM, row['form'], row['namespace'])
    b = owner(new_text, RM, row['form'], row['namespace'])
    previous = [s for s in old_sites if a.start_line <= s.line <= a.end_line]
    current = [s for s in new_sites if b.start_line <= s.line <= b.end_line]
    assert [(s.description, s.original, s.mutant) for s in previous] == [(s.description, s.original, s.mutant) for s in current]
    old = [s for s in previous if [s.start, s.end] == row['current_byte_range'] and s.original == row['original_token'] and s.mutant == row['replacement_token']]
    assert len(old) == 1
    site = current[previous.index(old[0])]
    assert originals[RM][site.start:site.end].decode() == row['original_token']
    assert body(old_text, a) == body(new_text, b), ('target-function-drift', row['id'])
    name = row['id'].rsplit('-', 1)[0] + '-' + str(site.line)
    data = originals[RM]
    changed = data[:site.start] + site.mutant.encode() + data[site.end:]
    path = O / 'mutants' / (name + '.diff')
    path.parent.mkdir(exist_ok=True)
    path.write_text(unified(RM, data, changed))
    mapped.append({**row, 'id': name, 'source_pin': PIN, 'previous_id': row['id'], 'previous_line_a4e': row['current_line'], 'previous_byte_range_a4e': row['current_byte_range'], 'current_line': site.line, 'current_byte_range': [site.start, site.end], 'current_function_lines': [b.start_line, b.end_line], 'current_function_sha256': sha(body(new_text, b).encode()), 'previous_function_sha256_a4e': sha(body(old_text, a).encode()), 'target_function_bytes_unchanged_since_a4e': True, 'current_file_sha256': sha(data), 'mutant_diff_sha256': sha(path.read_bytes()), 'runtime_authorized': False})
assert len(mapped) == 11
dump(O / 'source-map.json', {'source_pin': PIN, 'previous_pin': OLD_PIN, 'product_pin': PRODUCT, 'native_old_and_new_site_mapping': True, 'rows': mapped})
preserved = []
for file in [RM, SUPERVISOR, 'apps/desktop/src-tauri/src/gateway.rs', 'apps/desktop/src-tauri/src/test_support.rs']:
    before, after = originals[file].decode(), (WORKER / file).read_text()
    for function in project_functions(before, W / file, W):
        candidates = [f for f in project_functions(after, W / file, W) if f.name == function.name and f.namespace == function.namespace and f.start_line == function.start_line and f.end_line == function.end_line]
        assert len(candidates) == 1 and body(before, function) == body(after, candidates[0])
    preserved.append({'file': file, 'all_existing_functions_identical_to_new_pin': True, 'entire_file_identical': before == after, 'before_sha256': sha(before.encode()), 'after_sha256': sha(after.encode())})

links = []
for rel, target in [('node_modules', W / 'node_modules'), ('apps/desktop/sidecars', W / 'apps/desktop/sidecars')]:
    (WORKER / rel).symlink_to(target, target_is_directory=True)
    links.append({'link': str(WORKER / rel), 'target': str(target)})
modules = WORKER / 'packages/gateway/node_modules'
modules.mkdir()
for entry in (W / 'packages/gateway/node_modules').iterdir():
    link = modules / entry.name
    if entry.name == '@durio':
        link.mkdir()
        for dependency in entry.iterdir():
            target = WORKER / 'packages/protocol' if dependency.name == 'protocol' else dependency.resolve()
            (link / dependency.name).symlink_to(target, target_is_directory=True)
            links.append({'link': str(link / dependency.name), 'target': str(target)})
    else:
        target = entry.resolve()
        link.symlink_to(target, target_is_directory=entry.is_dir())
        links.append({'link': str(link), 'target': str(target)})
local = WORKER / '.measurement-ordinary'
local.mkdir()
runtime = json.loads((OLD / 'runtime-manifest.json').read_text())
for path, expected in runtime['files'].items():
    assert sha(Path(path).read_bytes()) == expected
assert sha(originals['pnpm-lock.yaml']) == runtime['files'][str(W / 'pnpm-lock.yaml')]
runtime['links'] = links
for path in [O / 'runtime-manifest.json', local / 'runtime-manifest.json']:
    dump(path, runtime)
identity = json.loads((OLD / 'short-tmp-identity.json').read_text())
short = Path(identity['actual_path'])
st = short.lstat()
assert not stat.S_ISLNK(st.st_mode) and stat.S_ISDIR(st.st_mode) and str(short.resolve(strict=True)) == str(short)
assert (st.st_uid, st.st_gid, st.st_dev, st.st_ino, stat.S_IMODE(st.st_mode)) == (identity['owner_uid'], identity['owner_gid'], identity['device'], identity['inode'], 0o700)
assert st.st_uid == os.getuid()
for path in [O / 'short-tmp-identity.json', local / 'short-tmp-identity.json']:
    path.write_bytes((OLD / 'short-tmp-identity.json').read_bytes())
command = (OLD / 'command.py').read_bytes()
marker = b'    assert os.environ.get("TMPDIR") == str(SHORT_TMP) + "/"\n'
assert command.count(marker) == 1
command = command.replace(marker, marker + b'    assert "DURIO_TEST_SUPERVISOR" not in os.environ, "current worker supervisor build required; inherited binary override is forbidden"\n')
for path in [O / 'command.py', local / 'command.py']:
    path.write_bytes(command)
ast.parse(command)
ast.parse((O / 'prepare.py').read_text())
assert command.count(b'os.kill(') == 1 and b'signal.SIGTERM' in command and b'killpg' not in command and b'SIGKILL' not in command
dump(O / 'environment.json', json.loads((OLD / 'environment.json').read_text()))
(O / 'runs').mkdir()
scope_plan = json.loads((OLD / 'scope-plan.json').read_text())
scope_plan.update(source_pin=PIN, product_pin=PRODUCT, source_tree='entire fixed9a56 nonarchive tree; not old a4e inputs', final_int_pin=None)
scope_plan['nominal_budget'] = {'first_scope': 'new product/worker baseline roughly1–4min; six singles plus restore roughly4–10min; about5–14min warm target; actual lease still required', 'all11_conditional': '6 baselines+11 mutants+6 restored=23 exact tests only if all later authorized and baselines valid; two record-error diagnostics may stop on candidate baseline RED'}
dump(O / 'scope-plan.json', scope_plan)
for scope in scope_plan['scopes']:
    label = scope['scope']
    test = scope['test']
    assert len([f for f in project_functions((WORKER / APPROVALS).read_text(), W / APPROVALS, W) if f.name == test.rsplit('::', 1)[-1]]) == 1
    base = json.loads((OLD / 'plans' / (label + '.baseline.json')).read_text())
    base['argv'][1] = str(local / 'command.py')
    base['environment'] = f'fixed product source {PIN} (product {PRODUCT}); final integration/execution HEAD awaits root pin/lease; same new9a56 fixture/runtime/env per scope={label}; real Manager→Gateway/Pi1.4.0→finite localhost fake; current M36/protocol/store/recovery dependencies; fresh synthetic data/no actual recovery/user release; dispatched Tool requires Collected forced=false and registered fixture-owned supervisor PID read-only5s not-live proof; undisp pid/grantNone Running saved as business fact; normal owned Child/startup selfcheck unchanged; no new wait signals/global enumeration; capture/raw/cleanup invalid limits preserved'
    dump(O / 'plans' / (label + '.baseline.json'), base)
    dump(O / 'plans' / (label + '.mutant.json'), {**base, 'phase': 'mutant'})
    (O / 'runs' / label).mkdir()
    driver = json.loads((OLD / 'commands' / (label + '.baseline.json')).read_text())
    driver.update(argv=[str(W / 'apps/desktop/sidecars/node/bin/node'), str(WORKER / 'scripts/agent-checks/evidence.mjs'), 'run', str(O / 'plans' / (label + '.baseline.json')), str(O / 'runs' / label / 'baseline')], cwd=str(WORKER), environment_file=str(O / 'environment.json'), required_run_parent=str(O / 'runs' / label), private_tmp_identity_file=str(O / 'short-tmp-identity.json'))
    dump(O / 'commands' / (label + '.baseline.json'), driver)
for row in mapped:
    dump(O / 'comparisons' / (row['id'] + '.json'), {'baseline': str(O / 'runs' / row['scope'] / 'baseline/receipt.json'), 'mutant': str(O / 'runs' / row['scope'] / row['id'] / 'receipt.json'), 'changedInputs': [RM], 'failureContains': row['failureContains']})

syntax = []
c = ensure_crapper()
for file, (_, data) in changes.items():
    _, tree = c.languages.treesitter.parse(data.decode(), 'rust')
    assert not tree.root_node.has_error, file
    syntax.append(file)
for row in mapped:
    data = originals[RM]
    a, b = row['current_byte_range']
    _, tree = c.languages.treesitter.parse((data[:a] + row['replacement_token'].encode() + data[b:]).decode(), 'rust')
    assert not tree.root_node.has_error, row['id']
# Source-only check outside any Git worktree, under the already verified exact private root.
# Avoid a nested-cwd apply silently skipping paths and avoid checking old working-tree dependencies.
check_root = Path(tempfile.mkdtemp(prefix='static-57-', dir=short))
for file, (before, _) in changes.items():
    path = check_root / file
    if before:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(before)
check_env = os.environ.copy()
for name in ['GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE', 'GIT_COMMON_DIR', 'GIT_PREFIX', 'GIT_OBJECT_DIRECTORY', 'GIT_ALTERNATE_OBJECT_DIRECTORIES']:
    check_env.pop(name, None)
check = subprocess.run(['git', 'apply', '--check', '--no-index', '--verbose', str(O / 'fixture.diff')], cwd=check_root, env=check_env, capture_output=True, text=True)
(O / 'fixture.apply-check.stdout.txt').write_text(check.stdout)
(O / 'fixture.apply-check.stderr.txt').write_text(check.stderr)
assert check.returncode == 0
assert 'Skipped patch' not in check.stdout + check.stderr
assert all(file in check.stdout + check.stderr for file in changes)
dump(O / 'fixture.apply-check.json', {'argv': ['git', 'apply', '--check', '--no-index', '--verbose', str(O / 'fixture.diff')], 'cwd': str(check_root), 'exit_code': check.returncode, 'checked_all_four_paths': True, 'source_only': True, 'runtime_tests': 0, 'root_identity': {'owner_uid': check_root.stat().st_uid, 'inode': check_root.stat().st_ino, 'mode': stat.S_IMODE(check_root.stat().st_mode)}, 'before_source_sha256': {p: sha(b) for p, (b, _) in changes.items()}})
assert all((W / p).read_bytes() == content for p, content in root_bytes.items())
assert all((WORKER / p).read_bytes() == content for p, content in originals.items() if p not in changes)
assert all(sha((A / p).read_bytes()) == expected for p, expected in protected.items())
dump(O / 'source-manifest.json', {'source_pin': PIN, 'product_pin': PRODUCT, 'preparation_sweep_head': HEAD, 'worker': str(WORKER), 'owning_worktree_files_at_preparation_only': {p: sha(b) for p, b in root_bytes.items()}, 'source_pin_files': {p: sha(b) for p, b in originals.items()}, 'source_pin_modes': modes, 'worker_files': {p: sha((WORKER / p).read_bytes()) for p in originals}, 'added_helper': {HELPER: sha((WORKER / HELPER).read_bytes())}, 'fixture_files': [{'file': p, 'before_sha256': sha(b), 'after_sha256': sha(a)} for p, (b, a) in changes.items()]})
dump(O / 'static-checks.json', {'current_pin_product_dependencies_copied': True, 'all11_target_function_bodies_unchanged_since_a4e': True, 'native_old_new_mapping': 11, 'python_AST': 'PASS', 'rust_tree_sitter_fixture_files': syntax, 'mutant_text_syntax_count': 11, 'fixture_apply_check_exit': check.returncode, 'production_function_audit': preserved, 'old_archive_files_preserved': len(protected), 'sweep_not_ffed_or_product_modified': True, 'private_root_identity_valid': True, 'runtime_manifest_files_stable': True, 'new_supervisor_wait': 'registered fixture-owned positive PIDs only; shared5s deadline; running_process read-only; no group/session/global enumeration or signal', 'rust_compiles': 0, 'typecheck': 'NOT_RUN', 'tests': 'NOT_RUN', 'native': 'NOT_RUN'})
dump(O / 'ready.json', {'prepared_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'source_pin': PIN, 'product_pin': PRODUCT, 'preparation_sweep_head': HEAD, 'final_int_pin': None, 'execution_head': None, 'worker': str(WORKER), 'fixture_sha256': sha(fixture.encode()), 'resource_delta_sha256': sha((O / 'resource-proof.delta.diff').read_bytes()), 'command_sha256': sha(command), 'points': 11, 'first_proposed_scope': 'approved6 only', 'ordinary_points': 9, 'record_failure_diagnostic_points': 2, 'old_archive_files_preserved': len(protected), 'runtime_authorized': False, 'rust_compiles': 0, 'tests_started': 0, 'requires_final_int_pin_and_explicit_window': True})
print(json.dumps({'prepared': True, 'source_pin': PIN, 'product_pin': PRODUCT, 'current_product_files': len(originals), 'all11_remapped': True, 'fixture_sha256': sha(fixture.encode()), 'resource_delta_sha256': sha((O / 'resource-proof.delta.diff').read_bytes()), 'older_archive_files_preserved': len(protected), 'sweep_ff': False, 'rust_test_native_runs': 0}, ensure_ascii=False))
