"""Run one explicit exact-FQN plan only after a separate root lease; no queue or cleanup."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import stat
import subprocess
import sys


def main():
    script = Path(__file__).absolute()
    assert str(script) == sys.argv[0] and script.resolve(strict=True) == script
    assert stat.S_ISREG(script.lstat().st_mode)
    meta = script.parent
    binding = json.loads((meta / 'binding.json').read_text())
    if binding.get('runtime_authorized') is not True or binding.get('worker_head') is None:
        print('REFUSED: static binding is not root runtime authorization')
        return 125
    args = argparse.ArgumentParser()
    args.add_argument('plan', type=Path)
    args.add_argument('new_output', type=Path)
    args.add_argument('--baseline', type=Path)
    args.add_argument('--baseline-audit', type=Path)
    options = args.parse_args()
    assert not options.new_output.exists(), 'preserve all previous outputs'
    plan = json.loads(options.plan.read_text())
    [fqn] = plan['expectedTests']
    assert fqn in binding['exact_fqn_allowlist']
    assert plan['timeoutMs'] == 2147483647
    assert plan['argv'] == [sys.executable, str(meta / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--message-format=json', fqn, '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    if options.plan.stem != 'baseline':
        assert options.baseline and options.baseline_audit
        spec = importlib.util.spec_from_file_location('measurement_61_audit', meta / 'audit.py')
        audit = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(audit)
        audit.bind(meta / 'binding.json', fqn)
        saved = audit.verify_saved_baseline(options.baseline, options.baseline_audit)
        assert saved['source_pin'] == binding['static_source_pin'] and saved['exact_fqn'] == fqn
        previous = json.loads(options.baseline.read_text())['plan']
        assert {k:v for k,v in previous.items() if k != 'phase'} == {k:v for k,v in plan.items() if k != 'phase'}
    environment = {**os.environ, **json.loads((meta / 'environment.json').read_text())}
    environment.pop('NODE_TEST_CONTEXT', None)
    environment['DURIO_MEASUREMENT_EVIDENCE_OUTPUT'] = str(options.new_output.resolve())
    node = Path(binding['runtime_root']) / 'apps/desktop/sidecars/node/bin/node'
    command = [str(node), str(Path(binding['worker_path']) / 'scripts/agent-checks/evidence.mjs'), 'run', str(options.plan.resolve()), str(options.new_output.resolve())]
    return subprocess.run(command, cwd=binding['worker_path'], env=environment).returncode


if __name__ == '__main__':
    raise SystemExit(main())
