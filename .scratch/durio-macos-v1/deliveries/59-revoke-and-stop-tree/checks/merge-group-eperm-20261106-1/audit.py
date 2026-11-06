"""Read-only audit of the pinned #59 candidate; comparisons replay saved evidence only."""

from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path.cwd()
OUT = Path(__file__).resolve().parent
TARGET = Path('/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop')
BASE = '85defb3ad6492353170bc7bbddfbba4379a80fb9'
SOURCE = '640bfe4a140bc44b5f4fb29c9d91b4537aee1726'
CODE = 'b16f50f0759a8bd1372b732fce856c89b771fb6d'
CODE_TREE = '731c69ba99fe6692f06a6aeda0ba2ea2755c92dc'
ORIGIN = ROOT / '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/group-eperm-2026-11-06'
SOURCE_REF = 'refs/heads/codex/p1-fix-59-group-eperm'
MERGER = 'codex/p1-merge-59-bounded-observation'
GROUP = 'crates/platform/src/group.rs'
ISSUE = '.scratch/durio-macos-v1/issues/59-revoke-and-stop-tree.md'
checks = []


def git(*args, root=ROOT, raw=False):
    result = subprocess.check_output(['git', *args], cwd=root)
    return result if raw else result.decode().strip()


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load(path):
    return json.loads(Path(path).read_text())


def save(name, value):
    (OUT / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def prove(name, condition, **detail):
    checks.append({'name': name, 'passed': bool(condition), **detail})


def tree(ref):
    rows = git('ls-tree', '-r', '-z', ref, raw=True).split(b'\0')
    return {row.split(b'\t', 1)[1].decode(): row.split(b'\t', 1)[0].decode()
            for row in rows if row}


def prefix(data):
    return data.split(b'#[cfg(test)]', 1)[0]


started = datetime.now(timezone.utc).isoformat()
prove('pinned source head and retained implementer ref',
      git('rev-parse', 'HEAD') == SOURCE == git('rev-parse', SOURCE_REF)
      and git('branch', '--show-current') == MERGER)
prove('pinned clean integration worktree',
      git('rev-parse', 'HEAD', root=TARGET) == BASE
      and git('branch', '--show-current', root=TARGET) == 'codex/p1-remaining'
      and not git('status', '--porcelain=v1', '--untracked-files=all', root=TARGET))
ancestry = subprocess.run(['git', 'merge-base', '--is-ancestor', BASE, SOURCE], cwd=ROOT).returncode
prove('integration is a real source ancestor', ancestry == 0)
base_tree, source_tree, code_tree = tree(BASE), tree(SOURCE), tree(CODE)
non_scratch = lambda items: {p: v for p, v in items.items() if not p.startswith('.scratch/')}
prove('all non-scratch code/inputs/configuration identical to full-checked code commit',
      non_scratch(source_tree) == non_scratch(code_tree),
      fileCount=len(non_scratch(source_tree)))
base_changes = sorted(p for p, value in base_tree.items() if source_tree.get(p) != value)
new_paths = sorted(set(source_tree) - set(base_tree))
prove('existing base content preserved except intended source and ticket',
      base_changes == sorted([GROUP, ISSUE]), changedExistingPaths=base_changes,
      preservedExistingFiles=len(base_tree) - len(base_changes))
prove('all added candidate content belongs to the new diagnostic archive',
      bool(new_paths) and all(p.startswith(str(ORIGIN.relative_to(ROOT)) + '/') for p in new_paths),
      addedFiles=len(new_paths))
controls = [f'.scratch/durio-macos-v1/{name}.md' for name in ['README', 'SYNC', 'map']]
prove('coordinator README/SYNC/map unchanged', all(base_tree[p] == source_tree[p] for p in controls))
prove('tracked product worktree bytes match pinned source',
      not git('diff', SOURCE, '--name-only', '--', '.', ':(exclude).scratch/**'))

full_in = load(ORIGIN / 'checks/pre-commit-1-input.json')
full = load(ORIGIN / 'checks/pre-commit-1-result.json')
current_sha = sha(ROOT / GROUP)
prove('full gate exact source and commit tree binding',
      full_in['headBefore'] == full['headBefore'] == BASE
      and full['headAfter'] == CODE
      and full_in['stagedTreeBefore'] == full['stagedTreeBefore'] == full['actualCommitTree'] == CODE_TREE
      and git('rev-parse', CODE + '^{tree}') == CODE_TREE
      and full['treeMatches'] and full['exitCode'] == 0
      and full_in['sourceSha256'] == full['sourceSha256After'] == current_sha
      and not full_in['gitCommitWrappedInEvidence'] and not full['gitCommitWrappedInEvidence'])
actual_staged = git('diff', '--name-only', BASE, CODE).splitlines()
prove('full gate staged path list matches actual normal commit',
      sorted(full_in['stagedPaths']) == sorted(actual_staged)
      and full_in['stagedPathCount'] == len(actual_staged), pathCount=len(actual_staged))
full_text = ''
for name in ['stdout', 'stderr']:
    p = ORIGIN / f'checks/pre-commit-1.{name}.txt'
    prove('full gate raw ' + name + ' hash', sha(p) == full[name + 'Sha256'])
    full_text += p.read_text()
node_counts = re.findall(r'\bpass (\d+)', full_text)
rust_results = re.findall(r'test result: ([^\r\n]+)', full_text)
hook_objects = []
for line in full_text.splitlines():
    try:
        value = json.loads(line)
    except (ValueError, TypeError):
        continue
    if isinstance(value, dict) and value.get('checks') == 'pnpm check':
        hook_objects.append(value)
prove('raw full gate confirms PASS, Node counts and all Rust results',
      node_counts == full['nodePassCounts'] == ['326', '48', '106']
      and rust_results == full['rustResults']
      and all('0 failed;' in row for row in rust_results)
      and any(x.get('status') == 'PASS' and x.get('exitCode') == 0 for x in hook_objects),
      nodePassCounts=node_counts, rustResults=rust_results)
prove('both inherited real writer cases actually passed',
      len(full['writerTestLine']) == 2 and all(line in full_text and line.endswith(' ... ok') for line in full['writerTestLine']),
      lines=full['writerTestLine'])

receipts = []
artifact_count = 0
for path in sorted((ORIGIN / 'checks').glob('*/receipt.json')):
    receipt = load(path)
    errors = []
    for rel, expected in receipt['artifacts'].items():
        artifact_count += 1
        if sha(path.parent / rel) != expected:
            errors.append(rel)
    stable = receipt['inputs'] == receipt['inputsAfter'] and receipt['snapshotError'] is None
    prove('saved receipt artifacts and stable inputs: ' + path.parent.name, not errors and stable,
          artifactErrors=errors)
    receipts.append({'path': str(path.relative_to(ROOT)), 'sha256': sha(path),
                     'verdict': receipt['verdict'], 'tests': receipt['tests'], 'process': receipt['process']})
save('receipts.json', {'receiptCount': len(receipts), 'artifactCount': artifact_count, 'receipts': receipts})

for binding, field in [('diagnostic/original-source-binding.json', 'files'),
                       ('diagnostic/bounded-1-artifact-binding.json', 'artifacts'),
                       ('diagnostic/native-red-binding.json', 'frozenSources')]:
    data = load(ORIGIN / binding)
    rows = data[field]
    prove('frozen source/binary hashes: ' + binding,
          all(sha(ROOT / row['archive']) == row['sha256'] for row in rows), fileCount=len(rows))
original = load(ORIGIN / 'diagnostic/original-source-binding.json')
prove('pre-diagnostic sources are exact original Git blobs',
      all(digest(git('show', original['head'] + ':' + row['path'], raw=True)) == row['sha256']
          for row in original['files']))
old_prefix = digest(prefix(git('show', original['head'] + ':' + GROUP, raw=True)))
red_binding = load(ORIGIN / 'diagnostic/pre-fix-tests-binding.json')
red = load(ORIGIN / 'checks/red-bounded-observation-1/receipt.json')
prove('synthetic RED retains original production prefix and real failures',
      red_binding['productionPrefixSha256'] == old_prefix
      and red_binding['testSourceSha256'] == red['inputs'][GROUP]
      and red['verdict'] == 'TEST_FAILED' and list(red['tests'].values()).count('failed') == 3
      and red['process']['exitCode'] == 101 and not red['process']['timedOut'])

production_prefix = digest(prefix((ROOT / GROUP).read_bytes()))
native_green_source = ORIGIN / 'diagnostic/native-green-group.rs'
metadata = load(ORIGIN / 'checks/coverage-raw-1/metadata.json')
coverage_dir = ORIGIN / 'checks/coverage-raw-1'
coverage = load(ORIGIN / 'checks/coverage-group-1/receipt.json')
final_binding = load(ORIGIN / 'diagnostic/final-product-coverage-binding.json')
prove('native GREEN and actual coverage retain identical production prefix',
      sha(native_green_source) == metadata['sourceSha256']
      and digest(prefix(native_green_source.read_bytes())) == production_prefix == final_binding['productionPrefixSha256']
      and final_binding['sourceSha256'] == current_sha)
prove('actual lib-test coverage artifacts remain intact',
      sha(coverage_dir / 'platform-group-harness') == metadata['executableSha256']
      and sha(coverage_dir / 'instrument-platform-test.py') == metadata['wrapperSha256']
      and sha(coverage_dir / 'harness.lcov') == metadata['lcovSha256']
      and len(coverage['tests']) == 20 and set(coverage['tests'].values()) == {'passed'},
      startedAt=coverage['startedAt'], finishedAt=coverage['finishedAt'])
metrics = (ORIGIN / 'checks/crapper-1/stdout.txt').read_text()
prove('changed product functions satisfy recorded metrics',
      bool(re.search(r'^forced\s+durio_platform::group\s+9\s+100\.0%\s+9\.0$', metrics, re.M))
      and bool(re.search(r'^wait_to_poll\s+durio_platform::group\s+1\s+100\.0%\s+1\.0$', metrics, re.M))
      and (ORIGIN / 'checks/dryer-1/stdout.txt').read_text().strip() == 'No duplicate candidates found.')

native_summaries = []
for name, state in [('native-memory-writer-1', 'pending'), ('native-memory-writer-green-1', 'collected')]:
    folder = ORIGIN / 'probe-data' / name
    events = [json.loads(line) for line in (folder / 'timeline.jsonl').read_text().splitlines()]
    ready = next(e for e in events if e['event'] == 'ready')
    sent_exec = next(e for e in events if e['event'] == 'sent' and e['frame']['type'] == 'exec')
    stop = next(e for e in events if e['event'] == 'sent' and e['frame']['type'] == 'stop')
    finished = next(e for e in events if e['event'] == 'frame' and e['frame']['type'] == 'finished')
    binding = next(e for e in events if e['event'] == 'binding')
    cleanup = next(e for e in events if e['event'] == 'cleanup')
    result = load(folder / 'result.json')
    writer = ready['writer']
    writer_info = writer['includingExited']['info']
    leader_info = ready['leader']['includingExited']['info']
    binary = 'diagnostic/bounded-1-durio-supervisor' if state == 'pending' else 'diagnostic/native-green-durio-supervisor'
    frame = result['frame']
    prove('native mechanism observations: ' + name,
          binding['binarySha256'] == sha(ORIGIN / binary)
          and binding['nativeWriterSha256'] == sha(ORIGIN / 'diagnostic/memory-writer-native')
          and writer['rssKiB'] >= 500000 and writer_info['group'] == leader_info['pid']
          and writer['cwd'] == [sent_exec['frame']['cwd']] and writer_info['startedMicros'] > 0
          and ready['elapsedSeconds'] < stop['elapsedSeconds']
          and stop['frame']['graceMs'] == 1500
          and result['leaderDuringGrace'] == 'Z' and result['writerDuringGrace']
          and frame['exit'] == {'kind': 'signal', 'signal': 15}
          and frame['collection']['state'] == state
          and (state != 'collected' or frame['collection']['forced'] is True)
          and result['writerGoneWithinOriginalWait'] and result['writingStopped']
          and cleanup['supervisorReaped'] and cleanup['extraSignalsSent'] is False)
    native_summaries.append({'name': name, 'state': state, 'writer': writer_info,
                             'writerRssKiB': writer['rssKiB'], 'cwd': writer['cwd'],
                             'finishAfterStopSeconds': finished['elapsedSeconds'] - stop['elapsedSeconds']})
save('native-observations.json', native_summaries)

comparisons = [('clamp', 'manual-clamp-comparison.json', 'KILLED'),
               ('and-to-or', 'manual-guard-and-to-or-comparison-2.json', 'KILLED'),
               ('deadline-le', 'manual-guard-deadline-le-comparison-2.json', 'KILLED'),
               ('and-to-or-invalid', 'manual-guard-and-to-or-comparison.json', 'INVALID'),
               ('deadline-le-invalid', 'manual-guard-deadline-le-comparison.json', 'INVALID')]
for name, comparison, expected in comparisons:
    report = OUT / ('compare-' + name + '.json')
    argv = ['pnpm', 'check:evidence', 'compare', str(ORIGIN / 'diagnostic' / comparison), str(report)]
    run = subprocess.run(argv, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (OUT / ('compare-' + name + '.stdout.txt')).write_bytes(run.stdout)
    (OUT / ('compare-' + name + '.stderr.txt')).write_bytes(run.stderr)
    data = load(report)
    prove('saved comparison revalidated: ' + name,
          data['verdict'] == expected and (run.returncode == 0) == (expected == 'KILLED'),
          argv=argv, exitCode=run.returncode, verdict=data['verdict'], killedBy=data['killedBy'])

external_docs = ROOT.parent / 'group-eperm-final-docs'
docs_copy = OUT / 'source-final-docs'
docs_copy.mkdir(exist_ok=False)
for name in ['input.json', 'result.json', 'stdout.txt', 'stderr.txt']:
    shutil.copyfile(external_docs / name, docs_copy / name)
doc_in, doc_out = load(docs_copy / 'input.json'), load(docs_copy / 'result.json')
doc_hook = load(docs_copy / 'stderr.txt')
prove('normal final source documentation commit exact tree/raw binding',
      doc_in['headBefore'] == CODE and doc_out['headAfter'] == SOURCE
      and doc_in['stagedTreeBefore'] == doc_out['actualCommitTree'] == git('rev-parse', SOURCE + '^{tree}')
      and sorted(doc_in['paths']) == sorted(git('diff', '--name-only', CODE, SOURCE).splitlines())
      and doc_out['exitCode'] == 0 and doc_out['matchesStagedTree']
      and doc_out['stdoutSha256'] == sha(docs_copy / 'stdout.txt')
      and doc_out['stderrSha256'] == sha(docs_copy / 'stderr.txt')
      and doc_out['productSourceSha256'] == current_sha
      and doc_hook['status'] == 'PASS' and doc_hook['checks'] == 'documents only'
      and not doc_out['nonScratchChangesSinceCodeCommit'] and doc_in['normalHook']
      and doc_in['commitWrappedInEvidence'] is False)

manifest = []
for path in sorted(ORIGIN.rglob('*')):
    if path.is_file():
        manifest.append({'path': str(path.relative_to(ROOT)), 'sha256': sha(path), 'bytes': path.stat().st_size})
save('source-files.json', manifest)
save('SOURCE.json', {'recordedAt': started, 'sourceWorktree': str(ROOT), 'sourceRef': SOURCE_REF,
                     'sourceHead': SOURCE, 'sourceTree': git('rev-parse', SOURCE + '^{tree}'),
                     'codeCommit': CODE, 'codeTree': CODE_TREE, 'mergerBranch': MERGER,
                     'integrationWorktree': str(TARGET), 'integrationBefore': BASE,
                     'groupSourceSha256': current_sha, 'productionPrefixSha256': production_prefix,
                     'retained68PreparedRef': git('rev-parse', 'refs/codex/merge-quality/68-requirement-view-prepared-20261106'),
                     'sourceArchiveFiles': len(manifest), 'fullGateReused': True,
                     'newRustBuildOrTest': False, 'comparisonsReadSavedReceiptsOnly': True,
                     'sourceFinalDocsOriginalDirectory': str(external_docs),
                     'sourceFinalDocsCopies': {name: sha(docs_copy / name) for name in ['input.json', 'result.json', 'stdout.txt', 'stderr.txt']}})
failed = [check['name'] for check in checks if not check['passed']]
save('AUDIT.json', {'startedAt': started, 'finishedAt': datetime.now(timezone.utc).isoformat(),
                    'verdict': 'PASS' if not failed else 'FAIL', 'checkCount': len(checks),
                    'failedChecks': failed, 'checks': checks})
print(json.dumps({'verdict': 'PASS' if not failed else 'FAIL', 'checks': len(checks),
                  'failedChecks': failed, 'receipts': len(receipts), 'artifacts': artifact_count,
                  'sourceFiles': len(manifest)}, ensure_ascii=False))
raise SystemExit(1 if failed else 0)
