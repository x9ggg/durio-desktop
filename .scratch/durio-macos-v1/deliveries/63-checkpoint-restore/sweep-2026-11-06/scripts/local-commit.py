"""本分支本地提交；直接保存 hook 输出，不把 git commit 包装成 check:evidence。"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
for item in json.loads((O / 'checks/final-unmutated-source-3.json').read_text())['files']:
    assert hashlib.sha256((W / item['file']).read_bytes()).hexdigest() == item['sha256'], item['file']
staged = subprocess.run(['git', 'diff', '--cached', '--name-only'], capture_output=True, text=True, check=True).stdout.splitlines()
assert staged and all(file in ['apps/desktop/src-tauri/src/restore.rs', 'apps/desktop/src-tauri/src/restore/tests.rs'] or file.startswith(str(O.relative_to(W)) + '/') for file in staged)
os.environ.update(RUST_TEST_THREADS='4', CARGO_TARGET_DIR=str(W / 'target'), CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='4',
                  MS_ROOT=str(W), MS_LOG=str(O / 'checks/precommit-supervision.jsonl'), MS_MIN_LIMIT='180', MS_LIMIT='900',
                  MS_TIMEOUT_REASON='normal unmutated pre-commit pnpm check; RUST_TEST_THREADS=4; 900s command budget; only identity-verified owned PID TERM on cleanup')
invocation = {'argv': ['git', 'commit', '-F', str(O / 'commit-message.txt')],
              'stagedTree': subprocess.run(['git', 'write-tree'], capture_output=True, text=True, check=True).stdout.strip(),
              'staged': staged, 'RUST_TEST_THREADS': '4', 'CARGO_BUILD_JOBS': '4', 'CARGO_TARGET_DIR': str(W / 'target'), 'CARGO_INCREMENTAL': '0'}
(O / 'checks/precommit-invocation.json').write_text(json.dumps(invocation, ensure_ascii=False, indent=2) + '\n')
safety = (O / 'scripts/safe-mutator.py').read_text().split('runner.CommandRunner.run = safe_run')[0]
exec(compile(safety, str(O / 'scripts/safe-mutator.py'), 'exec'), globals())
result = safe_run(None, invocation['argv'], W, 900)
events = [json.loads(line) for line in LOG.read_text().splitlines()]
start = next(event for event in events if event['event'] == 'start')
raw = Path(str(LOG) + '.d') / f"{start['id']}.out"
(O / 'checks/precommit-product.txt').write_bytes(raw.read_bytes())
print(result.output[-3500:], flush=True)
print('local commit exit', result.code, flush=True)
raise SystemExit(result.code)
