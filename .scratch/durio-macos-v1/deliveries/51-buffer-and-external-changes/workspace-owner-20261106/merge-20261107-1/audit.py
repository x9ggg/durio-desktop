#!/usr/bin/env python3
"""Read-only fixed-source integration audit. Does not read target or app data/cache."""
from collections import Counter
from datetime import datetime, timezone
import gzip
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
SOURCE_ROOT = Path('/Users/nineofour/.codex/worktrees/durio-p1-fix-51-workspace-owner/Durio-desktop')
BASE = '44e162b285f8879ac50d7baf04ca60cf0b362cf1'
CODE = '0ac2dbd645e5f958e030666a19ed5a14617d460f'
SOURCE = '6c57712f00d85c6a5511920d9d30f32230c7ef32'
D = '.scratch/durio-macos-v1/deliveries/51-buffer-and-external-changes/workspace-owner-20261106/repair/'
OUT = Path(__file__).resolve().parent / '02-source-audit'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def git(repo, *args):
    return subprocess.check_output(['git', *args], cwd=repo)


def textgit(repo, *args):
    return git(repo, *args).decode().strip()


def tree(ref):
    result = {}
    for row in git(ROOT, 'ls-tree', '-r', '-z', ref).split(b'\0'):
        if row:
            meta, name = row.split(b'\t', 1)
            mode, kind, oid = meta.decode().split()
            result[name.decode()] = {'mode': mode, 'type': kind, 'gitBlob': oid}
    return result


def read(rel):
    # Paths are explicitly rooted source files. Never dereference an external artifact path.
    p = Path(rel)
    assert not p.is_absolute() and '..' not in p.parts, rel
    return (SOURCE_ROOT / p).read_bytes()


def readjson(rel):
    return json.loads(read(rel))


def write(name, data):
    (OUT / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + '\n')


def product(path):
    return not (path.endswith('.md') or path.startswith(('.scratch/', 'docs/', '.metrics/')))


assert not OUT.exists()
OUT.mkdir()
base, code, final = tree(BASE), tree(CODE), tree(SOURCE)
identity = {
    'sourceHead': textgit(SOURCE_ROOT, 'rev-parse', 'HEAD'),
    'sourceBranch': textgit(SOURCE_ROOT, 'branch', '--show-current'),
    'sourceStatus': textgit(SOURCE_ROOT, 'status', '--porcelain=v1'),
    'integrationHead': textgit(ROOT, 'rev-parse', 'HEAD'),
    'integrationBranch': textgit(ROOT, 'branch', '--show-current'),
    'codeParent': textgit(ROOT, 'rev-parse', CODE + '^'),
    'sourceParent': textgit(ROOT, 'rev-parse', SOURCE + '^'),
    'codeTree': textgit(ROOT, 'rev-parse', CODE + '^{tree}'),
}
assert identity['sourceHead'] == SOURCE and identity['sourceStatus'] == ''
assert identity['sourceBranch'] == 'codex/p1-fix-51-workspace-owner'
assert identity['integrationHead'] == identity['codeParent'] == BASE
assert identity['sourceParent'] == CODE
write('identity.json', identity)

audit = readjson(D + 'checks/18-final-audit/result.json')
declared = audit['sourceHashes']
changed = sorted(p for p in set(base) | set(final) if base.get(p) != final.get(p))
product_changes = [p for p in changed if product(p)]
assert sorted(declared) == product_changes
assert not [p for p in base if p not in final]
assert not [p for p in base if p not in declared and base[p] != final[p]]
assert all(p in declared or p.startswith(D) for p in changed)
archive_commit_changes = sorted(p for p in set(code) | set(final) if code.get(p) != final.get(p))
assert len(archive_commit_changes) == 13 and all(p.startswith(D) for p in archive_commit_changes)
manifest = []
for path in changed:
    item = final[path]
    assert item['mode'] == '100644' and item['type'] == 'blob', path
    raw = read(path)
    blob = git(ROOT, 'cat-file', 'blob', item['gitBlob'])
    assert raw == blob, path
    manifest.append({'path': path, 'status': 'M' if path in base else 'A',
                     'before': base.get(path), 'after': item, 'bytes': len(raw), 'sha256': sha(raw)})
for path, expected in declared.items():
    assert sha(read(path)) == expected
    assert sha(git(ROOT, 'cat-file', 'blob', code[path]['gitBlob'])) == expected
    assert final[path] == code[path]
preservation = {
    'baseTrackedEntries': len(base), 'sourceTrackedEntries': len(final),
    'baseProductEntries': sum(map(product, base)), 'sourceProductEntries': sum(map(product, final)),
    'changedCount': len(changed), 'changeStatuses': dict(Counter(x['status'] for x in manifest)),
    'productChanges': product_changes, 'deletedBaseEntries': [],
    'unchangedBaseEntriesExceptDeclaredProducts': len(base) - sum(p in base for p in declared),
    'allExistingArchivesPreserved': True,
    'allOtherExistingProductsAndConfigurationPreserved': True,
    'parent47ByteIdentical': base['.scratch/durio-macos-v1/issues/47-p1-create-and-run.md'] == final['.scratch/durio-macos-v1/issues/47-p1-create-and-run.md'],
    'parent47Sha256': sha(read('.scratch/durio-macos-v1/issues/47-p1-create-and-run.md')),
    'finalArchiveCommitPaths': archive_commit_changes,
}
write('source-change-manifest.json', manifest)
write('preservation.json', preservation)

receipts = []
for path in sorted(final):
    if not (path.startswith(D) and path.endswith('/receipt.json')):
        continue
    receipt = readjson(path)
    artifacts = {}
    for name, expected in receipt['artifacts'].items():
        actual = sha(read(str(Path(path).parent / name)))
        assert actual == expected, (path, name)
        artifacts[name] = actual
    assert readjson(str(Path(path).parent / 'plan.json')) == receipt['plan'], path
    receipts.append({'path': path, 'receiptSha256': sha(read(path)),
                     'verdict': receipt['verdict'], 'phase': receipt['plan']['phase'],
                     'inputCount': len(receipt['inputs']),
                     'inputsStable': receipt['inputs'] == receipt['inputsAfter'],
                     'tests': receipt.get('tests', {}), 'process': receipt['process'],
                     'artifacts': artifacts})
write('all-receipts.json', receipts)

current_checks = {}
for name in ['14-final-frontend-coverage', '14-final-typecheck', '15-final-cross-layer', '17-workspace-no-run', '17-actual-workspace-account-2']:
    path = D + 'checks/' + name + '/receipt.json'
    receipt = readjson(path)
    assert receipt['verdict'] == 'PASS' and receipt['inputs'] == receipt['inputsAfter']
    mismatches = [p for p, expected in receipt['inputs'].items() if sha(read(p)) != expected]
    assert not mismatches, (name, mismatches)
    assert all(receipt.get('tests', {}).get(n) == 'passed' for n in receipt['plan'].get('expectedTests', []))
    current_checks[name] = {'inputs': len(receipt['inputs']), 'allInputsMatchSource': True,
                            'tests': len(receipt.get('tests', {})), 'verdict': 'PASS'}
assert current_checks['14-final-frontend-coverage']['tests'] == 353
write('current-check-inputs.json', current_checks)

hook3 = D + 'checks/16-normal-code-hook-3/'
hook_result, started = readjson(hook3 + 'result.json'), readjson(hook3 + 'started.json')
for key in started:
    assert started[key] == hook_result[key], key
assert hook_result['headBefore'] == BASE and hook_result['headAfter'] == CODE
assert hook_result['stagedTree'] == identity['codeTree'] == audit['checkedStagedTree'] == audit['codeTree']
assert hook_result['exitCode'] == 0 and hook_result['hook'] == '.githooks'
hook_stdout, hook_stderr = read(hook3 + 'stdout.txt').decode(), read(hook3 + 'stderr.txt').decode()
assert '[codex/p1-fix-51-workspace-owner 0ac2dbd6]' in hook_stdout
hook_lines = [json.loads(line) for line in hook_stderr.splitlines() if line.startswith('{"status":')]
assert hook_lines[-1]['status'] == 'PASS' and hook_lines[-1]['checks'] == 'pnpm check' and hook_lines[-1]['exitCode'] == 0
rust = [tuple(map(int, m)) for m in re.findall(r'test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;', hook_stderr)]
rust_totals = [sum(x[i] for x in rust) for i in range(3)]
assert rust_totals == [923, 0, 25]
for target in ['buffers::tests::frontend_drafts_keep_their_workspace_when_the_store_is_reopened', 'the_account_home_is_used_even_when_home_points_elsewhere']:
    assert f'test {target} ... ok' in hook_stderr
# Node's spec reporter is prefixed by pnpm; bind its actual tests/pass/fail summary lines.
node_tests = [int(m) for m in re.findall(r'(?:ℹ|#) tests (\d+)', hook_stderr)]
node_pass = [int(m) for m in re.findall(r'(?:ℹ|#) pass (\d+)', hook_stderr)]
node_fail = [int(m) for m in re.findall(r'(?:ℹ|#) fail (\d+)', hook_stderr)]
assert node_tests == node_pass == [353, 48, 106], (node_tests, node_pass)
assert node_fail == [0, 0, 0], node_fail
hook_hashes = {name: sha(read(hook3 + name)) for name in ['started.json', 'result.json', 'stdout.txt', 'stderr.txt']}
write('normal-hook3-binding.json', {'rawSha256': hook_hashes, 'result': hook_result,
                                   'sourceFinalBlobsEqualRawBytes': True,
                                   'stagedTreeEqualsCodeCommit': True, 'sixSourceSha256': declared,
                                   'node': node_tests, 'rustPassedFailedIgnored': rust_totals,
                                   'hookOutcome': hook_lines[-1],
                                   'hashesJsonNote': 'handoff pointer typo confirmed by coordinator; source has no hashes.json; these hashes are independently generated merger evidence, not a rewritten source receipt'})

diagnosis = readjson(D + 'checks/16-cache-diagnosis/diagnosis-and-preservation.json')
binary_audit = []
literal = b'/private/tmp/d73q1/account-home'
for item in diagnosis['artifacts']:
    raw = read(item['preservedGzip'])
    uncompressed = gzip.decompress(raw)
    assert sha(raw) == item['preservedGzipSha256'] and sha(uncompressed) == item['sha256']
    assert literal in uncompressed
    binary_audit.append({'archive': item['preservedGzip'], 'compressedSha256': sha(raw), 'sha256': sha(uncompressed), 'syntheticHomePresent': True})
normal = read(audit['normalBinaryGzip'])
normal_raw = gzip.decompress(normal)
assert sha(normal) == audit['normalBinaryGzipSha256']
assert sha(normal_raw) == audit['actualWorkspaceBinarySha256'] and literal not in normal_raw
artifact = readjson(D + 'checks/17-workspace-no-run/actual-workspace-platform-artifact.json')
after = readjson(D + 'checks/17-actual-workspace-account-2/executable-after.json')
assert artifact['binarySha256'] == audit['actualWorkspaceBinarySha256']
assert artifact['artifact']['executable'] == audit['actualWorkspaceBinary']
assert audit['actualWorkspaceBinarySha256'] in json.dumps(after)
assert sha(read('crates/platform/src/macos.rs')) == diagnosis['sourceSha256'] == artifact['sourceSha256']
write('archived-platform-binding.json', {'poisonedArchives': binary_audit,
                                       'normalArchive': audit['normalBinaryGzip'], 'normalCompressedSha256': sha(normal),
                                       'normalSha256': sha(normal_raw), 'syntheticHomeAbsent': True,
                                       'sameWorkspaceArtifactAndAccountCheckBinding': True,
                                       'afterRecord': after,
                                       'limit': 'Only preserved files were read. No target, live executable or live rlib was opened/stat/listed. Current rlib absence of synthetic HOME is original audit evidence, not a new live-target observation.'})

function_audit = readjson(D + 'checks/final-source-audit.json')
current_source = read('apps/desktop/src/editorView.ts').decode()
old_source = read(D + 'checks/manual-owner-1/source/editorView.ts').decode()
def function_text(source, name):
    start = re.search(r'(?:async )?function ' + re.escape(name) + r'\(', source).start()
    return source[start:source.index('\n}\n', start) + 3].encode()
for item in function_audit['manualUnchangedFunctionReuse']:
    assert sha(function_text(current_source, item['function'])) == sha(function_text(old_source, item['function'])) == item['sha256']
assert len(function_audit['manualUnchangedFunctionReuse']) == 15
assert len(function_audit['newSaveAsReports']) == 2
for item in function_audit['newSaveAsReports']:
    assert item['verdict'] == 'KILLED' and item['killedBy']
write('quality-applicability.json', {'reusedUnchangedFunctionPoints': function_audit['manualUnchangedFunctionReuse'],
                                    'currentSaveAsPoints': function_audit['newSaveAsReports'],
                                    'currentApplicableManualPoints': 17,
                                    'originalManualPointCount': 16,
                                    'automaticScope': '15 selected owner/epoch points, not all 375 candidates',
                                    'coverage': current_checks['14-final-frontend-coverage'],
                                    'rustCoverage': 'not measured; no production Rust function changed'})

hook_failures = []
for n in [1, 2]:
    item = readjson(D + f'checks/16-normal-code-hook-{n}/result.json')
    assert item['exitCode'] != 0 and item['headBefore'] == BASE and item['headAfter'] == BASE
    hook_failures.append(item)
rejected = readjson(D + 'checks/17-actual-workspace-account-plan-rejected.json')
assert rejected['testsExecuted'] is False
history = {'receiptVerdicts': dict(Counter(x['verdict'] for x in receipts)),
           'incompleteOrFailedReceiptPaths': [x['path'] for x in receipts if x['verdict'] != 'PASS'],
           'normalFullHookFailures': hook_failures,
           'planRejection': rejected,
           'initialAutomaticSurvivorPreserved': D + 'checks/12-mutator-auto-1.txt',
           'allNewArchivesMatchSourceFinalGitBlobs': True}
assert (SOURCE_ROOT / history['initialAutomaticSurvivorPreserved']).is_file()
write('history-preserved.json', history)
result = {'verdict': 'PASS', 'generatedAt': datetime.now(timezone.utc).isoformat(),
          'identity': identity, 'preservation': preservation, 'currentChecks': current_checks,
          'receiptCount': len(receipts), 'receiptArtifactsValidated': sum(len(x['artifacts']) for x in receipts),
          'hook3RawHashes': hook_hashes, 'manualFunctionReusePoints': 15,
          'sourceHashes': declared, 'noProductModificationByMerger': True,
          'limits': 'No Rust/full/native rerun; no target or default app data/cache access. Full hook reused for identical product/config/dependencies. Cross-layer is frontend request replay through real Buffers/CoreStore plus reopen, not nativeHost/WebView.'}
write('result.json', result)
print(json.dumps({'verdict': 'PASS', 'changed': len(changed), 'products': len(product_changes),
                  'oldEntriesPreserved': preservation['unchangedBaseEntriesExceptDeclaredProducts'],
                  'receipts': len(receipts), 'receiptArtifacts': result['receiptArtifactsValidated'],
                  'node': node_tests, 'rust': rust_totals, 'output': str(OUT)}, ensure_ascii=False))
