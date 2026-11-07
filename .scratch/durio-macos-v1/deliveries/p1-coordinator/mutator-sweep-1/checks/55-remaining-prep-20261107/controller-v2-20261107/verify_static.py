"""Static controller/metadata audit plus the false-authorization refusal; no process probes."""
import ast
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    bound, report = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    assert not report.exists()
    here = Path(__file__).resolve().parent
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    meta = Path(binding['worker']) / '.measurement55'
    actual = json.loads((meta / 'binding.json').read_text())
    assert actual['controller_version'] == 2 and actual['runtime_authorized'] is False
    assert actual['sole_rust_lease'] is None and actual['compiler_cache_preflight'] is None
    authorization = json.loads(Path(actual['root_authorization_path']).read_text())
    assert authorization['runtime_authorized'] is False and authorization['exclusive_target_window'] is False
    assert not authorization['authorized_fqns'] and not authorization['authorized_variants']
    trees = {}
    for name in ['command.py', 'audit.py', 'prepare_controller.py', 'verify_static.py']:
        trees[name] = ast.parse((here / name).read_text(), filename=name)
    command = trees['command.py']
    def attribute(call):
        if isinstance(call.func, ast.Attribute) and isinstance(call.func.value, ast.Name):
            return call.func.value.id + '.' + call.func.attr
        return None
    calls = [node for node in ast.walk(command) if isinstance(node, ast.Call)]
    assert not any(attribute(call) in ['os.execvpe', 'os.killpg'] for call in calls)
    kills = [call for call in calls if attribute(call) == 'os.kill']
    assert len(kills) == 1 and isinstance(kills[0].args[1], ast.Attribute) and kills[0].args[1].attr == 'SIGTERM'
    assert not any(isinstance(node, ast.Attribute) and node.attr in ['SIGKILL', 'killpg', 'terminate', 'kill'] for node in ast.walk(command) if node is not kills[0].func)
    assert len([call for call in calls if attribute(call) == 'subprocess.Popen']) == 1
    assert not any(any(keyword.arg in ['start_new_session', 'process_group'] for keyword in call.keywords)
        for call in calls if attribute(call) == 'subprocess.Popen')
    spec = importlib.util.spec_from_file_location('measurement55_controller_v2', meta / 'command.py')
    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
    assert module.LIMIT_SECONDS == 900 and module.verify_static(actual)[0] == 'baseline'
    provenance = json.loads((here / 'provenance.json').read_text())
    for name, item in provenance['saved_metadata'].items():
        assert sha(here / 'previous-ignored-metadata' / name) == item['sha256']
    old = json.loads((here.parent / 'artifact-manifest.json').read_text())
    for name, item in old['files'].items():
        assert sha(here.parent / name) == item['sha256']
    commands = json.loads((bound / 'commands.json').read_text())
    assert len(commands['checks']) == 6 and len(commands['comparisons']) == 2 and commands['automatic_queue'] is False
    for entry in commands['checks']:
        plan = json.loads(Path(entry['plan']).read_text())
        assert plan['timeoutMs'] == 2147483647
        assert '.measurement55/runtime-authorization.json' in plan['inputs']
        assert plan['argv'][:3] == [binding['runner_python'], '-B', str(meta / 'command.py')]
        assert len(plan['expectedTests']) == 1 and plan['expectedTests'][0] in binding['exact_fqns'].values()
        assert not Path(entry['output']).exists()
        for name in plan['inputs']:
            assert (Path(binding['worker']) / name).is_file(), name
    refused = subprocess.run([binding['runner_python'], '-B', str(meta / 'command.py')],
        cwd=binding['worker'], capture_output=True, text=True)
    assert refused.returncode == 125
    event = json.loads(refused.stdout)
    assert event['measurement55_controller'] == 'execution_refused'
    result = {'state': 'STATIC_CONTROLLER_V2_PASS_NOT_RUNTIME_EVIDENCE', 'bound': str(bound),
        'controller_ast_parsed': True, 'no_execvpe_or_group_signal_or_sigkill': True,
        'only_signal_send_ast': 'os.kill(captured_positive_pid, signal.SIGTERM), guarded by fresh start/parent-chain/cwd',
        'outer_evidence_timeout_ms': 2147483647, 'inner_popen_poll_seconds': 900,
        'default_refusal_exit': refused.returncode, 'default_refusal_stdout': refused.stdout,
        'old_archive_and_metadata_bytes_preserved': True, 'source_runtime_tool_short_tmp_hashes_unchanged': True,
        'plans': 6, 'comparisons': 2, 'no_process_tracking_or_signal_path_executed': True,
        'rust_typechecked': False, 'cargo_rustc_rustfmt_fixture_run': False, 'shared_target_accessed': False,
        'runtime_authorized': False}
    with report.open('x') as stream:
        stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps({'state': result['state'], 'report': str(report), 'runtime_authorized': False}))


if __name__ == '__main__':
    main()
