"""Audit every accepted candidate and keep original non-killed attempts visible."""
from pathlib import Path
import hashlib
import json

ROOT = Path('/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging')
ART = Path('/Users/nineofour/Durio-artifacts/p2-git-86/93')
doc = json.loads((ART / 'protocol-documentation-proof.json').read_text())
prefix = json.loads((ART / 'test-input-revisions/22-tests-append-only.json').read_text())
mount = json.loads((ART / 'mutation-ts-reuse-after-dialog-mount.json').read_text())
allowed = {
    'crates/protocol/src/git_panel.rs': (doc['before']['rust'], doc['after']['rust'], 'protocol-documentation-proof.json'),
    'packages/protocol/src/index.ts': (doc['before']['typescript'], doc['after']['typescript'], 'protocol-documentation-proof.json'),
    'apps/desktop/src-tauri/src/git_panel/tests.rs': (prefix['priorSha256'], prefix['currentSha256'], 'test-input-revisions/22-tests-append-only.json'),
    'apps/desktop/src/GitPanelControls.tsx': (mount['beforeComponentSha256'], mount['currentComponentSha256'], 'mutation-ts-reuse-after-dialog-mount.json'),
}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


semantic = {}
for file in ART.glob('manual-batches-*-round1.json'):
    for row in json.loads(file.read_text()):
        semantic[row['receipt']] = row['id']
accepted, historical = {}, []
for group in ['ts', 'rust', 'supervisor']:
    for path in sorted((ART / f'mutation-{group}-runs').glob('*/receipt.json')):
        receipt = json.loads(path.read_text())
        wrapper = json.loads((path.parent / 'wrapper.json').read_text())
        if wrapper['candidateSha256'] == wrapper['originalSha256']:
            continue
        comparison = path.parent / 'comparison-result.json'
        if not comparison.exists() or json.loads(comparison.read_text())['verdict'] != 'KILLED':
            historical.append({'receipt': str(path), 'source': wrapper['source'], 'verdict': receipt['verdict'],
                               'candidateSha256': wrapper['candidateSha256'], 'accepted': False})
            continue
        report = json.loads(comparison.read_text())
        assert report['mutant']['sha256'] == sha(path)
        assert report['baseline']['sha256'] == sha(Path(report['baseline']['file']))
        assert sha(ROOT / wrapper['source']) == wrapper['originalSha256']
        assert receipt['inputs'][wrapper['source']] == wrapper['candidateSha256']
        candidate = Path(str(path.parent) + '-candidate.txt')
        assert sha(candidate) == wrapper['candidateSha256']
        proofs = {}
        for source, digest in receipt['inputs'].items():
            if source == wrapper['source']:
                continue
            current = sha(ROOT / source)
            if current != digest:
                old, expected, proof = allowed[source]
                assert (digest, current) == (old, expected), source
                proofs[source] = proof
        if group == 'supervisor':
            binding = json.loads((path.parent / 'supervisor-binary-binding.json').read_text())
            assert binding['ownProgramPathOccurrences'] > 0
        key = (wrapper['source'], wrapper['candidateSha256'])
        accepted[key] = {'receipt': str(path), 'comparison': str(comparison), 'source': wrapper['source'],
                         'sourceSha256': wrapper['originalSha256'], 'candidateSha256': wrapper['candidateSha256'],
                         'kind': 'semantic' if str(path) in semantic else 'tool',
                         'semanticId': semantic.get(str(path)), 'killedBy': report['killedBy'], 'reuseProofs': proofs}
rows = list(accepted.values())
counts = {kind: sum(row['kind'] == kind for row in rows) for kind in ['tool', 'semantic']}
assert counts == {'tool': 66, 'semantic': 18}, counts
assert len(historical) == 4, len(historical)
result = {'acceptedUniqueKilled': len(rows), 'counts': counts, 'currentSurvivors': 0, 'equivalents': 0,
          'accepted': rows, 'historicalNonAccepted': historical,
          'scope': 'mutation-current-sites.json; unchanged AST-owned source lines and test-only fixtures are listed separately',
          'reuse': 'Earlier valid failures retain the identical mutated function and original test assertions. Explicit proofs cover an append-only independent test, an unimported JSX mount adapter, and protocol documentation-only changes. Original receipts are not rewritten.'}
(ART / 'mutation-audit-final.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({key: result[key] for key in ['acceptedUniqueKilled', 'counts', 'currentSurvivors', 'equivalents']}))
