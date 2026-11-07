"""Finite static checks only: no compiler/native parser/fixture/guard/ps/target scan."""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import tempfile


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    args = argparse.ArgumentParser()
    args.add_argument('bound', type=Path)
    args.add_argument('new_report', type=Path)
    options = args.parse_args()
    bound = options.bound.resolve()
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker_path']); meta = worker / '.measurement-61'
    source = json.loads((bound / 'source-manifest.json').read_text())
    runtime = json.loads((bound / 'runtime-manifest.json').read_text())
    assert binding['runtime_authorized'] is False
    assert json.loads((meta / 'binding.json').read_text())['runtime_authorized'] is False
    assert json.loads((meta / 'root-authorization.json').read_text())['exclusive_target_window'] is False
    for name in ['source','runtime','tool']:
        assert sha(bound / (name+'-manifest.json')) == binding[name+'_manifest_sha256']
        assert (bound / (name+'-manifest.json')).read_bytes() == (meta / (name+'-manifest.json')).read_bytes()
    assert sha(bound / 'fixture.diff') == binding['fixture_sha256']
    for name, expected in source['after'].items():
        path = worker / name
        assert not path.is_symlink() and sha(path) == expected['sha256'], name
        assert stat.S_IMODE(path.stat().st_mode) == expected['mode'], name
    assert sha(Path(runtime['base_manifest_path'])) == runtime['base_manifest_sha256']
    for item in runtime['new_worker_links']:
        path = Path(item['link'])
        assert path.is_symlink() and os.readlink(path) == item['target']
        assert str(path.resolve(strict=True)) == item['realpath']
    for name, expected in runtime['external_source_files'].items():
        assert sha(Path(name)) == expected
    for path in [*Path(__file__).parent.glob('*.py'), *meta.glob('*.py')]:
        ast.parse(path.read_text())
    for name, expected in binding['runner_files'].items():
        path = meta / name
        assert stat.S_ISREG(path.lstat().st_mode) and path.resolve(strict=True) == path
        assert sha(path) == expected
    rows = json.loads((bound / 'source-map.json').read_text())['rows']
    assert len(rows) == 20 and len({row['ledger_id'] for row in rows}) == 20
    active = [row for row in rows if row['ledger_id'] != 'r29']
    retired = next(row for row in rows if row['ledger_id'] == 'r29')
    assert retired['state'] == 'RETIRED_NOT_K' and not (bound / 'mutants/r29.diff').exists()
    checks = []
    for row in active:
        path = worker / row['file']; raw = path.read_bytes(); low, high = row['byte_range']
        assert raw[low:high] == row['original_token'].encode()
        changed = raw[:low]+row['replacement_token'].encode()+raw[high:]
        assert hashlib.sha256(changed).hexdigest() == row['mutant_file_sha256']
        patch = bound / 'mutants' / (row['ledger_id']+'.diff'); assert sha(patch) == row['diff_sha256']
        result = subprocess.run(['git','apply','--check','--unsafe-paths',str(patch)], cwd=worker,
            env={**os.environ,'GIT_CEILING_DIRECTORIES':str(worker.parent)}, capture_output=True)
        assert result.returncode == 0, (row['ledger_id'],result.stderr)
        with tempfile.TemporaryDirectory(prefix='source-reverse-',dir=bound) as temp:
            reverse = Path(temp); target = reverse / row['file']; target.parent.mkdir(parents=True); target.write_bytes(changed)
            result = subprocess.run(['git','apply','--check','--reverse','--unsafe-paths',str(patch)],cwd=reverse,
                env={**os.environ,'GIT_CEILING_DIRECTORIES':str(reverse.parent)},capture_output=True)
            assert result.returncode == 0, (row['ledger_id'],result.stderr)
        checks.append(row['ledger_id'])
    plans = list((bound / 'plans').rglob('*.json')); by_fqn = {}
    assert len(plans) == 49
    for path in plans:
        plan = json.loads(path.read_text()); [fqn] = plan['expectedTests']
        assert fqn in binding['exact_fqn_allowlist'] and plan['timeoutMs'] == 2147483647
        script = Path(plan['argv'][1]); assert script.resolve(strict=True) == script and stat.S_ISREG(script.lstat().st_mode)
        assert '.measurement-61/root-authorization.json' in plan['inputs']
        signature = {k:v for k,v in plan.items() if k != 'phase'}
        if fqn in by_fqn: assert by_fqn[fqn] == signature
        by_fqn[fqn] = signature
    assert len(by_fqn) == 11
    fx = (worker / 'apps/desktop/src-tauri/src/run_manager/tests.rs').read_text()
    resources = (worker / 'apps/desktop/src-tauri/src/run_manager/tests/measurement_file_resources.rs').read_text()
    supervisor = (worker / 'apps/desktop/src-tauri/src/supervisor.rs').read_bytes()
    assert 'impl Drop for Fx' in fx and 'fx.extra_cleanup = false;' in resources
    assert '.test_processes()' in resources and 'measurement_processes' not in supervisor.decode()
    assert hashlib.sha256(supervisor).hexdigest() == source['before']['apps/desktop/src-tauri/src/supervisor.rs']['sha256']
    helper_paths = ['measurement_file_remaining.rs','measurement_file_extension.rs','measurement_file_controls.rs']
    helpers = '\n'.join((worker / 'apps/desktop/src-tauri/src/run_manager/tests' / n).read_text() for n in helper_paths)
    assert '.receive_tool(' not in helpers and 'INSERT INTO tool_call' not in helpers and 'gate.tools' not in helpers
    command = (meta / 'command.py').read_text()
    assert 'def fresh_chain(' in command and 'LIMIT_SECONDS = 900' in command
    assert 'if timed_out or interrupted:' in command and 'os.kill(prior[\'pid\'], signal.SIGTERM)' in command
    assert 'os.killpg(' not in command and 'signal.SIGKILL' not in command
    short = json.loads((bound / 'short-tmp-identity.json').read_text()); path=Path(short['actual_path']); current=path.lstat()
    assert (current.st_dev,current.st_ino,current.st_uid,current.st_gid,stat.S_IMODE(current.st_mode)) == (short['device'],short['inode'],short['owner_uid'],short['owner_gid'],0o700)
    report={'state':'STATIC_PASS_NOT_COMPILED_OR_RUN','source_pin':binding['static_source_pin'],
        'source_files_verified':len(source['after']),'active_points':19,'retired_not_k':['r29'],
        'single_point_forward_reverse_patch_checks':checks,'same_parameter_plans':49,'exact_fqns':11,
        'runtime_reused_by_manifest_reference':True,'fresh_full_runtime_scan':False,'runtime_tree_copied':False,
        'original_runtime_manifest_sha_verified':runtime['base_manifest_sha256'],
        'limited_protocol_files_verified':len(runtime['external_source_files']),
        'new_worker_links_verified':len(runtime['new_worker_links']),
        'regular_canonical_runner_paths_verified':True,'native_test_processes_reused':True,
        'global_fx_drop_preserved_local_extra_cleanup_false':True,
        'no_rust_native_parser_fixture_guard_ps_or_shared_target_access':True,'runtime_authorized':False}
    with options.new_report.open('x') as stream: stream.write(json.dumps(report,ensure_ascii=False,indent=2)+'\n')
    print(json.dumps(report,ensure_ascii=False))


if __name__ == '__main__':
    main()
