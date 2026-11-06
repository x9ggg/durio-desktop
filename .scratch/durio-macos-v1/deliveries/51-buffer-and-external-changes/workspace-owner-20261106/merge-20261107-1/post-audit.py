#!/usr/bin/env python3
"""Validate the integrated worktree without reading target or application data."""
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
SOURCE_ROOT = Path('/Users/nineofour/.codex/worktrees/durio-p1-fix-51-workspace-owner/Durio-desktop')
SOURCE = '6c57712f00d85c6a5511920d9d30f32230c7ef32'
CODE = '0ac2dbd645e5f958e030666a19ed5a14617d460f'
MERGE = Path(__file__).resolve().parent
D = '.scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/workspace-owner-20261106/repair/'
OUT = MERGE / '05-post-integration'


def git(repo, *args):
    return subprocess.check_output(['git', *args], cwd=repo)


def textgit(repo, *args):
    return git(repo, *args).decode().strip()


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def product(path):
    return not (path.endswith('.md') or path.startswith(('.scratch/', 'docs/', '.metrics/')))


def read(rel):
    p = Path(rel)
    assert not p.is_absolute() and '..' not in p.parts, rel
    return (ROOT / p).read_bytes()


assert not OUT.exists()
OUT.mkdir()
assert textgit(ROOT, 'rev-parse', 'HEAD') == SOURCE
assert textgit(SOURCE_ROOT, 'rev-parse', 'HEAD') == SOURCE
assert textgit(SOURCE_ROOT, 'status', '--porcelain=v1') == ''
assert textgit(SOURCE_ROOT, 'branch', '--show-current') == 'codex/p1-fix-51-workspace-owner'
changed = textgit(ROOT, 'diff', '--name-only', SOURCE).splitlines()
assert changed == ['.scratch/durio-macos-v1/README.md', '.scratch/durio-macos-v1/SYNC.md'], changed
assert not textgit(ROOT, 'diff', '--cached', '--name-only')
untracked = git(ROOT, 'ls-files', '--others', '--exclude-standard', '-z').decode().split('\0')
assert all(not p or p.startswith(str(MERGE.relative_to(ROOT)) + '/') for p in untracked)
products = []
for row in git(ROOT, 'ls-tree', '-r', '-z', SOURCE).split(b'\0'):
    if not row:
        continue
    meta, name = row.split(b'\t', 1)
    path = name.decode()
    if product(path):
        mode, kind, oid = meta.decode().split()
        assert kind == 'blob' and mode in ['100644', '100755'], path
        raw = read(path)
        assert raw == git(ROOT, 'cat-file', 'blob', oid), path
        products.append({'path': path, 'mode': mode, 'gitBlob': oid, 'sha256': sha(raw)})
products.sort(key=lambda x: x['path'])
product_bytes = (json.dumps(products, ensure_ascii=False, indent=2) + '\n').encode()
(OUT / 'product-manifest.json').write_bytes(product_bytes)

all_inputs = {}
for name in ['14-final-frontend-coverage', '14-final-typecheck', '15-final-cross-layer', '17-workspace-no-run', '17-actual-workspace-account-2']:
    receipt = json.loads(read(D + 'checks/' + name + '/receipt.json'))
    for path, expected in receipt['inputs'].items():
        assert sha(read(path)) == expected, (name, path)
        assert all_inputs.get(path, expected) == expected, path
        all_inputs[path] = expected
(OUT / 'current-check-inputs.json').write_text(json.dumps(all_inputs, ensure_ascii=False, indent=2) + '\n')

source_manifest = json.loads((MERGE / '02-source-audit/source-change-manifest.json').read_text())
for item in source_manifest:
    assert sha(read(item['path'])) == item['sha256'], item['path']
parent_path = '.scratch/durio-macos-v1/issues/47-p1-create-and-run.md'
parent_sha = sha(read(parent_path))
assert parent_sha == '30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564'
acceptance_rows = re.findall(r'^\| (?:跨模块|责任) \d+：', read(parent_path).decode(), re.M)
assert len(acceptance_rows) == 18, len(acceptance_rows)
checklist = D + 'INTEGRATION-73.md'
assert read(checklist) == (SOURCE_ROOT / checklist).read_bytes() == (MERGE / 'original/INTEGRATION-73.md').read_bytes()

crap = read(D + 'checks/14-final-crapper.txt').decode()
metrics = []
for line in crap.splitlines():
    match = re.fullmatch(r'(\w+)\s+editorView\s+(\d+)\s+([\d.]+)%\s+([\d.]+)', line)
    if match:
        metrics.append({'function': match[1], 'cc': int(match[2]), 'coveragePct': float(match[3]), 'crap': float(match[4])})
assert max(m['crap'] for m in metrics) == 9.6
assert max(m['crap'] for m in metrics if m['function'] != 'carry') == 9.3
assert re.search(r'Total\s+15\s+0\s+0\s+375\s+100\.0%', read(D + 'checks/14-final-mutator-auto.txt').decode())
assert re.search(r'Total\s+14\s+1\s+0\s+376\s+93\.3%', read(D + 'checks/12-mutator-auto-1.txt').decode())
(OUT / 'quality-summary.json').write_text(json.dumps({'sourceSha256': sha(read('apps/desktop/src/editorView.ts')), 'metrics': metrics, 'actualAutoFinal': {'killed': 15, 'survived': 0, 'scopeCandidates': 375}, 'actualAutoFirst': {'killed': 14, 'survived': 1, 'scopeCandidates': 376}, 'crapperRawSha256': sha(read(D + 'checks/14-final-crapper.txt')), 'lcovSha256': sha(read(D + 'checks/14-final-frontend.lcov.info')), 'dryerRaw': read(D + 'checks/14-final-dryer.txt').decode(), 'rustCoverageNotMeasured': True}, ensure_ascii=False, indent=2) + '\n')
controls = ['.githooks/pre-commit', 'scripts/agent-checks/pre-commit.mjs', 'scripts/agent-checks/documents.mjs', '.prettierrc.json', 'package.json', 'pnpm-lock.yaml', 'apps/desktop/sidecars/node/bin/node']
result = {'verdict': 'PASS', 'generatedAt': datetime.now(timezone.utc).isoformat(),
          'integrationSourceHead': SOURCE, 'productCodeCommit': CODE,
          'productCountByPreCommitRule': len(products), 'productManifestSha256': sha(product_bytes),
          'productDefinition': 'scripts/agent-checks/pre-commit.mjs affectsProductChecks, with mode/Git blob/SHA256 for each actual worktree file',
          'currentCheckInputFilesMatched': len(all_inputs), 'sourceChangeFilesMatched': len(source_manifest),
          'trackedChangesAfterSourceFF': changed, 'allOtherTrackedSourceAndArchiveBytesUnchanged': True,
          'parent47Sha256': parent_sha, 'acceptanceRows': len(acceptance_rows),
          'integration73Sha256': sha(read(checklist)), 'integration73OriginalUnchanged': True,
          'sourceHead': textgit(SOURCE_ROOT, 'rev-parse', 'HEAD'), 'sourceStatus': '',
          'sourceBranch': textgit(SOURCE_ROOT, 'branch', '--show-current'),
          'hooksPath': textgit(ROOT, 'config', '--get', 'core.hooksPath'),
          'checkControlSha256': {p: sha(read(p)) for p in controls},
          'limits': 'No target/default application data/cache access and no Rust/full/native execution. Existing full hook applies to unchanged product, configuration and dependency bytes.'}
assert result['hooksPath'] == '.githooks'
(OUT / 'result.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'verdict': 'PASS', 'products': len(products), 'productManifestSha256': sha(product_bytes),
                  'currentInputFiles': len(all_inputs), 'originalSourceChangeFiles': len(source_manifest),
                  'parent47Rows': len(acceptance_rows), 'sourceUntouched': True}, ensure_ascii=False))
