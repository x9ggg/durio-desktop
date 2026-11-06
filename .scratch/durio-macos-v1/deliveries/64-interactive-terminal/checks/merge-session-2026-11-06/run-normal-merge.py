"""Normal merge commit hook with current source/index binding; no hook bypass or cleanup."""
from pathlib import Path
import datetime
import hashlib
import json
import os
import re
import subprocess

ROOT = Path.cwd()
OUT = ROOT / '.scratch/durio-macos-v1/deliveries/64-interactive-terminal/checks/merge-session-2026-11-06'
INTEGRATION = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
TICKET = 'ee36f8402c8d271dc683142a96a75648b869b833'
INT = '5f48b50fc7c59b00c722a27407930c65f76bc388'
TREE = 'c72c23767c88ead608bbd7f01008360456007a5c'


def git(*args, cwd=ROOT):
    return subprocess.check_output(['git', *args], cwd=cwd, text=True).strip()


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')


def source_snapshot():
    names = subprocess.check_output(['git', 'ls-files', '-z'], cwd=ROOT).decode().split('\0')
    result = {}
    for name in names:
        if not name or name.endswith('.md') or name.startswith(('.scratch/', 'docs/', '.metrics/')):
            continue
        path = ROOT / name
        if path.is_symlink():
            result[name] = {'type': 'symlink', 'target': os.readlink(path)}
        else:
            result[name] = {'type': 'file', 'sha256': digest(path.read_bytes())}
    return result


assert os.environ.get('RUST_TEST_THREADS') == '4'
assert git('rev-parse', 'HEAD') == TICKET
assert git('rev-parse', 'MERGE_HEAD') == INT
assert git('write-tree') == TREE
assert git('diff', '--name-only') == ''
assert git('diff', '--name-only', '--diff-filter=U') == ''
assert git('rev-parse', 'HEAD', cwd=INTEGRATION) == INT
assert git('status', '--porcelain', cwd=INTEGRATION) == ''
for scope in ['contracts-green-2', 'supervisor-green']:
    receipt = json.loads((OUT / scope / 'receipt.json').read_text())
    assert receipt['verdict'] == 'PASS', (scope, receipt['verdict'])
    assert receipt['inputs'] == receipt['inputsAfter']

before = source_snapshot()
save('normal-source-before.json', before)
log = OUT / 'pre-commit-merge.txt'
assert not log.exists()
record = {
    'ticketParent': TICKET,
    'integrationParent': INT,
    'indexTree': TREE,
    'startedAt': now(),
    'environment': 'RUST_TEST_THREADS=4; normal installed pre-commit hook invokes pnpm check; no bypass',
    'argv': ['git', 'commit', '--file', str(OUT / 'merge-message.txt')],
    'log': 'pre-commit-merge.txt',
    'sourceBefore': 'normal-source-before.json',
    'productFiles': len(before),
}
save('normal-hook-binding.json', record)
with log.open('wb') as stream:
    completed = subprocess.run(record['argv'], cwd=ROOT, stdout=stream, stderr=subprocess.STDOUT)
record.update(exitCode=completed.returncode, finishedAt=now(), logSha256=digest(log.read_bytes()))
after = source_snapshot()
save('normal-source-after.json', after)
record['sourceAfter'] = 'normal-source-after.json'
record['productSourcesUnchanged'] = before == after
record['changedProductPaths'] = sorted(name for name in set(before) | set(after) if before.get(name) != after.get(name))
raw = log.read_text(errors='replace')
rust = [tuple(map(int, row)) for row in re.findall(r'test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;', raw)]
record['rustSummaries'] = [{'passed': a, 'failed': b, 'ignored': c} for a, b, c in rust]
record['rustTotals'] = {key: sum(row[i] for row in rust) for i, key in enumerate(['passed', 'failed', 'ignored'])}
record['headAfter'] = git('rev-parse', 'HEAD')
if completed.returncode == 0:
    record['commitTree'] = git('rev-parse', 'HEAD^{tree}')
    record['parents'] = git('rev-list', '--parents', '-n', '1', 'HEAD').split()[1:]
    record['bindingPassed'] = record['commitTree'] == TREE and record['parents'] == [TICKET, INT] and before == after
else:
    record['bindingPassed'] = False
save('normal-hook-binding.json', record)
print(json.dumps({key: record[key] for key in ['exitCode', 'headAfter', 'bindingPassed', 'productSourcesUnchanged', 'productFiles', 'rustTotals', 'finishedAt']}, ensure_ascii=False), flush=True)
if completed.returncode:
    raise SystemExit(completed.returncode)
assert record['bindingPassed'], 'Normal hook or commit/source identity changed; preserve evidence and stop.'
