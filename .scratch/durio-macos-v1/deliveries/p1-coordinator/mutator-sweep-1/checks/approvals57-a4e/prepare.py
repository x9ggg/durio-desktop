"""Prepare-only57: eleven sites, four finite scopes and two independent baseline diagnostics."""
import ast
from collections import Counter
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

from mutator.crapper_link import ensure_crapper
from mutator.functions import project_functions, sites_in_file

W = Path.cwd()
A = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
O = A / 'checks/approvals57-a4e'
CONTEXT = A / 'checks/context-turn3-a4e'
ORDINARY = A / 'checks/ordinary-turn-pilot-65935'
PIN = 'a4e346d4a4062e3635d6c511b0fdb0d4bd70158e'
HEAD = '062ea4c00eab7b55fedb7de1b7aa0282866a8a88'
WORKER = W / 'target/mutation-workers/approvals57-a4e'
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
TESTS = 'apps/desktop/src-tauri/src/run_manager/tests.rs'
SUPERVISOR = 'apps/desktop/src-tauri/src/supervisor.rs'
APPROVALS = 'apps/desktop/src-tauri/src/run_manager/tests/approvals.rs'
HELPER = 'apps/desktop/src-tauri/src/run_manager/tests/measurement_approvals.rs'
PREFIX = 'run_manager::tests::approvals::'
SCOPES = {
    'approved': 'an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved',
    'replaced-rule': 'a_resource_replaced_while_the_approval_waits_is_not_handed_over_even_once_approved',
    'expired': 'an_approval_not_answered_in_time_expires_and_its_command_never_runs',
    'provider-stopped': 'when_the_provider_stops_waiting_the_approval_goes_stale_and_a_late_approval_runs_nothing',
    'expiry-record-failure': 'measurement_an_approval_expiry_record_failure_stops_its_own_run_without_dispatch',
    'stale-record-failure': 'measurement_a_stale_approval_record_failure_stops_its_own_run_without_dispatch',
}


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


def fn(text, path, name, namespace=None):
    found = [f for f in project_functions(text, W / path, W) if f.name == name and (namespace is None or f.namespace == namespace)]
    assert len(found) == 1, (path, name)
    return found[0]


def attribute_start(lines, function):
    start = function.start_line - 1
    while start > 0 and lines[start - 1].strip().startswith('#['):
        start -= 1
    return start


assert git('rev-parse', 'HEAD').decode().strip() == HEAD
assert not git('status', '--porcelain', '--untracked-files=no')
assert not WORKER.exists() and not (O / 'ready.json').exists(), 'preserve any previous attempt'
protected = {str(p.relative_to(A)): sha(p.read_bytes()) for p in A.rglob('*') if p.is_file() and O not in p.parents}
dump(O / 'preserved-archive-before.json', protected)
outside = git('diff', '--name-only', HEAD, PIN, '--', '.', ':!.scratch').decode().splitlines()
assert outside == ['apps/desktop/src/verificationView.test.ts', 'apps/desktop/src/verificationView.ts'], outside
tracked = [p.decode() for p in git('ls-files', '-z').split(b'\0') if p and not p.startswith(b'.scratch/')]
root = {p: (W / p).read_bytes() for p in tracked}
originals = dict(root)
for file in outside:
    originals[file] = git('show', PIN + ':' + file)
prior = json.loads((CONTEXT / 'remaining43-ledger.json').read_text())
selected = [r for r in prior['rows'] if r['ticket'] == '57']
assert len(selected) == 11
native_sites = sites_in_file(originals[RM].decode(), W / RM, W, RM)
for row in selected:
    owner = fn(originals[RM].decode(), RM, row['form'], row['namespace'])
    assert sha(body(originals[RM].decode(), owner).encode()) == row['current_function_sha256']
    a, b = row['current_byte_range']
    match = [s for s in native_sites if (s.start, s.end, s.original, s.mutant) == (a, b, row['original_token'], row['replacement_token'])]
    assert len(match) == 1 and match[0].line == row['current_line']

WORKER.mkdir(parents=True)
for file, content in originals.items():
    assert not (W / file).is_symlink()
    p = WORKER / file
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(content)
changes = {}
for file in [TESTS, SUPERVISOR]:
    assert originals[file] == (ORDINARY / 'sources/before' / file).read_bytes()
    after = (ORDINARY / 'sources/after' / file).read_bytes()
    if file == TESTS:
        after = after.replace(b'ordinary Turn pilot', b'reviewed finite approvals57 scopes').replace(b'mod measurement_no_tools;', b'mod measurement_approvals;')
    changes[file] = (originals[file], after)
test_source = (O / 'approval_tests.rs').read_text()
current = originals[APPROVALS].decode()
lines = current.splitlines(True)
replacement_functions = project_functions(test_source, W / APPROVALS, W)
replacements = []
for scope, name in SCOPES.items():
    function = fn(test_source, APPROVALS, name)
    new_lines = test_source.splitlines(True)
    replacement = ''.join(new_lines[attribute_start(new_lines, function):function.end_line])
    if 'record-failure' in scope:
        continue
    old = fn(current, APPROVALS, name)
    replacements.append((attribute_start(lines, old), old.end_line, replacement))
for start, end, replacement in sorted(replacements, reverse=True):
    lines[start:end] = [replacement + '\n']
after = ''.join(lines)
for scope, name in SCOPES.items():
    if 'record-failure' in scope:
        function = fn(test_source, APPROVALS, name)
        new_lines = test_source.splitlines(True)
        after += '\n' + ''.join(new_lines[attribute_start(new_lines, function):function.end_line])
changes[APPROVALS] = (originals[APPROVALS], after.encode())
changes[HELPER] = (b'', (O / 'measurement_approvals.rs').read_bytes())
fixture = ''
for file, (before, after) in changes.items():
    target = WORKER / file
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(after)
    for label, content in [('before', before), ('after', after)]:
        p = O / 'sources' / label / file
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content)
    fixture += unified(file, before, after)
(O / 'fixture.diff').write_text(fixture)
production = []
for file in [RM, SUPERVISOR, 'apps/desktop/src-tauri/src/gateway.rs', 'apps/desktop/src-tauri/src/test_support.rs']:
    before, after = originals[file].decode(), (WORKER / file).read_text()
    for function in project_functions(before, W / file, W):
        same = [f for f in project_functions(after, W / file, W) if f.name == function.name and f.namespace == function.namespace and f.start_line == function.start_line and f.end_line == function.end_line]
        assert len(same) == 1 and body(before, function) == body(after, same[0])
    production.append({'file': file, 'all_existing_function_bodies_identical': True, 'entire_file_identical': before == after})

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
        for dep in entry.iterdir():
            target = WORKER / 'packages/protocol' if dep.name == 'protocol' else dep.resolve()
            (link / dep.name).symlink_to(target, target_is_directory=True)
            links.append({'link': str(link / dep.name), 'target': str(target)})
    else:
        target = entry.resolve()
        link.symlink_to(target, target_is_directory=entry.is_dir())
        links.append({'link': str(link), 'target': str(target)})
local = WORKER / '.measurement-ordinary'
local.mkdir()
runtime = json.loads((CONTEXT / 'runtime-manifest.json').read_text())
for path, expected in runtime['files'].items():
    assert sha(Path(path).read_bytes()) == expected
runtime['links'] = links
dump(O / 'runtime-manifest.json', runtime)
dump(local / 'runtime-manifest.json', runtime)
identity = json.loads((CONTEXT / 'short-tmp-identity.json').read_text())
short = Path(identity['actual_path'])
s = short.lstat()
assert str(short.resolve(strict=True)) == str(short) and stat.S_ISDIR(s.st_mode) and not stat.S_ISLNK(s.st_mode)
assert (s.st_uid, s.st_gid, s.st_dev, s.st_ino, stat.S_IMODE(s.st_mode)) == (identity['owner_uid'], identity['owner_gid'], identity['device'], identity['inode'], 0o700)
assert s.st_uid == os.getuid()
for p in [O / 'short-tmp-identity.json', local / 'short-tmp-identity.json']:
    p.write_bytes((CONTEXT / 'short-tmp-identity.json').read_bytes())
command = (CONTEXT / 'command.py').read_text()
tree = ast.parse(command)
assignment = next(n for n in tree.body if isinstance(n, ast.Assign) and any(isinstance(t, ast.Name) and t.id == 'TESTS' for t in n.targets))
clines = command.splitlines(True)
clines[assignment.lineno - 1:assignment.end_lineno] = ['TESTS = ' + repr({PREFIX + n for n in SCOPES.values()}) + '\n']
command = ''.join(clines).replace('仅用于本次 context Turn 三点准备', '仅用于本次 finite approvals57 六个精确scope准备')
(O / 'command.py').write_text(command)
(local / 'command.py').write_text(command)
ast.parse(command)
ast.parse((O / 'prepare.py').read_text())
assert command.count('os.kill(') == 1 and 'signal.SIGTERM' in command and 'killpg' not in command and 'SIGKILL' not in command
environment = json.loads((CONTEXT / 'environment.json').read_text())
dump(O / 'environment.json', environment)
base_plan = json.loads((CONTEXT / 'baseline.plan.json').read_text())
(O / 'runs').mkdir()
scope_records = []
for scope, name in SCOPES.items():
    test = PREFIX + name
    argv = [sys.executable, str(local / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', test, '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    description = f'source {PIN}; same approvals57 fixture/runtime/env; actual execution HEAD frozen only after review/archive and new lease; real Manager→Gateway/Pi1.4.0→local fake upstream, only finite outside-write cat/echo and optional SDK1s cancellation; synthetic home/exact0700 short TMPDIR; owned Child unchanged; ToolCall persistent states observed separately from resource proof; scope={scope}; ttl400ms expiry or3s otherwise; waits/timeouts/compile/zero hits/drift/missing resource proof INVALID; two record-failure baselines can be candidate contract RED, never mutant K; no blind rerun'
    plan = {**base_plan, 'argv': argv, 'expectedTests': [test], 'environment': description}
    dump(O / 'plans' / (scope + '.baseline.json'), plan)
    dump(O / 'plans' / (scope + '.mutant.json'), {**plan, 'phase': 'mutant'})
    (O / 'runs' / scope).mkdir()
    driver = json.loads((CONTEXT / 'baseline-command.json').read_text())
    driver.update(argv=[str(W / 'apps/desktop/sidecars/node/bin/node'), str(WORKER / 'scripts/agent-checks/evidence.mjs'), 'run', str(O / 'plans' / (scope + '.baseline.json')), str(O / 'runs' / scope / 'baseline')], cwd=str(WORKER), environment_file=str(O / 'environment.json'), required_run_parent=str(O / 'runs' / scope), private_tmp_identity_file=str(O / 'short-tmp-identity.json'))
    driver['baseline_diagnostic_first'] = 'record-failure' in scope
    driver['no_mutant_before_valid_baseline_pass'] = True
    dump(O / 'commands' / (scope + '.baseline.json'), driver)
    scope_records.append({'scope': scope, 'test': test, 'baseline_diagnostic_first': 'record-failure' in scope, 'state': 'BASELINE_DIAGNOSTIC_REQUIRED' if 'record-failure' in scope else 'STATIC_PREPARED', 'runtime_authorized': False})

mapping = {
    1080: ('approved', 'answering an approval notifies its owning Run'),
    2103: ('approved', 'an approved unchanged resource executes its finite command once'),
    2192: ('approved', 'outside resource requests an approval'),
    2211: ('approved', 'approval deadline follows its request'),
    2238: ('approved', 'approval stays pending before its configured deadline'),
    2244: ('stale-record-failure', 'stale approval recording failure belongs to its actual Run'),
    2259: ('expiry-record-failure', 'approval expiry recording failure belongs to its actual Run'),
    2260: ('expired', 'expiring an approval notifies only its owning Run'),
    2273: ('provider-stopped', 'stale approval notifications name the owning Run'),
}
mapped = []
for index, row in enumerate(selected, 1):
    scope, diagnostic = mapping[row['current_line']] if row['current_line'] != 2104 else (('replaced-rule', 'a changed resource is refused even when a saved rule covers its path') if row['original_token'] == '||' else ('approved', 'an approved unchanged resource executes its finite command once'))
    name = f'a{index:02d}-{row["form"]}-{row["current_line"]}'
    data = originals[RM]
    a, b = row['current_byte_range']
    mutant = data[:a] + row['replacement_token'].encode() + data[b:]
    path = O / 'mutants' / (name + '.diff')
    path.parent.mkdir(exist_ok=True)
    path.write_text(unified(RM, data, mutant))
    mapped.append({**row, 'id': name, 'scope': scope, 'test': PREFIX + SCOPES[scope], 'failureContains': [diagnostic], 'mutant_diff_sha256': sha(path.read_bytes()), 'baseline_diagnostic_first': 'record-failure' in scope, 'runtime_authorized': False})
    dump(O / 'comparisons' / (name + '.json'), {'baseline': str(O / 'runs' / scope / 'baseline/receipt.json'), 'mutant': str(O / 'runs' / scope / name / 'receipt.json'), 'changedInputs': [RM], 'failureContains': [diagnostic]})
dump(O / 'source-map.json', {'source_pin': PIN, 'mapping_source': str((CONTEXT / 'remaining43-ledger.json').relative_to(W)), 'native_current_sites_reconfirmed': True, 'rows': mapped})
dump(O / 'scope-plan.json', {'source_pin': PIN, 'scopes': scope_records, 'scope_point_counts': dict(Counter(r['scope'] for r in mapped)), 'first_proposed_batch': {'scope': 'approved', 'points': 6, 'new_baseline_required': True}, 'nominal_budget': {'first_scope': 'baseline1–3min; six singles+restore roughly4–8min; total5–11min warm target', 'all11_conditional': 'six baselines+11 mutants+six restored=23 exact cargo tests; roughly12–25min warm target, two diagnostic baselines may stop with candidate RED'}, 'current_runtime_authorized': False, 'per_command_ceiling_seconds': 900})
dump(O / '55-deferred.json', {'runtime_authorized': False, 'rows': [r for r in prior['rows'] if r['ticket'] == '55' and r['safety_bucket'] != 'SUPERVISOR_PROBE_BLOCKED'], 'reason': 'Current selected queue is57 only. authorize_tool2072 may share the happy input but remains55 attribution; execution_basis2326 needs a separate failing/mixed-toolchain input. Do not add55 automatically or run original broad toolchain/native scopes.'})
syntax = []
c = ensure_crapper()
for file, (_, content) in changes.items():
    _, tree = c.languages.treesitter.parse(content.decode(), 'rust')
    assert not tree.root_node.has_error, file
    syntax.append(file)
for row in mapped:
    data = originals[RM]
    a, b = row['current_byte_range']
    _, tree = c.languages.treesitter.parse((data[:a] + row['replacement_token'].encode() + data[b:]).decode(), 'rust')
    assert not tree.root_node.has_error, row['id']
check = subprocess.run(['git', 'apply', '--check', str(O / 'fixture.diff')], cwd=W, capture_output=True, text=True)
(O / 'fixture.apply-check.stdout.txt').write_text(check.stdout)
(O / 'fixture.apply-check.stderr.txt').write_text(check.stderr)
assert check.returncode == 0
assert all((W / p).read_bytes() == data for p, data in root.items())
assert all((WORKER / p).read_bytes() == data for p, data in originals.items() if p not in changes)
assert all(sha((A / p).read_bytes()) == expected for p, expected in protected.items())
dump(O / 'source-manifest.json', {'source_pin': PIN, 'preparation_sweep_head': HEAD, 'worker': str(WORKER), 'root_files': {p: sha(b) for p, b in root.items()}, 'source_pin_files': {p: sha(b) for p, b in originals.items()}, 'worker_files': {p: sha((WORKER / p).read_bytes()) for p in tracked}, 'added_helper': {HELPER: sha((WORKER / HELPER).read_bytes())}, 'fixture_files': [{'file': p, 'before_sha256': sha(b), 'after_sha256': sha(a)} for p, (b, a) in changes.items()]})
dump(O / 'static-checks.json', {'python_AST': 'PASS', 'rust_tree_sitter_files': syntax, 'mutant_text_syntax_count': 11, 'native_current_sites_reconfirmed': 11, 'production_function_audit': production, 'fixture_apply_check': check.returncode, 'older_archive_files_preserved': len(protected), 'short_root_identity_valid': True, 'runtime_files_identical_to_context3': True, 'owning_product_unchanged': True, 'unbounded_gate_or_test_owned_child_policy_changes': False, 'rust_compiles': 0, 'typecheck': 'NOT_RUN', 'tests': 'NOT_RUN', 'native': 'NOT_RUN'})
dump(O / 'ready.json', {'prepared_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'source_pin': PIN, 'preparation_sweep_head': HEAD, 'execution_head': None, 'selected57': 11, 'ordinary_scopes': 4, 'ordinary_scope_points': 9, 'independent_record_failure_diagnostic_scopes': 2, 'fixture_sha256': sha(fixture.encode()), 'command_sha256': sha(command.encode()), 'worker': str(WORKER), 'all_previous_raw_source_binary_preserved': True, 'older_archive_count': len(protected), 'product_changed': False, 'runtime_authorized': False, 'rust_compiles': 0, 'tests_started': 0, 'requires_root_diff_and_command_review': True})
print(json.dumps({'prepared': True, 'selected57': len(mapped), 'scopes': len(SCOPES), 'first_scope_points': 6, 'ordinary_points': 9, 'baseline_diagnostic_points': 2, 'fixture_sha256': sha(fixture.encode()), 'preserved_archives': len(protected), 'rust_or_test_or_native_runs': 0}, ensure_ascii=False))
