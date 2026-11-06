"""只对 Review/Restore 夹具采集本次源码的 LLVM 覆盖率；不运行进程型夹具。"""
import json
import os
from pathlib import Path
import subprocess

W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
os.environ.update(CARGO_TARGET_DIR=str(W / 'target'), CARGO_INCREMENTAL='0', MS_ROOT=str(W),
                  MS_LOG=str(O / 'checks/coverage-export-supervision.jsonl'), MS_MIN_LIMIT='180', MS_LIMIT='900',
                  MS_TIMEOUT_REASON='LLVM instrumentation compilation is separately budgeted at 900s; only owned PID TERM on timeout')
safety = (O / 'scripts/safe-mutator.py').read_text().split('runner.CommandRunner.run = safe_run')[0]
exec(compile(safety, str(O / 'scripts/safe-mutator.py'), 'exec'), globals())
plan = json.loads((O / 'checks/manual-followup-2/supervision.jsonl.d/baseline.plan.json').read_text())
plan['argv'] = ['cargo', 'llvm-cov', 'report', '--lcov', '--output-path', 'target/coverage/rust/lcov.info', '-p', 'durio-desktop']
plan['parser'] = 'command'
plan['phase'] = 'check'
plan.pop('expectedTests')
Path('target/coverage/rust').mkdir(parents=True, exist_ok=True)
plan['inputs'] += [str(path) for path in Path('target/llvm-cov-target').rglob('*.profraw')]
assert any(path.endswith('.profraw') for path in plan['inputs'])
plan['environment'] += '；本次源码的 LLVM 插桩覆盖率；instrumentation 目标由 cargo-llvm-cov 使用本树 target/llvm-cov-target；独立900s编译预算'
pf = O / 'checks/coverage-export.plan.json'
pf.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + '\n')
result = safe_run(None, ['pnpm', '--silent', 'check:evidence', 'run', str(pf), str(O / 'checks/coverage-export')], W, 900)
print(result.output, flush=True)
assert json.loads((O / 'checks/coverage-export/receipt.json').read_text())['verdict'] == 'PASS'
for name, argv in [('crapper-rust-final', ['crapper', '--use-existing-coverage', 'apps/desktop/src-tauri/src/restore.rs']),
                   ('crapper-tests-final', ['crapper', '--use-existing-coverage', 'apps/desktop/src-tauri/src/restore/tests.rs']),
                   ('dryer-final', ['dryer', '--threshold', '0.8', 'apps/desktop/src-tauri/src/restore.rs', 'apps/desktop/src-tauri/src/restore/tests.rs'])]:
    r = subprocess.run(argv, capture_output=True, text=True)
    (O / 'checks' / f'{name}.txt').write_text(r.stdout + r.stderr + f'\nexit {r.returncode}\n')
    print(name, r.returncode, r.stdout[:1500], flush=True)
