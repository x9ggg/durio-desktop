"""Source-only preparation for product01b4ce0d. No Rust/native parser/fixture/cache access.

Reuse the frozen private dependency manifest and closure without copying or rewriting it.
All new paths must be absent. Actual compiler identity/fresh closure verification wait for
an explicitly granted exclusive Rust window. The resulting runtime gate is false.
"""
import argparse
import ast
import difflib
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile
from remap_minimal import map_points

TEMPLATES = Path(__file__).resolve().parent
TARGET = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target'
PYTHON = str(Path('/Users/nineofour/.local/share/uv/tools/mutator/bin/python').resolve(strict=True))
RM = 'apps/desktop/src-tauri/src/run_manager.rs'
FILES = 'apps/desktop/src-tauri/src/run_manager/files.rs'
PAUSE = 'apps/desktop/src-tauri/src/run_manager/pause.rs'
TESTS = 'apps/desktop/src-tauri/src/run_manager/tests.rs'
CASES = json.loads((TEMPLATES / 'cases.template.json').read_text())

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


def reuse_runtime(worker, base_manifest, out, source):
    raw = base_manifest.read_bytes()
    inherited = json.loads(raw)
    runtime = Path(inherited['frozen_root'])
    old_source_path = base_manifest.parent / 'source-manifest.json'
    old_source = json.loads(old_source_path.read_text())
    old_worker = Path(old_source['worker_path'])
    external = {}
    # Only the known protocol resolution subtree is read. No 22k closure rescan here.
    for name, expected in old_source['after'].items():
        if name.startswith('packages/protocol/'):
            assert source['after'][name]['sha256'] == expected['sha256'], ('protocol drift', name)
            path = old_worker / name
            assert record(path) == expected, ('frozen protocol owner drift', name)
            external[str(path)] = expected['sha256']
    links = []
    for name in ['node_modules', 'apps/desktop/sidecars/node', 'packages/gateway/node_modules']:
        dest = worker / name
        assert not dest.exists() and not dest.is_symlink()
        dest.parent.mkdir(parents=True, exist_ok=True)
        target = runtime / name
        dest.symlink_to(target, target_is_directory=True)
        links.append({'link': str(dest), 'target': str(target), 'realpath': str(dest.resolve(strict=True))})
    leaves = {}
    for name in ['apps/desktop/sidecars/node/bin/node',
                 'packages/gateway/node_modules/@earendil-works/pi-coding-agent/package.json',
                 'packages/gateway/node_modules/@earendil-works/pi-ai/package.json', 'pnpm-lock.yaml']:
        path = runtime / name
        resolved = path.resolve(strict=True)
        assert inherited['files'][str(resolved)] == sha(resolved.read_bytes()), ('selected runtime leaf drift', name)
        leaves[name] = {'realpath': str(resolved), **record(resolved)}
    result = {'state': 'REUSED_FROZEN_PRIVATE_CLOSURE_FRESH_FULL_VERIFICATION_PENDING',
        'base_manifest_path': str(base_manifest), 'base_manifest_sha256': sha(raw),
        'frozen_root': str(runtime), 'versions': inherited['versions'],
        'inherited_file_count': len(inherited['files']), 'inherited_link_count': len(inherited['links']),
        'external_source_files': external, 'new_worker_links': links,
        'selected_leaf_observations': leaves, 'protocol_owner': str(old_worker),
        'protocol_source_manifest_path': str(old_source_path), 'protocol_source_manifest_sha256': sha(old_source_path.read_bytes()),
        'runtime_installed_lock_sha256': inherited['runtime_installed_lock_sha256'],
        'current_worker_lock_sha256': source['after']['pnpm-lock.yaml']['sha256'],
        'lock_provenance_note': inherited['lock_provenance_note'],
        'old_runtime_worker_bytes_and_links_modified': False, 'runtime_tree_copied': False,
        'full_closure_fresh_verification_performed': False, 'fresh_verification_required_in_granted_window': True,
        'runtime_authorized': False, 'compiler_identity': None}
    dump(out / 'runtime-manifest.json', result)
    return result


def remap(worker, pin, out):
    data = {name: (worker / name).read_bytes() for name in [RM, FILES, PAUSE]}
    rows = map_points(data)
    ready = {point: case for case, info in CASES.items() for point in info['points']}
    variants = {'baseline': {name: sha(raw) for name, raw in data.items()}}
    for row in rows:
        row['source_pin'] = pin
        row['mapping_layer'] = 'actual-measurement-fixture-after-read-only-observers'
        if row['ledger_id'] == 'r29':
            continue
        name = row['file']; low, high = row['byte_range']
        changed = data[name][:low] + row['replacement_token'].encode() + data[name][high:]
        patch = ''.join(difflib.unified_diff(data[name].decode().splitlines(True), changed.decode().splitlines(True), fromfile='a/'+name, tofile='b/'+name))
        write(out / 'mutants' / (row['ledger_id']+'.diff'), patch)
        case = ready[row['ledger_id']]
        row.update({'case': case, 'fqn': CASES[case]['fqn'], 'diff_sha256': sha(patch.encode()),
                    'baseline': 'NOT_RUN', 'mutant': 'NOT_RUN'})
        variants[row['ledger_id']] = {**variants['baseline'], name: sha(changed)}
    dump(out / 'source-map.json', {'source_pin': pin, 'rows': rows, 'active_points': list(ready),
        'retired_not_k': ['r29'], 'shared_helper_independent_sites': 1, 'shared_helper_cumulative_scopes': 3,
        'new_results': 0, 'runtime_authorized': False})
    return rows, variants


def main():
    args = argparse.ArgumentParser()
    args.add_argument('--tree', type=Path, required=True)
    args.add_argument('--pin', required=True)
    args.add_argument('--out', type=Path, required=True)
    args.add_argument('--worker', type=Path, required=True)
    args.add_argument('--reuse-runtime-manifest', type=Path, required=True)
    options = args.parse_args()
    tree, pin, out, worker = options.tree.resolve(), options.pin, options.out.resolve(), options.worker.resolve()
    assert pin == '01b4ce0d593543a70d7c121e54b92dca05ebcc98'
    assert worker.is_relative_to(tree / 'target/mutation-workers')
    assert not out.exists() and not worker.exists(), 'new paths only'
    assert git(tree, 'diff', '--name-only', pin, 'HEAD', '--', '.', ':!.scratch') == b''
    assert git(tree, 'diff', '--name-only', '--', '.', ':!.scratch') == b''
    guard = json.loads((TEMPLATES.parent / 'post-fix61-static-map-20261107-1/rebind-plan.pending.json').read_text())
    for name, expected in guard['source_guard']['candidate_seven_files'].items():
        assert sha(git(tree, 'show', f'{pin}:{name}')) == expected['sha256'], ('final guarded source drift', name)
    out.mkdir(parents=True); worker.mkdir(parents=True)
    before = materialize(tree, pin, worker)
    apply_fixture(worker)
    new_names = ['apps/desktop/src-tauri/src/run_manager/tests/'+n for n in
        ['measurement_file_resources.rs','measurement_file_remaining.rs','measurement_file_controls.rs','measurement_file_extension.rs']]
    new_names += ['packages/gateway/src/measurementMain.ts','packages/gateway/src/measurementWire.ts']
    after, changed, diff = {}, [], ''
    for name in sorted(set(before) | set(new_names)):
        path = worker / name; data = path.read_bytes(); after[name] = record(path)
        old = git(tree, 'show', f'{pin}:{name}') if name in before else b''
        if data != old:
            changed.append(name)
            write(out / 'sources/before' / name, old); write(out / 'sources/after' / name, data)
            diff += ''.join(difflib.unified_diff(old.decode().splitlines(True), data.decode().splitlines(True), fromfile='a/'+name, tofile='b/'+name))
    write(out / 'fixture.diff', diff)
    rows, variants = remap(worker, pin, out)
    source = {'source_pin': pin, 'source_tree': git(tree, 'rev-parse', f'{pin}^{{tree}}').decode().strip(),
        'parent_head_at_preparation': git(tree, 'rev-parse', 'HEAD').decode().strip(), 'worker_path': str(worker),
        'all_non_scratch_tracked_files_copied': True, 'before': before, 'after': after,
        'target_files': [RM, FILES, PAUSE], 'variants': variants, 'fixture_sha256': sha(diff.encode()),
        'changed_files': changed, 'native_test_processes_reused': True, 'rust_typecheck_run': False}
    dump(out / 'source-manifest.json', source)
    runtime = reuse_runtime(worker, options.reuse_runtime_manifest.resolve(), out, source)
    short = Path(tempfile.mkdtemp(prefix='d61n-', dir='/private/tmp')); short.chmod(0o700); info = short.lstat()
    identity = {'actual_path': str(short), 'owner_uid': info.st_uid, 'owner_gid': info.st_gid,
        'device': info.st_dev, 'inode': info.st_ino, 'mode': stat.S_IMODE(info.st_mode),
        'created': True, 'alias_used': False, 'socket_path_template_utf8_lengths': {
            name: len(str(short / '.tmpXXXXXX/run' / name).encode()) for name in ['gateway.sock','supervisor.sock']}}
    assert max(identity['socket_path_template_utf8_lengths'].values()) < 104
    dump(out / 'short-tmp-identity.json', identity)
    environment = {'CARGO_TARGET_DIR': TARGET, 'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0',
        'TMPDIR': str(short)+'/', 'RUST_TEST_THREADS': '1', 'LC_ALL': 'C', 'TZ': 'UTC', 'RUST_BACKTRACE': '0'}
    dump(out / 'environment.json', environment)
    def tool(path):
        p = Path(path); return {'invocation': str(p), 'realpath': str(p.resolve(strict=True)), **record(p.resolve(strict=True))}
    historical_path = TEMPLATES.parent / 'runtime-window-F2-20261107-2/toolchain-identity.json'
    tools = {'state': 'STATIC_PYTHON_NODE_BOUND_ACTUAL_COMPILER_PENDING_WINDOW', 'python3': tool(PYTHON),
        'node': tool(Path(runtime['frozen_root'])/'apps/desktop/sidecars/node/bin/node'), 'cargo': None, 'rustc': None,
        'historical_compiler_path': str(historical_path), 'historical_compiler_sha256': sha(historical_path.read_bytes()),
        'historical_compiler_is_not_current_execution_identity': True}
    dump(out / 'tool-manifest.json', tools)
    dump(out / 'cases.json', CASES)
    meta = worker / '.measurement-61'
    runners = ['command.py','audit.py','execute_one.py','runtime_manifest.py']
    for name in runners:
        write(meta / name, (TEMPLATES / name).read_bytes()); ast.parse((meta / name).read_text())
    for name in ['source-manifest.json','runtime-manifest.json','short-tmp-identity.json','environment.json','cases.json','source-map.json','tool-manifest.json']:
        write(meta / name, (out / name).read_bytes())
    binding = {'runtime_authorized': False, 'rebind_required': False, 'worker_head': None,
        'static_source_pin': pin, 'worker_path': str(worker), 'receipt_git_owner': str(tree),
        'receipt_git_branch': git(tree, 'branch', '--show-current').decode().strip(),
        'target_dir': TARGET, 'target_accessed': False, 'short_tmp': str(short), 'runtime_root': runtime['frozen_root'],
        'source_manifest_sha256': sha((out/'source-manifest.json').read_bytes()),
        'runtime_manifest_sha256': sha((out/'runtime-manifest.json').read_bytes()),
        'tool_manifest_sha256': sha((out/'tool-manifest.json').read_bytes()),
        'fixture_sha256': sha(diff.encode()), 'runner_files': {name: sha((meta/name).read_bytes()) for name in runners},
        'controller_version': 2, 'outer_evidence_timeout_ms': 2147483647,
        'sole_rust_lease': None, 'compiler_cache_preflight': None, 'compiler_identity': None,
        'exact_fqn_allowlist': [c['fqn'] for c in CASES.values()],
        'case_for_fqn': {c['fqn']: name for name,c in CASES.items()},
        'case_for_point': {p:name for name,c in CASES.items() for p in c['points']},
        'expected_runs_for_fqn': {c['fqn']:c.get('expected_runs',1) for c in CASES.values()},
        'compile_only_points': ['rm56','rm57'], 'runnable_points': list(variants)[1:], 'retired_not_k': ['r29'],
        'root_authorization_path': str(meta/'root-authorization.json'),
        'gate_contract': {'root_verified_product_pin': pin, 'permanent_native_fqn':
            'run_manager::tests::files::gate_record_failures::when_the_unsaved_buffer_gate_cannot_be_recorded_the_run_stops_and_nothing_is_written',
            'separate_scope_only_not_an_extension_baseline': True},
        'remaining': ['normal archive commit and source-only seal','root exact-group sole lease',
            'fresh source/runtime/tools/env/no-injection validation','>=4GiB new build resource gate',
            'actual compiler artifact and normal finite resource audit']}
    dump(out/'binding.pre-commit.json',binding); dump(meta/'binding.json',binding)
    dump(meta/'root-authorization.json',{'runtime_authorized':False,'exclusive_target_window':False,'worker_head':None,
        'source_pin':pin,'sole_rust_lease':None,'synthetic_tls_scope_resolved':True,'authorized_variants':[],'authorized_fqns':[]})
    generate_plans(out,worker,meta,pin,after,rows,runtime)
    dump(out/'static-checks.json', {'state':'STATIC_PREPARED_NOT_COMPILED_OR_RUN','source_pin':pin,
        'source_files':len(after),'changed_files':changed,'original_rows':20,'active':19,'retired_not_k':['r29'],
        'case_groups':11,'rust_or_fixture_or_native_parser_run':False,'shared_target_accessed':False,
        'runtime_tree_copied':False,'fresh_full_runtime_scan':False,'runtime_authorized':False})
    print(json.dumps({'out':str(out),'worker':str(worker),'runtime':runtime['frozen_root'],'source_files':len(after),
        'active':19,'groups':11,'runtime_authorized':False}))


def generate_plans(out, worker, meta, pin, sources, rows, runtime):
    inputs = sorted({*['apps/desktop/src-tauri/src','apps/desktop/src','crates','packages/gateway/src','packages/protocol/src',
        'scripts/fake-upstream','scripts/agent-checks'], *[name for name in sources if name in
        ['Cargo.toml','Cargo.lock','package.json','pnpm-lock.yaml','pnpm-workspace.yaml','tsconfig.base.json',
         'packages/gateway/package.json','packages/gateway/tsconfig.json','packages/protocol/package.json'] or
        name.startswith('apps/desktop/src-tauri/') and not name.startswith('apps/desktop/src-tauri/src/')],
        *['.measurement-61/'+n for n in ['command.py','audit.py','execute_one.py','runtime_manifest.py','binding.json',
           'root-authorization.json','source-manifest.json','runtime-manifest.json','tool-manifest.json','environment.json',
           'short-tmp-identity.json','cases.json','source-map.json']]})
    commands, comparisons = [], []
    for case, info in CASES.items():
        case_root=out/'execution-root-1'/case; case_root.mkdir(parents=True)
        for stage in ['baseline', *[s for p in info['points'] for s in [p,'restored-'+p]]]:
            variant=stage if stage in info['points'] else 'baseline'
            plan={'argv':[PYTHON,str(meta/'command.py'),'cargo','test','-p','durio-desktop','--bin','durio-desktop',
                '--message-format=json',info['fqn'],'--','--exact','--color','never','--test-threads=1','--show-output'],
                'parser':'cargo','phase':'mutant' if stage in info['points'] else 'green','inputs':inputs,
                'expectedTests':[info['fqn']],'timeoutMs':2147483647,
                'environment':f'macOS arm64; product {pin}; reused private frozen Node26.13/Pi1.4 closure with historical installation-lock limitation; exact {case}; same argv/input/environment per FQN group; synthetic account home/TLS only; native TestProcesses; panic-safe FIFO/lane release then normal product stop/shutdown before PID/start read-only audit and business assertions; no extra cleanup; controller-v2 Popen900s, outer max; timeout/signal/compile/drift/resource failure INVALID; independent root sole lease and >=4GiB per new build required.'}
            path=out/'plans'/case/(stage+'.json');dump(path,plan); output=case_root/(stage+'-1')
            command=[PYTHON,'-B',str(meta/'execute_one.py'),str(path),str(output)]
            if stage!='baseline': command+=['--baseline',str(case_root/'baseline-1/receipt.json'),'--baseline-audit',str(case_root/'baseline.audit.json')]
            commands.append({'case':case,'stage':stage,'variant':variant,'fqn':info['fqn'],'plan':str(path),
                'cwd':str(worker),'command':command,'audit_command':[PYTHON,'-B',str(meta/'audit.py'),str(meta/'binding.json'),
                info['fqn'],str(output/'receipt.json'),'restored' if stage.startswith('restored-') else stage,str(case_root/(stage+'.audit.json'))],
                'restored_execution_is_conditional_fallback':stage.startswith('restored-')})
        for point in info['points']:
            if info.get('compile_only'): continue
            row=next(row for row in rows if row['ledger_id']==point); comparison=out/'comparisons'/(point+'.json')
            dump(comparison,{'baseline':str(case_root/'baseline-1/receipt.json'),'mutant':str(case_root/(point+'-1/receipt.json')),
                'changedInputs':[row['file']],'failureContains':[info['diagnostic']]})
            comparisons.append({'point':point,'case':case,'cwd':str(worker),'single_patch':str(out/'mutants'/(point+'.diff')),
                'baseline_target_sha256_after_restore':row['original_file_sha256'],
                'command':[str(Path(runtime['frozen_root'])/'apps/desktop/sidecars/node/bin/node'),
                    str(worker/'scripts/agent-checks/evidence.mjs'),'compare',str(comparison),str(case_root/(point+'.comparison.json'))],
                'preconditions':['same exact FQN valid PASS baseline and artifact/resource audit','single-point artifact/resource audit',
                    'exact restoration identity plus still-applicable deterministic PASS reference or affected restored execution',
                    'same-target business failure-cause review; no timeout/compile/resource invalid K']})
    dump(out/'commands.json',{'automatic_queue':False,'runtime_authorized':False,'commands':commands,'comparisons':comparisons,
        'first_group':'wire-first','first_step':'baseline only, after root exact-FQN sole-window authorization',
        'baseline_reuse':'one accepted PASS per identical FQN/applicability key serves the points in that group',
        'restore_reuse':'record exact restoration then reference still-applicable deterministic PASS; restored plans are conditional fallback, never fake new receipts',
        'stop':'first INVALID or baseline failure stops its group; actual failure-cause review required; old originals never overwritten'})


if __name__ == '__main__':
    main()

