"""One explicitly selected evidence run only. Root stage/window approval is mandatory.

No mutation, cleanup, authorization change, or automatic next stage is performed.
This script has not been executed during static preparation.
"""

import argparse
import json
import os
from pathlib import Path
import subprocess

from audit import ARCHIVE, WORKER, require, verify_saved_baseline


def main():
    argument = argparse.ArgumentParser()
    argument.add_argument('variant', choices=['baseline', 'r30', 'r32', 'r33', 'r34', 'restored'])
    argument.add_argument('new_output', type=Path)
    argument.add_argument('--baseline-receipt', type=Path)
    argument.add_argument('--baseline-audit', type=Path)
    args = argument.parse_args()
    binding = json.loads((WORKER / '.measurement-f1/binding.json').read_text())
    approval = json.loads(Path(binding['root_authorization_path']).read_text())
    require(binding.get('runtime_authorized') is True, 'static binding has no runtime authorization')
    require(approval.get('exclusive_target_window') is True, 'root exclusive target window is required')
    require(approval.get('worker_head') == binding['worker_head'], 'root authorization Git identity differs')
    require(approval.get('synthetic_tls_scope_resolved') is True, 'synthetic HTTPS scope is not resolved')
    source_variant = 'baseline' if args.variant == 'restored' else args.variant
    require(source_variant in approval.get('authorized_variants', []), 'requested variant is not separately authorized')
    if args.variant != 'baseline':
        require(args.baseline_receipt is not None and args.baseline_audit is not None,
            'fresh exact passing baseline receipt and complete resource/artifact audit are required')
        baseline = verify_saved_baseline(args.baseline_receipt, args.baseline_audit)
        require(baseline['receipt_git']['head'] == binding['worker_head'], 'baseline Git identity differs')
    require(args.new_output.is_absolute() and args.new_output.parent.is_dir()
        and not args.new_output.exists(), 'output must be a new absolute directory with existing parent')
    plan = ARCHIVE / (f'mutants/{args.variant}.plan.json' if args.variant.startswith('r') and args.variant != 'restored'
        else f'{args.variant}.plan.json')
    environment = {**os.environ, **json.loads((ARCHIVE / 'environment.json').read_text())}
    node = WORKER / 'apps/desktop/sidecars/node/bin/node'
    result = subprocess.run([str(node), str(WORKER / 'scripts/agent-checks/evidence.mjs'),
        'run', str(plan), str(args.new_output)], cwd=WORKER, env=environment)
    return result.returncode


if __name__ == '__main__':
    raise SystemExit(main())
