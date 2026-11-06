"""Prepare-only: remap remaining43; materialize context3 without executing Rust/tests/native."""
import ast
from collections import Counter, defaultdict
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
I = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
A = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
O = A / 'checks/context-turn3-a4e'
PREVIOUS = A / 'checks/ordinary-turn-pilot-65935'
PIN = 'a4e346d4a4062e3635d6c511b0fdb0d4bd70158e'
SWEEP = 'e54f8687213a86251f6c284d2cdbc76db94e722b'
FROM = '1122a57c2a84b2b304b2d9baa2090496240826bb'
WORKER = W / 'target/mutation-workers/context-turn-a4e'
TEST = 'run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments'
MANAGER = 'apps/desktop/src-tauri/src/run_manager.rs'
TESTS = 'apps/desktop/src-tauri/src/run_manager/tests.rs'
SUPERVISOR = 'apps/desktop/src-tauri/src/supervisor.rs'
TURNS = 'apps/desktop/src-tauri/src/run_manager/tests/turns.rs'
HELPER = 'apps/desktop/src-tauri/src/run_manager/tests/measurement_no_tools.rs'


def git(*args, cwd=W):
    return subprocess.check_output(['git', *args], cwd=cwd)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def unified(file, before, after):
    return ''.join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True), fromfile='a/' + file if before else '/dev/null', tofile='b/' + file))


def body(text, fn):
    return ''.join(text.splitlines(True)[fn.start_line - 1:fn.end_line])


def only_function(text, file, form, namespace=None):
    found = [f for f in project_functions(text, W / file, W) if f.name == form and (namespace is None or f.namespace == namespace)]
    assert len(found) == 1, (file, form, namespace, found)
    return found[0]


assert git('rev-parse', 'HEAD').decode().strip() == SWEEP
assert git('rev-parse', 'HEAD', cwd=I).decode().strip() == PIN
assert not git('status', '--porcelain', '--untracked-files=no')
assert not git('status', '--porcelain', cwd=I)
assert not WORKER.exists() and not (O / 'ready.json').exists(), 'retain any previous attempt'
protected = {str(p.relative_to(A)): sha(p.read_bytes()) for p in A.rglob('*') if p.is_file() and O not in p.parents}
dump(O / 'preserved-archive-before.json', protected)

# The two branches have archive divergence. No merge/FF/identity rewriting; read the fixed integration tree.
outside = git('diff', '--name-only', SWEEP, PIN, '--', '.', ':!.scratch').decode().splitlines()
assert outside == ['apps/desktop/src/verificationView.test.ts', 'apps/desktop/src/verificationView.ts'], outside
tracked = [p.decode() for p in git('ls-files', '-z').split(b'\0') if p and not p.startswith(b'.scratch/')]
root_bytes = {p: (W / p).read_bytes() for p in tracked}
originals = dict(root_bytes)
for file in outside:
    originals[file] = git('show', PIN + ':' + file)
assert set(tracked) == {p.decode() for p in git('ls-tree', '-r', '--name-only', '-z', PIN).split(b'\0') if p and not p.startswith(b'.scratch/')}

checkpoint = json.loads((A / 'summary/resume-13-prep/remaining62-static-map.json').read_text())
prior_rows = [r for r in checkpoint['rows'] if r['safety_bucket'] == 'SUPERVISOR_PROBE_BLOCKED' or (r['safety_bucket'] == 'RUNMANAGER_FX_TEARDOWN_GATE' and r['form'] not in {'start_run', 'receipted', 'accept_new'})]
assert len(prior_rows) == 43
mapped = []
cache = {}
for index, row in enumerate(prior_rows, 1):
    file = row['file']
    key = (file, row['namespace'], row['form'])
    if key not in cache:
        old = git('show', FROM + ':' + file).decode()
        new = originals[file].decode()
        a = only_function(old, file, row['form'], row['namespace'])
        b = only_function(new, file, row['form'], row['namespace'])
        old_sites = [s for s in sites_in_file(old, W / file, W, file) if a.start_line <= s.line <= a.end_line]
        new_sites = [s for s in sites_in_file(new, W / file, W, file) if b.start_line <= s.line <= b.end_line]
        assert [(s.description, s.original, s.mutant) for s in old_sites] == [(s.description, s.original, s.mutant) for s in new_sites], key
        cache[key] = (old, new, a, b, old_sites, new_sites)
    old, new, a, b, old_sites, new_sites = cache[key]
    candidates = [s for s in old_sites if s.line == row['line_1122'] and s.description == row['mutation']]
    original = candidates[row['same_description_occurrence'] - 1]
    site = new_sites[old_sites.index(original)]
    assert (site.original, site.mutant) == (row['original_token'], row['replacement_token'])
    assert originals[file][site.start:site.end].decode() == site.original
    mapped.append({
        **row, 'ledger_id': f'r{index:02d}', 'source_pin': PIN,
        'current_line': site.line, 'current_byte_range': [site.start, site.end],
        'current_function_lines': [b.start_line, b.end_line],
        'current_function_sha256': sha(body(new, b).encode()),
        'old_function_sha256': sha(body(old, a).encode()),
        'function_unchanged_since_1122': body(old, a) == body(new, b),
        'current_file_sha256': sha(originals[file]), 'source_site_sequence_unchanged': True,
        'sweep_function_identical_to_pin': body(root_bytes[file].decode(), only_function(root_bytes[file].decode(), file, row['form'], row['namespace'])) == body(new, b),
        'evidence_state': 'NOT_VALIDLY_MEASURED', 'runtime_authorized': False,
    })

groups = defaultdict(list)
for row in mapped:
    groups[(row['ticket'], row['file'], row['form'])].append(row)
dump(O / 'remaining43-ledger.json', {
    'source_pin': PIN, 'preparation_sweep_head': SWEEP, 'remaining_fx': 42, 'remaining_home': 1,
    'fx_ticket_counts': dict(Counter(r['ticket'] for r in mapped if r['safety_bucket'] != 'SUPERVISOR_PROBE_BLOCKED')),
    'rows': mapped, 'existing_attribution': str((A / 'summary/resume-12/remaining-site-checkpoint.json').relative_to(W)),
    'evidence_limit': 'Checkpoint status is preserved. Source tests and earlier product deliveries are available; none supplies a valid baseline or K/S for these43 under this new scope/environment. Ordinary4 and memory10 are completed evidence for their own frozen scopes only.',
    'runtime_authorized': False,
})

# Reuse the already audited home/Fx adaptation and no-tools helper byte-for-byte where applicable.
WORKER.mkdir(parents=True)
for file, content in originals.items():
    assert not (W / file).is_symlink(), file
    target = WORKER / file
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(content)
changes = {}
for file in (TESTS, SUPERVISOR):
    previous_before = (PREVIOUS / 'sources/before' / file).read_bytes()
    assert previous_before == originals[file], file
    previous_after = (PREVIOUS / 'sources/after' / file).read_bytes()
    if file == TESTS:
        previous_after = previous_after.replace(b'ordinary Turn pilot', b'context Turn three-point scope')
    changes[file] = (originals[file], previous_after)
helper = (PREVIOUS / 'measurement_no_tools.rs').read_bytes()
changes[HELPER] = (b'', helper)
before = originals[TURNS].decode()
fn = only_function(before, TURNS, TEST.rsplit('::', 1)[-1])
lines = before.splitlines(True)
start = fn.start_line - 1
while start > 0 and lines[start - 1].strip().startswith('#['):
    start -= 1
after = ''.join(lines[:start]) + (O / 'context_turn.rs').read_text() + '\n' + ''.join(lines[fn.end_line:])
changes[TURNS] = (originals[TURNS], after.encode())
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

# Existing production functions, Gateway and FakeUpstream/owned Child policies stay byte-identical.
preserved_functions = []
for file in [MANAGER, SUPERVISOR, 'apps/desktop/src-tauri/src/gateway.rs', 'apps/desktop/src-tauri/src/test_support.rs']:
    before, after = originals[file].decode(), (WORKER / file).read_text()
    for fn in project_functions(before, W / file, W):
        current = [f for f in project_functions(after, W / file, W) if f.name == fn.name and f.namespace == fn.namespace and f.start_line == fn.start_line and f.end_line == fn.end_line]
        assert len(current) == 1 and body(before, fn) == body(after, current[0]), (file, fn)
    preserved_functions.append({'file': file, 'existing_function_bodies_identical': True, 'entire_file_identical': before == after, 'before_sha256': sha(before.encode()), 'after_sha256': sha(after.encode())})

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
runtime = json.loads((PREVIOUS / 'runtime-manifest.json').read_text())
for path, expected in runtime['files'].items():
    assert sha(Path(path).read_bytes()) == expected, path
runtime['links'] = links
dump(O / 'runtime-manifest.json', runtime)
dump(local / 'runtime-manifest.json', runtime)
identity_bytes = (PREVIOUS / 'short-tmp-identity.json').read_bytes()
identity = json.loads(identity_bytes)
short = Path(identity['actual_path'])
current = short.lstat()
assert str(short.resolve(strict=True)) == str(short) and stat.S_ISDIR(current.st_mode) and not stat.S_ISLNK(current.st_mode)
assert (current.st_uid, current.st_gid, current.st_dev, current.st_ino, stat.S_IMODE(current.st_mode)) == (os.getuid(), identity['owner_gid'], identity['device'], identity['inode'], 0o700)
assert identity['owner_uid'] == os.getuid() and identity['mode'] == 0o700
(O / 'short-tmp-identity.json').write_bytes(identity_bytes)
(local / 'short-tmp-identity.json').write_bytes(identity_bytes)
dump(O / 'socket-lengths.json', json.loads((PREVIOUS / 'socket-length-shorttmp.json').read_text()))

command = (PREVIOUS / 'command-shorttmp.py').read_text()
old_test = 'run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments'
assert command.count(old_test) == 1
command = command.replace(old_test, TEST).replace('仅用于本次 ordinary Turn 四点 pilot', '仅用于本次 context Turn 三点准备')
(O / 'command.py').write_text(command)
(local / 'command.py').write_text(command)
ast.parse(command)
ast.parse((O / 'prepare.py').read_text())
calls = [n for n in ast.walk(ast.parse(command)) if isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute) and isinstance(n.func.value, ast.Name) and n.func.value.id == 'os' and n.func.attr.startswith('kill')]
assert len(calls) == 1 and calls[0].func.attr == 'kill'
assert ast.unparse(calls[0].args[1]) == 'signal.SIGTERM'
assert 'killpg' not in command and 'SIGKILL' not in command

baseline = json.loads((PREVIOUS / 'baseline-shorttmp.plan.json').read_text())
argv = [sys.executable, str(local / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', TEST, '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
baseline.update(argv=argv, expectedTests=[TEST])
baseline['inputs'] = [p.replace('.measurement-ordinary/command-shorttmp.py', '.measurement-ordinary/command.py') for p in baseline['inputs']]
baseline['environment'] = f'macOS arm64；source pin {PIN}；actual git identity to be frozen after preparation commit and separately authorized；same context3 fixture/scope/argv/inputs/env/runtime；real Manager→Gateway/Pi1.4.0→finite local fake upstream, two ordinary synthetic inputs with temporary AGENTS/CLAUDE/package/notes only；synthetic home, exact0700 short TMPDIR；production Child policies and finite startup self_check retained；default capture plus --show-output；incremental0/jobs2/threads1/LC_ALL=C/TZ=UTC/RUST_BACKTRACE=0；900s wrapper ceiling, only owned positive PID+matching start/cwd TERM recovery; any recovery/timeout/proof missing INVALID'
dump(O / 'baseline.plan.json', baseline)
dump(O / 'mutant.plan.json', {**baseline, 'phase': 'mutant'})
environment = json.loads((PREVIOUS / 'environment-shorttmp.json').read_text())
dump(O / 'environment.json', environment)
(O / 'runs').mkdir()
driver = json.loads((PREVIOUS / 'baseline-command-shorttmp.json').read_text())
driver.update(argv=[str(W / 'apps/desktop/sidecars/node/bin/node'), str(WORKER / 'scripts/agent-checks/evidence.mjs'), 'run', str(O / 'baseline.plan.json'), str(O / 'runs/baseline')], cwd=str(WORKER), environment_file=str(O / 'environment.json'), required_run_parent=str(O / 'runs'), private_tmp_identity_file=str(O / 'short-tmp-identity.json'))
dump(O / 'baseline-command.json', driver)
selected = [r for r in mapped if r['ticket'] == '60']
assert len(selected) == 3
diagnostics = ['turn 2 request carries SYNTHETIC_MODEL_REPLY', 'the attachment sent in turn 1 still reads back as it was', 'a missing context snapshot reads as absent']
for number, (row, diagnostic) in enumerate(zip(selected, diagnostics), 1):
    row['id'] = f'c{number:02d}-{row["form"]}-{row["current_line"]}'
    row['test'] = TEST
    row['failureContains'] = [diagnostic]
    data = originals[row['file']]
    a, b = row['current_byte_range']
    mutant = data[:a] + row['replacement_token'].encode() + data[b:]
    path = O / 'mutants' / (row['id'] + '.diff')
    path.parent.mkdir(exist_ok=True)
    path.write_text(unified(row['file'], data, mutant))
    row['mutant_diff_sha256'] = sha(path.read_bytes())
    dump(O / 'comparisons' / (row['id'] + '.json'), {'baseline': str(O / 'runs/baseline/receipt.json'), 'mutant': str(O / 'runs' / row['id'] / 'receipt.json'), 'changedInputs': [row['file']], 'failureContains': [diagnostic]})
dump(O / 'source-map.json', {'source_pin': PIN, 'rows': selected})
policy = json.loads((PREVIOUS / 'comparison-policy.json').read_text())
policy.update(expected_test=TEST, runtime_authorized=False)
policy['manual_cleanup'] = 'Only captured own positive descendant PID + unchanged start + unchanged recorded/fresh cwd under worker/shared target/exact identity-verified private root; TERM only. No group/KILL/unknown PID. Recovery always INVALID.'
policy['new_baseline_required'] = 'The ordinary4 baseline is a different FQN/argv/fixture. Reuse its runtime/home/shutdown audit design, never its receipt as context3 compare baseline.'
dump(O / 'comparison-policy.json', policy)

syntax = []
c = ensure_crapper()
for file, (_, data) in changes.items():
    _, tree = c.languages.treesitter.parse(data.decode(), 'rust')
    assert not tree.root_node.has_error, file
    syntax.append({'file': file, 'tree_sitter_error_nodes': False})
for row in selected:
    data = originals[row['file']]
    a, b = row['current_byte_range']
    _, tree = c.languages.treesitter.parse((data[:a] + row['replacement_token'].encode() + data[b:]).decode(), 'rust')
    assert not tree.root_node.has_error, row['id']
check = subprocess.run(['git', 'apply', '--check', str(O / 'fixture.diff')], cwd=W, capture_output=True, text=True)
(O / 'fixture.apply-check.stdout.txt').write_text(check.stdout)
(O / 'fixture.apply-check.stderr.txt').write_text(check.stderr)
assert check.returncode == 0
assert all((W / p).read_bytes() == content for p, content in root_bytes.items())
assert all((WORKER / p).read_bytes() == content for p, content in originals.items() if p not in changes)
assert all(sha((A / p).read_bytes()) == expected for p, expected in protected.items())
dump(O / 'source-manifest.json', {'source_pin': PIN, 'preparation_sweep_head': SWEEP, 'worker': str(WORKER), 'root_files': {p: sha(b) for p, b in root_bytes.items()}, 'source_pin_files': {p: sha(b) for p, b in originals.items()}, 'worker_files': {p: sha((WORKER / p).read_bytes()) for p in tracked}, 'added_helper': {HELPER: sha(helper)}, 'fixture_files': [{'file': f, 'before_sha256': sha(b), 'after_sha256': sha(a)} for f, (b, a) in changes.items()]})
dump(O / 'static-checks.json', {'all43_native_sites_remapped': True, 'old_function_body_changes': [r['ledger_id'] for r in mapped if not r['function_unchanged_since_1122']], 'all43_sweep_functions_match_pin': all(r['sweep_function_identical_to_pin'] for r in mapped), 'rust_tree_sitter_syntax': syntax, 'mutant_text_syntax_count': len(selected), 'python_AST': 'PASS', 'wrapper_signal_call': 'one os.kill(positive_identity_checked_pid, SIGTERM), not executed', 'fixture_apply_check': check.returncode, 'owning_product_unchanged': True, 'production_function_audit': preserved_functions, 'old_archive_files_preserved': len(protected), 'short_root_identity_valid': True, 'helper_identical_to_audited_ordinary4': sha(helper) == sha((PREVIOUS / 'measurement_no_tools.rs').read_bytes()), 'ordinary_runtime_files_identical': True, 'runtime_tests': 0, 'rust_compiles': 0, 'typecheck': 'NOT_RUN', 'baseline': 'NOT_RUN', 'mutants': 'NOT_RUN', 'native': 'NOT_RUN'})
dump(O / 'binding-plan.json', {
    'source_pin': PIN, 'preparation_sweep_head': SWEEP, 'execution_head': None,
    'execution_head_rule': 'After archive commit/root review, root separately grants single exact baseline window and freezes actual current sweep HEAD. Baseline/mutants/restored share that identity; no commits during compare.',
    'worker': str(WORKER), 'scope': TEST, 'fixture_sha256': sha(fixture.encode()),
    'argv': argv, 'environment_sha256': sha((O / 'environment.json').read_bytes()),
    'runtime_manifest_sha256': sha((O / 'runtime-manifest.json').read_bytes()), 'command_sha256': sha(command.encode()),
    'required_preflight': ['root exact execution window; no shared-target user', 'HEAD/source/fixture/plan/wrapper/runtime/short-root identity checks', 'disk available >=5GiB', 'new outputs absent; old raw/binaries/coverage preserved'],
    'order_after_separate_authorization': ['one exact fresh baseline PASS with complete fixture and command proof', 'only root-authorized c01..c03 single token with each finally exact source SHA restoration and touch', 'each compare against that new baseline and predeclared same-target diagnostic', 'same scope restored PASS before window release'],
    'nominal_estimate': 'baseline1–3min; three single mutants plus same-scope restored roughly4–8min; total5–11min if shared target remains warm',
    'hard_wrapper_ceiling_seconds_per_command': 900, 'planned_cargo_invocations_if_all_later_authorized': 5,
    'current_authorization': 'PREPARE_ONLY; no baseline/mutant/test/native process started',
    'must_stop_and_preserve': ['any SURVIVED or INVALID: report original result, no product fix/blind rerun', 'startup/wait timeout/signal/compile/zero hits/drift/missing proof/extra recovery INVALID', 'no blanket remaining42+home or previous completed scopes'],
})
dump(O / 'ready.json', {'prepared_at': datetime.datetime.now(datetime.timezone.utc).isoformat(), 'source_pin': PIN, 'sweep_head_before_archive_commit': SWEEP, 'worker': str(WORKER), 'remaining_fx': 42, 'home': 1, 'selected_next_points': 3, 'mapped_sites': len(mapped), 'fixture_sha256': sha(fixture.encode()), 'command_sha256': sha(command.encode()), 'baseline_driver_sha256': sha((O / 'baseline-command.json').read_bytes()), 'baseline_plan_sha256': sha((O / 'baseline.plan.json').read_bytes()), 'original_archive_files_preserved': len(protected), 'no_product_change': True, 'no_old_work_or_target_deleted': True, 'runtime_authorized': False, 'rust_compiles': 0, 'runtime_tests': 0, 'mutants_run': 0, 'root_read_before_single_baseline': True})
print(json.dumps({'ready': True, 'remaining_fx': 42, 'home': 1, 'mapped43': len(mapped), 'selected3': [r['id'] for r in selected], 'fixture_sha256': sha(fixture.encode()), 'old_archives_preserved': len(protected), 'rust_or_test_or_native_processes': 0}, ensure_ascii=False))
