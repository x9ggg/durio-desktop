"""Execute one explicitly selected plan. No queue, mutation, cleanup or implicit authorization."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys


def main():
    args = argparse.ArgumentParser()
    args.add_argument('plan', type=Path)
    args.add_argument('new_output', type=Path)
    args.add_argument('--baseline', type=Path)
    args.add_argument('--baseline-audit', type=Path)
    args.add_argument('--regression-receipt', type=Path)
    args.add_argument('--regression-audit', type=Path)
    options = args.parse_args()
    meta = Path(__file__).resolve().parent
    binding = json.loads((meta / 'binding.json').read_text())
    if binding.get('runtime_authorized') is not True or binding.get('worker_head') is None:
        print('REFUSED: preparation is not root runtime authorization')
        return 125
    assert not options.new_output.exists(), 'never overwrite an old measurement'
    plan = json.loads(options.plan.read_text())
    [fqn] = plan['expectedTests']
    assert fqn in binding['exact_fqn_allowlist']
    assert plan['argv'] == [sys.executable, str(meta / 'command.py'), 'cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--message-format=json', fqn, '--', '--exact', '--color', 'never', '--test-threads=1', '--show-output']
    case = binding['case_for_fqn'][fqn]
    if options.plan.stem != 'baseline' or case in ['F2-choice', 'F2-record-failure']:
        specification = importlib.util.spec_from_file_location('measurement_61_audit', meta / 'audit.py')
        audit = importlib.util.module_from_spec(specification)
        specification.loader.exec_module(audit)
        if case in ['F2-choice', 'F2-record-failure']:
            assert options.regression_receipt and options.regression_audit, 'F2 first requires the independent gate terminal regression to pass; retain a valid RED and hand off a product fix'
            audit.bind(meta / 'binding.json', binding['regression_fqn'])
            gate = audit.verify_saved_baseline(options.regression_receipt, options.regression_audit)
            assert gate['source_pin'] == binding['static_source_pin'] and gate['exact_fqn'] == binding['regression_fqn']
    if options.plan.stem != 'baseline':
        assert options.baseline and options.baseline_audit, 'a fresh exact baseline and archived artifact/resource audit are required'
        audit.bind(meta / 'binding.json', fqn)
        saved = audit.verify_saved_baseline(options.baseline, options.baseline_audit)
        assert saved['source_pin'] == binding['static_source_pin'] and saved['exact_fqn'] == fqn
    environment = {**os.environ, **json.loads((meta / 'environment.json').read_text())}
    node = Path(binding['runtime_root']) / 'apps/desktop/sidecars/node/bin/node'
    command = [str(node), str(Path(binding['worker_path']) / 'scripts/agent-checks/evidence.mjs'), 'run', str(options.plan.resolve()), str(options.new_output.resolve())]
    return subprocess.run(command, cwd=binding['worker_path'], env=environment).returncode


if __name__ == '__main__':
    raise SystemExit(main())
