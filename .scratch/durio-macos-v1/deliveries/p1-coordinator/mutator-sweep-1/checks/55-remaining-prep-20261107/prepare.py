"""Static-only preparation: frozen Git source, finite observations, private dependencies and plans.

This module never starts cargo/rustc/rustfmt, a test binary or a fixture. Existing attempts are
immutable. The shared target is recorded as a string and is never accessed here.
"""
import argparse
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PYTHON = '/Users/nineofour/.local/share/uv/tools/mutator/bin/python'
TARGET = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target'
BASE = 'apps/desktop/src-tauri/src/'
RUN = BASE + 'run_manager.rs'
SUP = BASE + 'supervisor.rs'
TESTS = BASE + 'run_manager/tests.rs'
MODULE = BASE + 'run_manager/tests/measurement55.rs'
LEASE = BASE + 'write_lease.rs'
BOUND_SHA = '5da88e2c816e34120c3b85c4dd5afcd810987a92060720dd90e3d6aff687035d'
POST_SHA = 'e7c6a9a0bf271f01f2c81c8185c665052c46ee26cafb710a16db02e401e3e069'
CASES = {
    'approved-run': {
        'point': 'a66',
        'fqn': 'run_manager::tests::measurement55::one_time_approval_reaches_the_actual_run_grant_and_writes_once',
        'diagnostic': 'a one-time approved outside write executes exactly once with its actual Run grant',
    },
    'missing-node': {
        'point': 'a79',
        'fqn': 'run_manager::tests::measurement55::an_admitted_run_names_the_missing_registered_node_before_any_dispatch',
        'diagnostic': 'the refused real ToolCall names its missing registered node path and Missing diagnosis',
    },
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def dump(path, obj):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False) + '\n')


def write(path, raw, mode=0o644):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(raw)
    path.chmod(mode)


def git(tree, *args):
    return subprocess.check_output(['git', '-C', str(tree), *args])


def replace_once(path, old, new):
    raw = path.read_bytes()
    assert raw.count(old) == 1, (path, old[:100], raw.count(old))
    path.write_bytes(raw.replace(old, new, 1))


def function(raw, name):
    from tree_sitter_language_pack import get_parser
    tree = get_parser('rust').parse(raw)
    assert not tree.root_node.has_error, (name, 'Rust syntax error; not typechecked')
    pending, found = [tree.root_node], []
    while pending:
        node = pending.pop()
        if node.type == 'function_item':
            identity = node.child_by_field_name('name')
            if identity and raw[identity.start_byte:identity.end_byte] == name.encode():
                found.append(node)
        pending.extend(node.children)
    assert len(found) == 1, (name, len(found))
    node = found[0]
    return node.start_byte, node.end_byte


def source_copy(tree, pin, worker):
    wanted_roots = ('apps/', 'crates/', 'packages/', 'scripts/')
    before = {}
    entries = git(tree, 'ls-tree', '-rz', '--full-tree', pin).split(b'\0')
    for entry in entries:
        if not entry:
            continue
        header, name = entry.split(b'\t', 1)
        mode, kind, blob = header.split()
        name = name.decode()
        if not (name.startswith(wanted_roots) or '/' not in name):
            continue
        if kind != b'blob' or any(part in name.split('/') for part in ['node_modules', 'target', 'sidecars', 'dist', '.metrics']):
            continue
        assert mode in (b'100644', b'100755'), (name, mode)
        raw = git(tree, 'cat-file', 'blob', blob.decode())
        bits = 0o755 if mode == b'100755' else 0o644
        write(worker / name, raw, bits)
        before[name] = {'sha256': sha(raw), 'mode': bits, 'git_blob': blob.decode()}
    return before


def fixture(worker):
    run = worker / RUN
    replace_once(run, b'    unsettled: Mutex<Vec<WriteSlot>>,', b'''    unsettled: Mutex<Vec<WriteSlot>>,
    #[cfg(test)]
    measurement55_executions: Arc<Mutex<Vec<Measurement55Execution>>>,''')
    replace_once(run, b'            unsettled: Mutex::default(),', b'''            unsettled: Mutex::default(),
            #[cfg(test)]
            measurement55_executions: Default::default(),''')
    raw = run.read_bytes()
    definition = b'''
#[cfg(test)]
#[derive(Debug, Clone)]
struct Measurement55Execution {
    key: ToolKey,
    tool_call_id: String,
    command: String,
    supervisor_pid: u32,
    outcome: Option<ExecOutcome>,
}
'''
    # Place a standalone cfg(test) declaration before the manager impl, never inside a function.
    anchor = b'impl RunManager {'
    assert raw.count(anchor) == 1
    run.write_bytes(raw.replace(anchor, definition + b'\n' + anchor, 1))
    replace_once(run, b'''                Ok((check, outcome)) => {
                    let outcome = outcome.await;''', b'''                Ok((check, outcome)) => {
                    #[cfg(test)]
                    let observed = Measurement55Execution { key: key.clone(), tool_call_id: ready.tool_call_id.clone(),
                        command: prepared.exec.clone(), supervisor_pid: ready.supervisor.pid(), outcome: None };
                    #[cfg(test)]
                    unpoisoned(&self.measurement55_executions).push(observed.clone());
                    let outcome = outcome.await;
                    #[cfg(test)]
                    unpoisoned(&self.measurement55_executions).push(Measurement55Execution { outcome: Some(outcome.clone()), ..observed });''')
    sup = worker / SUP
    replace_once(sup, b'pub struct SupervisorHub {', b'''#[cfg(test)]
pub(crate) type Measurement55Processes = Arc<Mutex<Vec<(String, u32, Result<durio_platform::RunningProcess, String>)>>>;

pub struct SupervisorHub {
    #[cfg(test)]
    measurement55_processes: Measurement55Processes,''')
    replace_once(sup, b'            isolation: Mutex::new(IsolationCheck::Pending),', b'''            isolation: Mutex::new(IsolationCheck::Pending),
            #[cfg(test)]
            measurement55_processes: Default::default(),''')
    replace_once(sup, '        let pid = child.id().expect("刚拉起的子进程有 pid");'.encode(),
        b'        let pid = child.id().expect("' + '刚拉起的子进程有 pid'.encode() + b'''");
        #[cfg(test)]
        unpoisoned(&self.measurement55_processes).push((run_id.to_owned(), pid,
            platform.running_process(pid).map_err(|error| error.to_string())
                .and_then(|process| process.ok_or_else(|| format!("owned Supervisor PID {pid} lacks its initial identity")))));''')
    with sup.open('ab') as stream:
        stream.write(b'''
#[cfg(test)]
impl SupervisorHub {
    pub(crate) fn measurement55_processes(&self) -> Measurement55Processes {
        self.measurement55_processes.clone()
    }
}
''')
    # New 57 owns the synthetic-home and scoped cleanup opt-out; do not copy historical Fx patches.
    tests = worker / TESTS
    assert b'supervisors.test_account_home(account_home.clone());' in tests.read_bytes()
    assert b'    extra_cleanup: bool,' in tests.read_bytes()
    assert b'pub fn owned_pid(&self)' in (worker / (BASE + 'test_support.rs')).read_bytes()
    with tests.open('ab') as stream:
        stream.write(b'\nmod measurement55;\n')
    write(worker / MODULE, (HERE / 'measurement55.rs').read_bytes())
    with (worker / LEASE).open('ab') as stream:
        stream.write(b'''
#[cfg(test)]
impl WriteCoordinator {
    pub(crate) fn measurement55_counts(&self) -> (usize, usize) {
        let queue = unpoisoned(&self.queue);
        (queue.held.len(), queue.waiting.len())
    }
}
''')


def runtime_clone(tree, pin, worker, runtime, out, source, binding_path, post_path, existing=False):
    assert sha(binding_path.read_bytes()) == BOUND_SHA
    assert sha(post_path.read_bytes()) == POST_SHA
    frozen = json.loads(binding_path.read_text())
    post = json.loads(post_path.read_text())
    assert post['sourceInputsStable'] is True
    assert post['runtimeImmutableFilesVerifiedAfter'] == len(frozen['files'])
    assert post['runtimeLinksVerifiedAfter'] == len(frozen['links'])
    for name, expected in frozen['sourceConfigs'].items():
        assert sha(git(tree, 'show', pin + ':' + name)) == expected, ('source configuration drift', name)
    source_raw_links, extra_metadata = {}, {}
    def verify_source():
        for name, expected in frozen['files'].items():
            path = source / name
            assert not path.is_symlink() and sha(path.read_bytes()) == expected, ('frozen file drift', name)
        for name, target in frozen['links'].items():
            path = source / name
            # The supplied full-binding uses resolved link destinations, not raw readlink bytes.
            assert path.is_symlink() and str(path.resolve(strict=True)) == target, ('frozen resolved link drift', name)
            raw_target = os.readlink(path)
            assert name not in source_raw_links or source_raw_links[name] == raw_target, ('raw link changed during preparation', name)
            source_raw_links[name] = raw_target
        for name, expected in post['runtimeMetadataAfter'].items():
            assert sha((source / name).read_bytes()) == expected, ('frozen metadata drift', name)
        # pnpm task-run state is intentionally outside the immutable installation manifest.
        # Bind these three small inert files separately; do not silently accept other extras.
        task_state = source / 'node_modules/.pnpm-task-run-state-v1'
        if task_state.exists():
            current = {str(path.relative_to(source)): sha(path.read_bytes())
                for path in task_state.iterdir() if path.is_file() and not path.is_symlink()}
            assert not extra_metadata or current == extra_metadata, 'task-state metadata changed during preparation'
            extra_metadata.update(current)
    verify_source()
    roots = ['node_modules', 'packages/gateway/node_modules', 'apps/desktop/sidecars/node']
    if existing:
        assert runtime.is_dir() and all((runtime / name).is_dir() for name in roots)
    else:
        runtime.mkdir()
        for name in roots:
            dest = runtime / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            subprocess.run(['/bin/cp', '-cR', str(source / name), str(dest)], check=True)
    relocated = []
    files, links = {}, []
    for path in sorted(runtime.rglob('*')):
        relative = str(path.relative_to(runtime))
        if path.is_symlink():
            old = os.readlink(source / relative)
            if str((source / relative).resolve(strict=True)) == str(source / 'packages/protocol'):
                new = str(worker / 'packages/protocol')
            else:
                new = old.replace(str(source), str(runtime))
            assert os.readlink(path) in ([new] if existing else [old, new]), ('unexpected private link', relative)
            if old != new:
                if os.readlink(path) != new:
                    path.unlink(); path.symlink_to(new)
                relocated.append({'path': relative, 'original_link': old, 'link': new})
        elif path.is_file() and '/.bin/' in ('/' + relative):
            original = (source / relative).read_bytes()
            updated = original.replace(str(source).encode(), str(runtime).encode())
            assert path.read_bytes() in ([updated] if existing else [original, updated]), ('unexpected private shim', relative)
            if original != updated:
                write(out / 'runtime-original-shims' / sha(original), original)
                if path.read_bytes() != updated:
                    path.write_bytes(updated)
                relocated.append({'path': relative, 'original_sha256': sha(original), 'sha256': sha(updated)})
    for path in sorted(runtime.rglob('*')):
        relative = str(path.relative_to(runtime))
        original = source / relative
        if path.is_symlink():
            resolved = path.resolve(strict=True)
            assert resolved.is_relative_to(runtime) or resolved.is_relative_to(worker / 'packages/protocol'), ('external dependency link', path, resolved)
            links.append({'path': relative, 'target': os.readlink(path), 'realpath': str(resolved)})
        elif path.is_file():
            assert original.is_file() and original.stat().st_ino != path.stat().st_ino, ('hardlink is not private', relative)
            actual = sha(path.read_bytes())
            expected = frozen['files'].get(relative, post['runtimeMetadataAfter'].get(relative, extra_metadata.get(relative)))
            assert expected is not None, ('unlisted original runtime file', relative)
            moved = next((item for item in relocated if item['path'] == relative and 'sha256' in item), None)
            assert actual == (moved['sha256'] if moved else expected), ('private copy differs', relative)
            files[relative] = {'sha256': actual, 'mode': stat.S_IMODE(path.stat().st_mode)}
    verify_source()
    for name in roots:
        link = worker / name
        assert not link.exists()
        link.parent.mkdir(parents=True, exist_ok=True)
        link.symlink_to(runtime / name, target_is_directory=True)
    # Keep the parent node_modules an ignored real directory; only forward Prettier for the
    # archive-only hook. A directory symlink at this name would not match node_modules/ ignore.
    modules = tree / 'node_modules'
    assert not modules.exists() and not modules.is_symlink(), ('preserve existing local dependency path', modules)
    modules.mkdir()
    (modules / 'prettier').symlink_to(runtime / 'node_modules/prettier', target_is_directory=True)
    link = tree / 'apps/desktop/sidecars/node'
    assert not link.exists() and not link.is_symlink(), ('preserve existing sidecar path', link)
    link.parent.mkdir(parents=True, exist_ok=True)
    link.symlink_to(runtime / 'apps/desktop/sidecars/node', target_is_directory=True)
    node = runtime / 'apps/desktop/sidecars/node/bin/node'
    assert sha(node.read_bytes()) == frozen['nodeSha256']
    for package in ['pi-ai', 'pi-coding-agent']:
        assert json.loads((runtime / ('packages/gateway/node_modules/@earendil-works/' + package + '/package.json')).read_text())['version'] == '1.4.0'
    return {'root': str(runtime), 'state': 'PRIVATE_APFS_CLONE_STATIC_ONLY', 'files': files, 'links': links,
        'roots': roots, 'relocations': relocated, 'source_root': str(source),
        'full_binding_path': str(binding_path), 'full_binding_sha256': BOUND_SHA,
        'post_audit_path': str(post_path), 'post_audit_sha256': POST_SHA,
        'source_files_verified_before_and_after': len(frozen['files']),
        'source_links_verified_before_and_after': len(frozen['links']),
        'source_raw_links_bound': source_raw_links,
        'extra_task_state_metadata_bound_before_and_after': extra_metadata,
        'reuse_existing_private_clone_without_copy': existing,
        'node_version_from_frozen_manifest': frozen['nodeVersion'], 'node_sha256': frozen['nodeSha256'],
        'pi_version': '1.4.0', 'installed_lock_sha256': files['node_modules/.pnpm/lock.yaml']['sha256'],
        'source_lock_sha256': sha(git(tree, 'show', pin + ':pnpm-lock.yaml')),
        'lock_note': 'Copied verified installed pnpm closure; preserves its installed lock bytes. No pnpm install or current-lock fresh-install claim.',
        'runtime_authorized': False}


def points(worker, out):
    rows = []
    definitions = [
        ('a66', RUN, 'authorize_tool', b'let run_id = &key.0;', b'0', b'1', 66, 'approved-run'),
        ('a79', RUN, 'execution_basis', b'.filter(|tool| tool.check != ToolCheck::Matches)', b'!=', b'==', 79, 'missing-node'),
        ('p01', SUP, 'probe', b'l.set_nonblocking(true)', b'true', b'false', 1, None),
    ]
    for point_id, name, form, anchor, token, replacement, ordinal, case in definitions:
        raw = (worker / name).read_bytes()
        start, end = function(raw, form)
        body = raw[start:end]
        assert body.count(anchor) == 1
        offset = start + body.index(anchor) + anchor.index(token)
        mutated = raw[:offset] + replacement + raw[offset + len(token):]
        patch = ''.join(difflib.unified_diff(raw.decode().splitlines(True), mutated.decode().splitlines(True), fromfile='a/' + name, tofile='b/' + name))
        write(out / 'mutants' / (point_id + '.diff'), patch.encode())
        row = {'id': point_id, 'ticket': '55', 'legacy_ordinal': ordinal, 'file': name, 'form': form,
            'line': raw[:offset].count(b'\n') + 1, 'byte_start': offset, 'byte_end': offset + len(token),
            'original': token.decode(), 'replacement': replacement.decode(), 'file_sha256': sha(raw),
            'mutant_file_sha256': sha(mutated), 'function_sha256': sha(body), 'patch_sha256': sha(patch.encode()),
            'case': case, 'fqn': CASES[case]['fqn'] if case else None,
            'failure_contains': CASES[case]['diagnostic'] if case else None,
            'status': 'STATIC_CANDIDATE_NOT_RUN' if case else 'NOT_VALIDLY_MEASURED_DESIGN_ONLY',
            'baseline': 'NOT_RUN', 'mutant': 'NOT_RUN', 'runtime_authorized': False}
        rows.append(row)
    dump(out / 'source-map.json', {'rows': rows, 'ready_candidate_points': ['a66', 'a79'], 'unmeasured': ['p01']})
    return rows


def main():
    parser = argparse.ArgumentParser()
    for key in ['tree', 'out', 'worker', 'runtime', 'runtime_source', 'runtime_binding', 'runtime_post_audit']:
        parser.add_argument('--' + key.replace('_', '-'), type=Path, required=True)
    parser.add_argument('--pin', required=True)
    parser.add_argument('--resume-source-bound', type=Path)
    options = parser.parse_args()
    tree = options.tree.resolve()
    out, worker, runtime = options.out.resolve(), options.worker.resolve(), options.runtime.resolve()
    assert worker.is_relative_to(tree / '.metrics') and runtime.is_relative_to(tree / '.metrics')
    assert not out.exists(), 'new output directory only'
    resume = options.resume_source_bound.resolve() if options.resume_source_bound else None
    if resume:
        assert worker.is_dir() and runtime.is_dir() and (resume / 'source-manifest.json').is_file()
    else:
        assert not worker.exists() and not runtime.exists(), 'new worker/runtime directories only'
    assert git(tree, 'rev-parse', options.pin).decode().strip() == options.pin
    out.mkdir(parents=True)
    if resume:
        source = json.loads((resume / 'source-manifest.json').read_text())
        assert source['pin'] == options.pin and source['worker'] == str(worker)
        assert (worker / MODULE).read_bytes() == (HERE / 'measurement55.rs').read_bytes()
        for name, expected in source['after'].items():
            path = worker / name
            assert not path.is_symlink() and sha(path.read_bytes()) == expected['sha256']
            assert stat.S_IMODE(path.stat().st_mode) == expected['mode']
        for name in ['source-manifest.json', 'source-map.json', 'fixture.diff']:
            shutil.copyfile(resume / name, out / name)
        for name in ['sources', 'mutants']:
            shutil.copytree(resume / name, out / name)
        before, after, changed = source['before'], source['after'], source['changed_files']
        rows = json.loads((out / 'source-map.json').read_text())['rows']
        dump(out / 'resume-provenance.json', {'source_bound': str(resume), 'worker': str(worker), 'runtime': str(runtime),
            'source_originals_preserved': True, 'new_runtime_clone': False,
            'note': 'Complete the one already-created private APFS clone after recording omitted pnpm task-state metadata; no old source bytes or old output files overwritten.'})
    else:
        worker.mkdir(parents=True)
        before = source_copy(tree, options.pin, worker)
        fixture(worker)
        after = {}
        for name in sorted(set(before) | {MODULE}):
            path = worker / name
            after[name] = {'sha256': sha(path.read_bytes()), 'mode': stat.S_IMODE(path.stat().st_mode)}
        changed = [name for name in after if name not in before or after[name]['sha256'] != before[name]['sha256']]
        diff = ''
        for name in changed:
            old = git(tree, 'show', options.pin + ':' + name) if name in before else b''
            new = (worker / name).read_bytes()
            if name in before: write(out / 'sources/before' / name, old)
            write(out / 'sources/after' / name, new)
            diff += ''.join(difflib.unified_diff(old.decode().splitlines(True), new.decode().splitlines(True), fromfile='a/' + name if name in before else '/dev/null', tofile='b/' + name))
        write(out / 'fixture.diff', diff.encode())
        rows = points(worker, out)
        source = {'pin': options.pin, 'worker': str(worker), 'before': before, 'after': after,
            'changed_files': changed, 'target_files': [RUN, SUP], 'variants': {
                'baseline': {RUN: after[RUN]['sha256'], SUP: after[SUP]['sha256']},
                **{row['id']: {RUN: row['mutant_file_sha256'] if row['file'] == RUN else after[RUN]['sha256'],
                               SUP: row['mutant_file_sha256'] if row['file'] == SUP else after[SUP]['sha256']}
                   for row in rows if row['case']}}}
        dump(out / 'source-manifest.json', source)
    frozen = runtime_clone(tree, options.pin, worker, runtime, out, options.runtime_source.resolve(),
        options.runtime_binding.resolve(), options.runtime_post_audit.resolve(), existing=bool(resume))
    dump(out / 'runtime-manifest.json', frozen)
    short = Path(tempfile.mkdtemp(prefix='d55m-', dir='/private/tmp')).resolve()
    short.chmod(0o700); info = short.lstat()
    short_identity = {'path': str(short), 'device': info.st_dev, 'inode': info.st_ino, 'uid': info.st_uid,
        'gid': info.st_gid, 'mode': stat.S_IMODE(info.st_mode), 'realpath': str(short.resolve()),
        'longest_control_socket_candidate_bytes': len(str(short / ('.tmp' + 'x'*8) / 'run/supervisor.sock').encode())}
    dump(out / 'short-tmp-identity.json', short_identity)
    tools = {}
    for tool in ['cargo', 'rustc', 'python3']:
        invocation = shutil.which(tool)
        assert invocation, ('missing local tool path', tool)
        real = Path(invocation).resolve(strict=True)
        tools[tool] = {'invocation': invocation, 'realpath': str(real), 'sha256': sha(real.read_bytes()),
            'version_executed': False, 'identity_limit': 'proxy/file identity only; actual compiler/toolchain version is deferred to the authorized Rust window'}
    tools['python_parser'] = {'invocation': PYTHON, 'realpath': str(Path(PYTHON).resolve(strict=True)),
        'sha256': sha(Path(PYTHON).resolve(strict=True).read_bytes()), 'version_executed': False}
    tools['node'] = {'invocation': str(runtime / 'apps/desktop/sidecars/node/bin/node'),
        'sha256': frozen['node_sha256'], 'frozen_version': frozen['node_version_from_frozen_manifest'], 'version_executed': False}
    dump(out / 'tool-manifest.json', tools)
    environment = {'TMPDIR': str(short), 'CARGO_TARGET_DIR': TARGET, 'CARGO_BUILD_JOBS': '2',
        'CARGO_INCREMENTAL': '0', 'CARGO_NET_OFFLINE': 'true', 'RUST_BACKTRACE': '0',
        'PATH': str(runtime / 'apps/desktop/sidecars/node/bin') + ':/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin:/Users/nineofour/.cargo/bin'}
    dump(out / 'environment.json', environment)
    binding = {'source_pin': options.pin, 'receipt_head': None, 'worker': str(worker), 'bound': str(out),
        'runtime': str(runtime), 'target_dir': TARGET, 'short_tmp': str(short),
        'source_manifest_sha256': sha((out / 'source-manifest.json').read_bytes()),
        'runtime_manifest_sha256': sha((out / 'runtime-manifest.json').read_bytes()),
        'tool_manifest_sha256': sha((out / 'tool-manifest.json').read_bytes()),
        'source_map_sha256': sha((out / 'source-map.json').read_bytes()),
        'environment_sha256': sha((out / 'environment.json').read_bytes()),
        'fixture_sha256': sha((out / 'fixture.diff').read_bytes()),
        'exact_fqns': {case: info['fqn'] for case, info in CASES.items()},
        'runtime_authorized': False, 'sole_rust_lease': None, 'compiler_cache_preflight': None,
        'cache_note': 'Shared target string only. Last owner 56 on 017b; before any execution root must bind current cache provenance, preserve binary/dep-info/compiler fingerprints, invalidate only necessary desktop test fingerprint, and let normal Cargo rebuild this worker. No target clean.',
        'shared_target_accessed_during_preparation': False}
    binding['runner_files'] = {name: sha((HERE / name).read_bytes()) for name in ['command.py', 'variant.py', 'audit.py']}
    dump(out / 'binding.pre-commit.json', binding)
    meta = worker / '.measurement55'; meta.mkdir()
    for name in ['source-manifest.json', 'runtime-manifest.json', 'tool-manifest.json', 'environment.json', 'short-tmp-identity.json', 'source-map.json']:
        shutil.copyfile(out / name, meta / name)
    dump(meta / 'binding.json', binding)
    for name in ['command.py', 'variant.py', 'audit.py']:
        shutil.copyfile(HERE / name, meta / name)
    commands, comparisons = [], []
    for case, info in CASES.items():
        case_root = out / 'runs' / case
        case_root.mkdir(parents=True)
        for stage in ['baseline', info['point'], 'restored-' + info['point']]:
            variant = info['point'] if stage == info['point'] else 'baseline'
            argv = [PYTHON, '-B', str(meta / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop',
                '--message-format=json', info['fqn'], '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
            plan = {'argv': argv, 'parser': 'cargo', 'phase': 'mutant' if variant != 'baseline' else 'green',
                'expectedTests': [info['fqn']], 'inputs': sorted([*after, *['.measurement55/' + name for name in ['command.py', 'variant.py', 'audit.py', 'binding.json', 'source-map.json', 'source-manifest.json', 'runtime-manifest.json', 'tool-manifest.json', 'environment.json', 'short-tmp-identity.json']]]),
                'timeoutMs': 900000,
                'environment': 'macOS arm64, synthetic account-home/Keychains/data/Workspace/toolchain, real fixed Node26.13 Pi1.4; local fake HTTPS uses in-memory CA and child-only trust. Private runtime and shortTMP. Only finite approved outside-write or BeforeDecision missing synthetic Node. jobs2 threads1 incremental0. Source/runtime/sole Rust lease must be authorized by root. Timeout/signal/compile/fixture error is INVALID, not K.'}
            plan_path = out / 'plans' / case / (stage + '.json'); dump(plan_path, plan)
            output = case_root / (stage + '-1')
            commands.append({'case': case, 'stage': stage, 'variant': variant, 'cwd': str(worker),
                'plan': str(plan_path), 'output': str(output),
                'command': [str(runtime / 'apps/desktop/sidecars/node/bin/node'), str(worker / 'scripts/agent-checks/evidence.mjs'), 'run', str(plan_path), str(output)],
                'audit': [PYTHON, '-B', str(meta / 'audit.py'), str(out), case, str(output / 'receipt.json'), variant, str(case_root / (stage + '.audit.json'))]})
            if stage == info['point']:
                commands[-1]['apply_single_point'] = [PYTHON, '-B', str(meta / 'variant.py'), str(out), 'apply', info['point']]
            elif stage.startswith('restored-'):
                commands[-1]['restore_exact_bytes'] = [PYTHON, '-B', str(meta / 'variant.py'), str(out), 'restore', info['point']]
        comparison = {'baseline': str(case_root / 'baseline-1/receipt.json'), 'mutant': str(case_root / (info['point'] + '-1/receipt.json')),
            'changedInputs': [RUN], 'failureContains': [info['diagnostic']]}
        comparison_path = out / 'comparisons' / (info['point'] + '.json')
        dump(comparison_path, comparison)
        comparisons.append({'case': case, 'point': info['point'], 'cwd': str(worker),
            'command': [str(runtime / 'apps/desktop/sidecars/node/bin/node'), str(worker / 'scripts/agent-checks/evidence.mjs'),
                'compare', str(comparison_path), str(case_root / (info['point'] + '.comparison.json'))],
            'preconditions': ['baseline PASS plus resource/artifact audit', 'single-point normal resource/artifact audit',
                'exact bytes restored, same-case restored PASS plus audit', 'root review of same-target business failure']})
    dump(out / 'commands.json', {'automatic_queue': False, 'runtime_authorized': False, 'checks': commands, 'comparisons': comparisons,
        'order': 'For each case: new baseline PASS and resource/artifact audit -> apply exact single point -> mutant and audit -> restore recorded bytes and touch -> restored same-case PASS and audit -> project compare and root failure-cause review. Stop the case at baseline failure or INVALID; preserve every attempt. No p01 execution plan.'})
    dump(out / 'static-preparation.json', {'source_pin': options.pin, 'state': 'STATIC_SOURCE_RUNTIME_PLANS_PREPARED',
        'worker_files': len(after), 'fixture_changed_files': changed, 'candidate_points': ['a66', 'a79'], 'unmeasured': ['p01'],
        'cargo_rustc_rustfmt_fixture_run': False, 'runtime_authorized': False, 'shared_target_accessed': False,
        'private_runtime_files': len(frozen['files']), 'private_runtime_links': len(frozen['links']),
        'free_bytes_after_preparation': shutil.disk_usage(tree).free})
    print(json.dumps({'out': str(out), 'worker': str(worker), 'runtime': str(runtime), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
