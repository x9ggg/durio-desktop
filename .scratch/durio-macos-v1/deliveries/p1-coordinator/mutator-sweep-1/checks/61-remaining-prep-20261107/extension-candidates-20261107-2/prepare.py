"""Static preparation only: source copy, observational fixture, APFS dependency clone and plans.

Never invokes Rust, a fixture, a provider, installation, or the proposed shared target.
Every invocation requires new worker/runtime/output directories. Old attempts remain intact.
"""

import argparse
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

TEMPLATES = Path(__file__).resolve().parent
F1_ARCHIVE = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-f1-private-runtime-20261107-1')
LEDGER = Path('/private/tmp/claude-501/-Users-nineofour-Durio-desktop/808ad549-c781-46a4-b39b-4dbe42dfdaa8/scratchpad/remaining62-status-after-f1-20261107.json')
TARGET = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target'
PYTHON = '/Users/nineofour/.local/share/uv/tools/mutator/bin/python'
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
FILES = 'apps/desktop/src-tauri/src/run_manager/files.rs'
PAUSE = 'apps/desktop/src-tauri/src/run_manager/pause.rs'
TESTS = 'apps/desktop/src-tauri/src/run_manager/tests.rs'
PREFIX = 'run_manager::tests::measurement_file_remaining::'
CASES = {
    'F2-record-failure-terminal': {
        'fqn': PREFIX + 'an_unrecordable_real_pi_buffer_gate_finishes_its_undispatched_tool_call',
        'points': [], 'regression': True,
        'diagnostic': '61 regression unrecordable buffer gate terminates its undispatched ToolCall',
        'arrival': 'Same real Pi gated-write and synthetic buffer_decision INSERT failure as F2-record-failure.',
        'finite_end': 'Normal release and full resource proof precede the independent NotStarted assertion. A valid failure is retained as RED and stops F2; no product fix is included.',
    },
    'F2-choice': {
        'fqn': PREFIX + 'a_real_pi_dirty_buffer_gate_keeps_its_originating_run_identity',
        'points': ['r28'],
        'diagnostic': '61 F2 buffer gate belongs to its originating Run before overwrite',
        'arrival': 'Real Pi gated-write, actual Asked or terminal Run; answer the actual Asked.id regardless of its run_id.',
        'finite_end': 'gated-write accepts its actual result; answer all actual pending gates, normal stop then Gateway shutdown on every exit.',
    },
    'F2-record-failure': {
        'fqn': PREFIX + 'a_real_pi_write_with_an_unrecordable_buffer_gate_stops_only_its_run_without_dispatch',
        'points': ['r29'],
        'diagnostic': '61 F2 gate recording failure stops the originating Run without dispatch',
        'arrival': 'Real Pi gated-write plus synthetic-store BEFORE INSERT buffer_decision failure; no fabricated proposal or tool record.',
        'finite_end': 'Synchronous gate-record error returns a real failed result or stops the original Run; normal stop/shutdown handles either actual terminal path.',
    },
    'wire-first': {
        'fqn': PREFIX + 'the_first_real_pi_file_step_is_consumed_as_new_work_before_stopping',
        'points': ['rm52', 'rm54'],
        'diagnostic': '61 wire first real file step is accepted as new work',
        'arrival': 'Actual Gateway FileOpRequested step0 has entered receive_tool; cfg(test) copies its already computed decision after releasing tools lock.',
        'finite_end': 'Accepted baseline read finishes naturally; consumed rejection is frozen immediately, then normal stop/shutdown. Missing barrier is INVALID.',
    },
    'wire-second': {
        'fqn': PREFIX + 'the_real_pi_second_edit_step_is_consumed_before_stopping',
        'points': ['rm53', 'r35'],
        'diagnostic': '61 wire real second edit step is accepted after its first result',
        'arrival': 'Real Pi edit-unmatched completes step0 read and produces actual step1 abandon; observe receive_tool consumption, not just frame creation.',
        'finite_end': 'Freeze actual acceptance first; normal stop and Gateway shutdown end an ignored second step without a manufactured ToolExecFinished. No completion wait is used as K.',
    },
    'wire-output': {
        'fqn': PREFIX + 'a_real_pi_read_fetches_its_recorded_output_over_the_gateway_socket',
        'points': ['rm88', 'rm89'],
        'diagnostic': '61 wire Pi receives the recorded output of its actual read',
        'arrival': 'Real Pi read-path reads synthetic marker; its actual Operations output fetch uses Gateway ReadToolOutput Unix socket and real persisted step output.',
        'finite_end': 'Finite read-path accepts actual success/error; output refusal triggers actual unreadable-output gap and normal stop. Baseline requires literal marker in model output.',
    },
}
EXT_PREFIX = 'run_manager::tests::measurement_file_extension::'
CASES.update({
    'wire-repeat-first': {
        'fqn': EXT_PREFIX + 'a_duplicate_first_request_over_the_real_control_socket_does_not_restart_the_call',
        'points': ['rm55'], 'expected_runs': 1,
        'diagnostic': '61 repeated first wire request does not create another step or stop the Run',
        'arrival': 'Real Pi gated-write and actual unsaved-buffer Asked before explicit replay of its first request through the same authenticated control socket; synthetic robustness input, not Pi-natural.',
        'finite_end': 'No command in flight at replay. Release the actual gate if it remains pending; keep real duplicate-record/gap facts and normal finite product shutdown.',
    },
    'wire-overlap': {
        'fqn': EXT_PREFIX + 'an_overlapping_next_step_over_the_real_control_socket_is_not_taken_mid_read',
        'points': ['r27'], 'expected_runs': 1,
        'diagnostic': '61 overlapping next wire step is not accepted while the original read is in flight',
        'arrival': 'Real edit step0 reads FIFO, actual reader held; request actual pause before synthetic overlapping Abandon step1 is written to the real control socket. Not Pi-natural.',
        'finite_end': 'Registered panic-safe writer naturally ends the real read before public resume; snapshot exact consumer decision and actual recorded outcome, then normal stop/shutdown.',
    },
    'wire-nonread-edit': {
        'fqn': EXT_PREFIX + 'an_edit_cannot_use_a_successful_nonread_control_step_as_its_read_identity',
        'points': ['r31'], 'expected_runs': 1,
        'diagnostic': '61 an edit without a successful read cannot write using another operation output',
        'arrival': 'Actual Pi edit ToolCall/Trace, explicitly transform step0 to successful non-Read List on the actual socket. List output equals known marker bytes; Pi naturally computes its later write. The transformed first step is protocol robustness input, not Pi-natural.',
        'finite_end': 'Every actual command is finite; observe disk and actual dispatched steps after real Pi/model terminal behavior, then normal shutdown.',
    },
    'F3-pause-result': {
        'fqn': EXT_PREFIX + 'a_real_fifo_read_result_waits_at_the_requested_pause_before_any_next_model_request',
        'points': ['r40', 'r41'], 'expected_runs': 1,
        'diagnostic': '61 a recorded real FIFO read stays at its pause boundary before resume',
        'arrival': 'Real last FIFO read, actual reader, public pause, registered natural FIFO EOF. Require actual Paused or actual next upstream request/Run terminal; deadline is INVALID.',
        'finite_end': 'Freeze actual boundary before public resume; original owned FIFO guard also releases on body panic, then normal product stop/shutdown.',
    },
    'F4-two-edit-runs': {
        'fqn': EXT_PREFIX + 'ending_one_real_edit_run_while_both_wait_for_their_next_step_preserves_the_other',
        'points': ['r36', 'r37', 'r38', 'r39'], 'expected_runs': 2,
        'diagnostic': '61 only the ending Run closes its real waiting file call',
        'arrival': 'Two actual Pi edit-unmatched Runs; independent socket-side lanes hold each original first step>0 and all later frames for that Run. Raw frame identities and seq are preserved.',
        'finite_end': 'Normal stop first Run and observe product Aborted fallback; freeze both public ToolCall facts. Release all lanes in original per-Run order; second Run naturally completes, first late steps are normally ignored; Gateway shutdown ends its remaining waiter.',
    },
    'F5-halted-edit-result': {
        'fqn': EXT_PREFIX + 'a_real_paused_nonlast_edit_read_ending_after_stop_notifies_its_originating_run',
        'points': ['r42'], 'expected_runs': 1,
        'diagnostic': '61 a halted edit result announces the originating Run identity',
        'arrival': 'Real nonlast edit read of FIFO, public pause, natural EOF, actual Paused, public stop; cfg(test) copies key only after the actual unfinished-result end callback returned.',
        'finite_end': 'Keep real RunChanged ids after stop; all FIFO writers release before public stop/shutdown and resources are audited before business assertions.',
    },
    'wire-total-decision': {
        'fqn': EXT_PREFIX + 'the_first_real_file_request_has_a_total_control_dispatch_decision',
        'points': ['rm56', 'rm57'], 'expected_runs': 1, 'compile_only': True,
        'diagnostic': '61 first file control decision is total',
        'arrival': 'Real first read entry baseline; two isolated boolean match-arm literal mutations are statically suspected non-exhaustive.',
        'finite_end': 'Require actual compiler evidence before INVALID. These two points never receive a K conclusion or project compare from this package; no AST-only compiler claim.',
    },
})
parser = get_parser('rust')


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('x') as stream:
        json.dump(value, stream, ensure_ascii=False, indent=2)
        stream.write('\n')


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open('xb') as stream:
        stream.write(data.encode() if isinstance(data, str) else data)


def git(tree, *args):
    return subprocess.check_output(['git', *args], cwd=tree)


def record(path):
    info = path.lstat()
    assert stat.S_ISREG(info.st_mode), path
    return {'sha256': sha(path.read_bytes()), 'bytes': info.st_size, 'mode': stat.S_IMODE(info.st_mode)}


def replace_once(path, before, after):
    text = path.read_text()
    assert text.count(before) == 1, (path, before)
    path.write_text(text.replace(before, after))


def function(data, name):
    found = []
    def visit(node):
        if node.type == 'function_item' and node.child_by_field_name('name').text.decode() == name:
            found.append(node)
        for child in node.children:
            visit(child)
    tree = parser.parse(data)
    assert not tree.root_node.has_error
    visit(tree.root_node)
    assert len(found) == 1, (name, len(found))
    return found[0]


def point(data, form, anchor, token, replacement, token_offset=0):
    node = function(data, form)
    body = data[node.start_byte:node.end_byte]
    assert body.count(anchor.encode()) == 1, (form, anchor)
    start = node.start_byte + body.index(anchor.encode()) + token_offset
    end = start + len(token.encode())
    assert data[start:end] == token.encode(), (form, anchor, token)
    changed = data[:start] + replacement.encode() + data[end:]
    after = function(changed, form)
    return {'byte_range': [start, end], 'line': data[:start].count(b'\n') + 1,
        'original_token': token, 'replacement_token': replacement,
        'original_function_sha256': sha(data[node.start_byte:node.end_byte]),
        'mutant_function_sha256': sha(changed[after.start_byte:after.end_byte]),
        'original_file_sha256': sha(data), 'mutant_file_sha256': sha(changed)}, changed


def materialize(tree, pin, worker):
    before = {}
    for entry in git(tree, 'ls-tree', '-rz', pin).split(b'\0'):
        if not entry:
            continue
        meta, name = entry.split(b'\t', 1)
        name = name.decode()
        if name.startswith('.scratch/'):
            continue
        mode, kind, oid = meta.decode().split()
        assert kind == 'blob' and mode in ('100644', '100755'), name
        data = git(tree, 'cat-file', 'blob', oid)
        target = worker / name
        write(target, data)
        target.chmod(int(mode[-3:], 8))
        before[name] = {**record(target), 'git_object': oid, 'git_mode': mode}
    return before


def apply_fixture(worker):
    env = {**os.environ, 'GIT_CEILING_DIRECTORIES': str(worker.parent)}
    subprocess.run(['git', 'apply', '--check', '--unsafe-paths', str(TEMPLATES / 'foundation.diff')], cwd=worker, env=env, check=True)
    subprocess.run(['git', 'apply', '--unsafe-paths', str(TEMPLATES / 'foundation.diff')], cwd=worker, env=env, check=True)
    for name in ['measurement_file_resources.rs', 'measurement_file_remaining.rs', 'measurement_file_controls.rs', 'measurement_file_extension.rs']:
        write(worker / 'apps/desktop/src-tauri/src/run_manager/tests' / name, (TEMPLATES / name).read_bytes())
    with (worker / TESTS).open('a') as stream:
        stream.write('\n// Measurement-only finite #61 groups; exact FQNs only.\nmod measurement_file_resources;\nmod measurement_file_remaining;\nmod measurement_file_controls;\nmod measurement_file_extension;\n')
    replace_once(worker / 'apps/desktop/src-tauri/src/run_manager/tests/files.rs',
        '    fn leave_draft(&self, name: &str, text: &str) -> String {',
        '    pub(super) fn leave_draft(&self, name: &str, text: &str) -> String {')
    replace_once(worker / RM,
        '    measurement_file_executions: Arc<Mutex<Vec<MeasurementFileExecution>>>,',
        '    measurement_file_executions: Arc<Mutex<Vec<MeasurementFileExecution>>>,\n    #[cfg(test)]\n    measurement_receives: Arc<Mutex<Vec<MeasurementReceive>>>,')
    replace_once(worker / RM, 'type BaselineAfterRead = Arc<dyn Fn(&std::path::Path) + Send + Sync>;',
        '''type BaselineAfterRead = Arc<dyn Fn(&std::path::Path) + Send + Sync>;

#[cfg(test)]
#[derive(Debug, Clone)]
struct MeasurementReceive {
    key: ToolKey,
    step: Option<u32>,
    accepted: Option<bool>,
}''')
    replace_once(worker / RM, '            measurement_file_executions: Default::default(),',
        '            measurement_file_executions: Default::default(),\n            #[cfg(test)]\n            measurement_receives: Default::default(),')
    replace_once(worker / RM, '        drop(tools);\n        match accepted {',
        '''        drop(tools);
        // Measurement-only observation of the actual consumer result; does not block or select it.
        #[cfg(test)]
        unpoisoned(&self.measurement_receives).push(MeasurementReceive {
            key: (request.run_id.clone(), request.call_id.clone()),
            step: request.file.as_ref().map(|step| step.step),
            accepted,
        });
        match accepted {''')
    with (worker / 'apps/desktop/src-tauri/src/buffers.rs').open('a') as stream:
        stream.write('''
// Measurement-only, read-only release audit; never chooses/withdraws a gate.
#[cfg(test)]
impl Buffers {
    pub(crate) fn measurement_pending(&self) -> usize {
        unpoisoned(&self.pending).len()
    }
}
''')

    replace_once(worker / TESTS,
        '    credentials: Arc<crate::test_support::FakeCredentials>,',
        '    credentials: Arc<crate::test_support::FakeCredentials>,\n    measurement_controls: measurement_file_controls::Controls,')
    replace_once(worker / TESTS, '    Fx {\n        data:',
        '    let measurement_controls = measurement_file_controls::Controls::new(data.path());\n    Fx {\n        data:')
    replace_once(worker / TESTS, '        credentials,\n        extra_cleanup: true,\n    }\n}',
        '        credentials,\n        extra_cleanup: true,\n        measurement_controls,\n    }\n}')
    replace_once(worker / RM,
        '    measurement_receives: Arc<Mutex<Vec<MeasurementReceive>>>,',
        '    measurement_receives: Arc<Mutex<Vec<MeasurementReceive>>>,\n    #[cfg(test)]\n    measurement_result_ends: Arc<Mutex<Vec<ToolKey>>>,')
    replace_once(worker / RM, '            measurement_receives: Default::default(),',
        '            measurement_receives: Default::default(),\n            #[cfg(test)]\n            measurement_result_ends: Default::default(),')
    replace_once(worker / PAUSE,
        '            self.end_file_call(&key.0, &tool_call_id, &why, cancelled);',
        '            self.end_file_call(&key.0, &tool_call_id, &why, cancelled);\n            #[cfg(test)]\n            unpoisoned(&self.measurement_result_ends).push(key.clone());')
    for name in ['measurementMain.ts', 'measurementWire.ts']:
        write(worker / 'packages/gateway/src' / name, (TEMPLATES / name).read_bytes())


def runtime_clone(worker, runtime, out):
    inherited = json.loads((F1_ARCHIVE / 'runtime-manifest.json').read_text())
    oldroot = Path(inherited['frozen_root'])
    oldworker = Path(json.loads((F1_ARCHIVE / 'binding.private-static.json').read_text())['worker_path'])
    # Verify original runtime bytes/links before cloning; never mutate that installation or worker.
    for name, expected in inherited['files'].items():
        assert sha(Path(name).read_bytes()) == expected, name
    for item in inherited['links']:
        link = Path(item['link'])
        assert link.is_symlink() and os.readlink(link) == item['target']
        assert str(link.resolve(strict=True)) == item['realpath']
    subprocess.run(['/bin/cp', '-cR', str(oldroot), str(runtime)], check=True)
    relocated = []
    for path in sorted(runtime.rglob('*')):
        if path.is_symlink():
            target = os.readlink(path)
            remapped = target.replace(str(oldroot), str(runtime)).replace(str(oldworker), str(worker))
            if remapped != target:
                path.unlink()
                path.symlink_to(remapped)
                relocated.append({'path': str(path.relative_to(runtime)), 'before_link': target, 'after_link': remapped})
        elif path.is_file() and path.parent.name == '.bin':
            raw = path.read_bytes()
            remapped = raw.replace(str(oldroot).encode(), str(runtime).encode()).replace(str(oldworker).encode(), str(worker).encode())
            if remapped != raw:
                write(out / 'original-runtime-shims' / sha(raw), raw)
                path.write_bytes(remapped)
                relocated.append({'path': str(path.relative_to(runtime)), 'before_sha256': sha(raw), 'after_sha256': sha(remapped)})
    links = []
    for name, target in [
        ('node_modules', runtime / 'node_modules'),
        ('apps/desktop/sidecars/node', runtime / 'apps/desktop/sidecars/node'),
        ('packages/gateway/node_modules', runtime / 'packages/gateway/node_modules'),
    ]:
        dest = worker / name
        assert not dest.exists() and not dest.is_symlink()
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.symlink_to(target, target_is_directory=True)
        links.append({'link': str(dest), 'target': str(target), 'realpath': str(dest.resolve(strict=True))})
    files = {}
    for path in sorted(runtime.rglob('*')):
        if path.is_symlink():
            resolved = path.resolve(strict=True)
            assert resolved.is_relative_to(runtime) or resolved.is_relative_to(worker / 'packages/protocol'), path
            links.append({'link': str(path), 'target': os.readlink(path), 'realpath': str(resolved)})
        elif path.is_file():
            original = oldroot / path.relative_to(runtime)
            assert original.stat().st_ino != path.stat().st_ino, 'APFS clone must not share a mutable file inode'
            files[str(path)] = sha(path.read_bytes())
    files[str(Path(PYTHON).resolve(strict=True))] = sha(Path(PYTHON).resolve(strict=True).read_bytes())
    versions = dict(inherited['versions'])
    node = runtime / 'apps/desktop/sidecars/node/bin/node'
    assert subprocess.check_output([str(node), '--version'], text=True).strip() == 'v26.13.0'
    for package in ['pi-coding-agent', 'pi-ai']:
        assert json.loads((runtime / f'packages/gateway/node_modules/@earendil-works/{package}/package.json').read_text())['version'] == '1.4.0'
    result = {'state': 'PRIVATE_APFS_CLONE_STATIC_BOUND_NOT_AUTHORIZED', 'frozen_root': str(runtime),
        'inherited_archive': str(F1_ARCHIVE), 'inherited_manifest_sha256': sha((F1_ARCHIVE / 'runtime-manifest.json').read_bytes()),
        'files': files, 'links': links, 'versions': versions, 'dependency_trees': {},
        'source_installation_unmodified': True, 'apfs_clone_not_hardlinks': True,
        'relocations': relocated, 'runtime_authorized': False, 'compiler_identity': None,
        'runtime_installed_lock_sha256': sha((runtime / 'pnpm-lock.yaml').read_bytes()),
        'current_worker_lock_sha256': sha((worker / 'pnpm-lock.yaml').read_bytes()),
        'lock_provenance_note': 'The complete F1 verified installed dependency closure is privately cloned. Its historical installation lock is preserved separately from the current source lock; no pnpm install or claim of a current clean install.',
    }
    dump(out / 'runtime-manifest.json', result)
    return result


def remap_points(worker, pin, out):
    historical = json.loads((TEMPLATES / 'historical-source-map.json').read_text())['rows']
    rows = []
    targets = {name: (worker / name).read_bytes() for name in [RM, FILES, PAUSE]}
    spec = [
        ('rm52', 'receive_tool', 'f.step > 0', '>', '>=', len('f.step ')),
        ('rm53', 'receive_tool', 'f.step > 0', '0', '1', len('f.step > ')),
        ('rm54', 'receive_tool', 'slot.insert(ToolLife::default());\n                    Some(true)', 'true', 'false', len('slot.insert(ToolLife::default());\n                    Some(')),
        ('rm55', 'receive_tool', 'Entry::Occupied(_) => Some(false)', 'false', 'true', len('Entry::Occupied(_) => Some(')),
        ('rm56', 'receive_tool', 'Some(true) => drop(tokio::spawn', 'true', 'false', len('Some(')),
        ('rm57', 'receive_tool', 'Some(false) => eprintln!', 'false', 'true', len('Some(')),
        ('rm88', 'owns_output', '!outputs.iter().any', '!', '', 0),
        ('rm89', 'owns_output', 'o == blob_id', '==', '!=', len('o ')),
    ]
    for ledger_id, form, anchor, token, replacement, offset in spec:
        mapping, changed = point(targets[RM], form, anchor, token, replacement, offset)
        rows.append({'ledger_id': ledger_id, 'file': RM, 'form': form, 'old_attribution_site_ordinal': int(ledger_id[2:]), **mapping, '_changed': changed})
    file_specs = [
        ('r27', FILES, 'track_file_call', 'in_step: true', 'true', 'false', len('in_step: ')),
        ('r28', FILES, 'buffer_gate', 'Some(&key.0)', '0', '1', len('Some(&key.')),
        ('r29', FILES, 'buffer_gate', 'self.refuse_for_gap(&key.0', '0', '1', len('self.refuse_for_gap(&key.')),
        ('r31', FILES, 'remember_read', 'call.reads && ok', '&&', '||', len('call.reads ')),
        ('r35', FILES, 'hand_back', 'call.in_step = false', 'false', 'true', len('call.in_step = ')),
        ('r36', FILES, 'end_waiting_file_calls', 'key.0 == run_id', '0', '1', len('key.')),
        ('r37', FILES, 'end_waiting_file_calls', 'key.0 == run_id', '==', '!=', len('key.0 ')),
        ('r38', FILES, 'end_waiting_file_calls', 'key.0 == run_id && tool.file', '&&', '||', len('key.0 == run_id ')),
        ('r39', FILES, 'end_waiting_file_calls', '!call.in_step', '!', '', 0),
        ('r40', PAUSE, 'until_result_may_go', '!self.pause_holds(&key.0)', '!', '', 0),
        ('r41', PAUSE, 'until_result_may_go', '!self.pause_holds(&key.0)', '0', '1', len('!self.pause_holds(&key.')),
        ('r42', PAUSE, 'until_result_may_go', 'self.end_file_call(&key.0', '0', '1', len('self.end_file_call(&key.')),
    ]
    for ledger_id, name, form, anchor, token, replacement, offset in file_specs:
        previous = next(row for row in historical if row['ledger_id'] == ledger_id)
        assert (previous['original_token'], previous['replacement_token']) == (token, replacement)
        mapping, changed = point(targets[name], form, anchor, token, replacement, offset)
        rows.append({'ledger_id': ledger_id, 'file': name, 'form': form,
            'old_attribution_site_ordinal': previous['old_attribution_site_ordinal'], **mapping, '_changed': changed})
    assert len(rows) == 20
    ready = {point: case for case, info in CASES.items() for point in info['points']}
    variants = {'baseline': {name: sha(data) for name, data in targets.items()}}
    for row in rows:
        changed = row.pop('_changed')
        name = row['file']
        patch = ''.join(difflib.unified_diff(targets[name].decode().splitlines(keepends=True), changed.decode().splitlines(keepends=True), fromfile='a/' + name, tofile='b/' + name))
        write(out / 'mutants' / (row['ledger_id'] + '.diff'), patch)
        row.update({'source_pin': pin, 'fixture_baseline': True, 'diff_sha256': sha(patch.encode()),
            'case': ready.get(row['ledger_id']), 'fqn': CASES[ready[row['ledger_id']]]['fqn'] if row['ledger_id'] in ready else None,
            'state': 'STATIC_CANDIDATE_NOT_RUN' if row['ledger_id'] in ready else 'NOT_PREPARED_NO_CONCLUSION',
            'baseline': 'NOT_RUN', 'mutant': 'NOT_RUN', 'runtime_authorized': False})
        if row['ledger_id'] in ready:
            variants[row['ledger_id']] = {**variants['baseline'], name: sha(changed)}
    dump(out / 'source-map.json', {'source_pin': pin, 'rows': rows, 'runnable_candidate_points': list(ready), 'runtime_authorized': False})
    return rows, variants


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--tree', type=Path, required=True)
    args.add_argument('--pin', required=True)
    args.add_argument('--out', type=Path, required=True)
    args.add_argument('--worker', type=Path, required=True)
    args.add_argument('--runtime', type=Path, required=True)
    options = args.parse_args()
    tree, pin, out, worker, runtime = options.tree.resolve(), options.pin, options.out.resolve(), options.worker.resolve(), options.runtime.resolve()
    assert worker.is_relative_to(tree / 'target/mutation-workers') and runtime.is_relative_to(tree / 'target')
    assert not any(path.exists() for path in [out, worker, runtime]), 'new attempt directories only'
    assert git(tree, 'diff', '--name-only', pin, 'HEAD', '--', '.', ':!.scratch') == b''
    assert git(tree, 'diff', '--name-only', '--', '.', ':!.scratch') == b''
    out.mkdir(parents=True)
    worker.mkdir(parents=True)
    before = materialize(tree, pin, worker)
    apply_fixture(worker)
    changed = []
    after = {}
    diff = ''
    source_files = set(before) | {
        'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_resources.rs',
        'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_remaining.rs',
        'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_controls.rs',
        'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_extension.rs',
        'packages/gateway/src/measurementMain.ts', 'packages/gateway/src/measurementWire.ts',
    }
    for name in sorted(source_files):
        data = (worker / name).read_bytes()
        after[name] = record(worker / name)
        old = git(tree, 'show', f'{pin}:{name}') if name in before else b''
        if data != old:
            changed.append(name)
            if name.endswith('.rs'):
                assert not parser.parse(data).root_node.has_error, name
            write(out / 'sources/before' / name, old)
            write(out / 'sources/after' / name, data)
            diff += ''.join(difflib.unified_diff(old.decode().splitlines(keepends=True), data.decode().splitlines(keepends=True), fromfile='a/' + name, tofile='b/' + name))
    write(out / 'fixture.diff', diff)
    rows, variants = remap_points(worker, pin, out)
    source = {'source_pin': pin, 'source_tree': git(tree, 'rev-parse', f'{pin}^{{tree}}').decode().strip(),
        'parent_head_at_preparation': git(tree, 'rev-parse', 'HEAD').decode().strip(),
        'worker_path': str(worker), 'all_non_scratch_tracked_files_copied': True,
        'before': before, 'after': after, 'target_files': [RM, FILES, PAUSE], 'variants': variants,
        'fixture_sha256': sha(diff.encode()), 'changed_files': changed}
    dump(out / 'source-manifest.json', source)
    frozen = runtime_clone(worker, runtime, out)
    short = Path(tempfile.mkdtemp(prefix='d61r-', dir='/private/tmp'))
    short.chmod(0o700)
    info = short.lstat()
    identity = {'actual_path': str(short), 'owner_uid': info.st_uid, 'owner_gid': info.st_gid,
        'device': info.st_dev, 'inode': info.st_ino, 'mode': stat.S_IMODE(info.st_mode),
        'created': True, 'alias_used': False, 'socket_path_template_utf8_lengths': {
            name: len(str(short / '.tmpXXXXXX/run' / name).encode()) for name in ['gateway.sock', 'supervisor.sock']}}
    assert max(identity['socket_path_template_utf8_lengths'].values()) < 104
    dump(out / 'short-tmp-identity.json', identity)
    environment = {'CARGO_TARGET_DIR': TARGET, 'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0',
        'TMPDIR': str(short) + '/', 'RUST_TEST_THREADS': '1', 'LC_ALL': 'C', 'TZ': 'UTC', 'RUST_BACKTRACE': '0'}
    dump(out / 'environment.json', environment)
    binding = {'runtime_authorized': False, 'rebind_required': False, 'worker_head': None,
        'static_source_pin': pin, 'worker_path': str(worker), 'receipt_git_owner': str(tree),
        'receipt_git_branch': git(tree, 'branch', '--show-current').decode().strip(),
        'target_dir': TARGET, 'target_accessed': False, 'short_tmp': str(short),
        'runtime_root': str(runtime), 'source_manifest_sha256': sha((out / 'source-manifest.json').read_bytes()),
        'runtime_manifest_sha256': sha((out / 'runtime-manifest.json').read_bytes()),
        'fixture_sha256': sha((out / 'fixture.diff').read_bytes()),
        'exact_fqn_allowlist': [info['fqn'] for info in CASES.values()],
        'case_for_fqn': {info['fqn']: case for case, info in CASES.items()},
        'expected_runs_for_fqn': {info['fqn']: info.get('expected_runs', 1) for info in CASES.values()},
        'compile_only_points': [point for info in CASES.values() if info.get('compile_only') for point in info['points']],
        'case_for_point': {point: case for case, info in CASES.items() for point in info['points']},
        'regression_fqn': CASES['F2-record-failure-terminal']['fqn'],
        'runnable_points': [point for info in CASES.values() for point in info['points']],
        'root_authorization_path': str(worker / '.measurement-61/root-authorization.json'),
        'source_pin_is_distinct_from_receipt_head': True, 'compiler_identity': None,
        'synthetic_tls_authorized_scope': 'This round only: in-memory ephemeral CA/localhost cert and child trust environment; no system trust/Keychain/signing/real model.',
        'remaining': ['root final committed-tip binding', 'root review', 'exclusive target window', 'compiler identity', 'fresh exact baseline and full resource proof']}
    dump(out / 'binding.pre-commit.json', binding)
    dump(out / 'cases.json', CASES)
    meta = worker / '.measurement-61'
    for name in ['source-manifest.json', 'runtime-manifest.json', 'short-tmp-identity.json', 'environment.json', 'cases.json']:
        write(meta / name, (out / name).read_bytes())
    for name in ['command.py', 'audit.py', 'execute_one.py']:
        write(meta / name, (TEMPLATES / name).read_bytes())
        ast.parse((meta / name).read_text())
    dump(meta / 'binding.json', binding)
    dump(meta / 'root-authorization.json', {'exclusive_target_window': False, 'worker_head': None,
        'synthetic_tls_scope_resolved': True, 'authorized_variants': [], 'authorized_fqns': []})
    plans = []
    comparisons = []
    execution = out / 'execution-root-1'
    regression = execution / 'F2-record-failure-terminal'
    for case, info in CASES.items():
        case_root = execution / case
        case_root.mkdir(parents=True)
        for stage in ['baseline', *[stage for point in info['points'] for stage in [point, 'restored-' + point]]]:
            variant = stage if stage in info['points'] else 'baseline'
            plan = {'argv': [PYTHON, str(meta / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--message-format=json', info['fqn'], '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output'],
                'parser': 'cargo', 'phase': 'red' if info.get('regression') else 'mutant' if stage in info['points'] else 'green',
                'inputs': sorted({*['apps/desktop/src-tauri/src', 'apps/desktop/src', 'crates', 'packages/gateway/src', 'packages/protocol/src', 'scripts/fake-upstream', 'scripts/agent-checks'],
                    *[name for name in after if name in ['Cargo.toml', 'Cargo.lock', 'package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', 'tsconfig.base.json'] or name.startswith('apps/desktop/src-tauri/') and not name.startswith('apps/desktop/src-tauri/src/') or name in ['packages/gateway/package.json', 'packages/gateway/tsconfig.json', 'packages/protocol/package.json']],
                    *['.measurement-61/' + name for name in ['command.py', 'binding.json', 'source-manifest.json', 'runtime-manifest.json', 'environment.json', 'short-tmp-identity.json']]}),
                'expectedTests': [info['fqn']], 'timeoutMs': 2147483647,
                'environment': f'macOS arm64; source {pin}; private APFS Node26.13/Pi1.4 closure; exact {case}; same arguments/inputs/environment for baseline-singlepoint-restored; synthetic account home is injected via Hub/ProtectedDirs/Locations, HOME unchanged; real Pi/localhost synthetic TLS only; cfg(test) observe/fault injection only; freeze business before normal gate-release/stop/shutdown; positive PID+start read-only proof, every actual file command naturally collected; no extra cleanup; strict wrapper900s, any timeout/signal/drift/missing proof INVALID; exclusive root window and >=4GiB before each build required.'}
            path = out / 'plans' / case / f'{stage}.json'
            dump(path, plan)
            output = case_root / (stage + '-1')
            command = [PYTHON, '-B', str(meta / 'execute_one.py'), str(path), str(output)]
            if stage != 'baseline':
                command.extend(['--baseline', str(case_root / 'baseline-1/receipt.json'), '--baseline-audit', str(case_root / 'baseline.audit.json')])
            if case in ['F2-choice', 'F2-record-failure']:
                command.extend(['--regression-receipt', str(regression / 'baseline-1/receipt.json'), '--regression-audit', str(regression / 'baseline.audit.json')])
            plans.append({'case': case, 'stage': stage, 'variant': variant, 'fqn': info['fqn'], 'plan': str(path),
                'cwd': str(worker), 'command': command,
                'audit_command': [PYTHON, '-B', str(meta / 'audit.py'), str(meta / 'binding.json'), info['fqn'], str(output / 'receipt.json'),
                    'restored' if stage.startswith('restored-') else stage, str(case_root / (stage + '.audit.json'))],
                'requires_independent_gate_terminal_regression_pass': case in ['F2-choice', 'F2-record-failure'],
                'requires_fresh_pass_baseline_and_audit': stage != 'baseline'})
        for point_id in info['points']:
            if info.get('compile_only'):
                continue
            row = next(row for row in rows if row['ledger_id'] == point_id)
            dump(out / 'comparisons' / f'{point_id}.template.json', {'baseline': 'ABSOLUTE_NEW_BASELINE_RECEIPT', 'mutant': 'ABSOLUTE_SINGLE_POINT_RECEIPT',
                'changedInputs': [row['file']], 'failureContains': [info['diagnostic']]})
            comparison = out / 'comparisons' / f'{point_id}.json'
            dump(comparison, {'baseline': str(case_root / 'baseline-1/receipt.json'), 'mutant': str(case_root / f'{point_id}-1/receipt.json'),
                'changedInputs': [row['file']], 'failureContains': [info['diagnostic']]})
            comparisons.append({'point': point_id, 'case': case, 'cwd': str(worker),
                'command': [str(runtime / 'apps/desktop/sidecars/node/bin/node'), str(worker / 'scripts/agent-checks/evidence.mjs'),
                    'compare', str(comparison), str(case_root / (point_id + '.comparison.json'))],
                'preconditions': ['same-case baseline PASS and resource/artifact audit', 'single-point resource/artifact audit',
                    'exact source restoration plus restored PASS and resource/artifact audit', 'root failure-cause review'],
                'single_patch': str(out / 'mutants' / (point_id + '.diff')),
                'baseline_target_sha256_after_restore': row['original_file_sha256']})
    dump(out / 'commands.json', {'automatic_queue': False, 'runtime_authorized': False, 'commands': plans, 'comparisons': comparisons,
        'order': 'First run the independent F2 terminal regression; compile-only rm56/rm57 require actual INVALID compiler evidence and never project compare; a valid RED stops both F2 cases and is handed to a fresh implementer. Each ready group: new baseline -> resource/artifact audit PASS -> one point -> audit -> restore exact target bytes -> restored check/audit -> project compare; stop group at first INVALID/baseline failure. Never retry into old directories.'})
    dump(out / 'static-checks.json', {'state': 'STATIC_SOURCE_RUNTIME_PLANS_PREPARED', 'source_pin': pin,
        'source_files': len(after), 'changed_files': changed, 'point_count': len(rows), 'runnable_candidate_points': len(binding['runnable_points']),
        'runtime_files': len(frozen['files']), 'runtime_links': len(frozen['links']),
        'rust_syntax_parsed_not_typechecked': True, 'cargo_rustc_rustfmt_fixture_run': False,
        'shared_target_accessed': False, 'runtime_authorized': False, 'free_bytes_after_preparation': shutil.disk_usage(tree).free})
    print(json.dumps({'out': str(out), 'worker': str(worker), 'runtime': str(runtime), 'static_points': len(rows), 'candidate_points': len(binding['runnable_points']), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
