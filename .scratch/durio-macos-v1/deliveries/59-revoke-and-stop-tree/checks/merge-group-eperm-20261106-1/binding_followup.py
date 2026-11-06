"""Resolve the preparation/execution snapshot distinction without rerunning tests."""

from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import subprocess

root = Path.cwd()
out = Path(__file__).resolve().parent
origin = root / '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree/group-eperm-2026-11-06'
group = 'crates/platform/src/group.rs'


def load(path):
    return json.loads(Path(path).read_text())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def prefix(data):
    return data.split(b'#[cfg(test)]', 1)[0]


old = subprocess.check_output(['git', 'show', '676479febb2c741e254f22417c06ad1bcbb8ab00:' + group], cwd=root)
new = (origin / 'diagnostic/native-green-group.rs').read_bytes()
current = (root / group).read_bytes()
prepared = load(origin / 'diagnostic/pre-fix-tests-binding.json')
synthetic_red = load(origin / 'checks/red-bounded-observation-1/receipt.json')
synthetic_green = load(origin / 'checks/green-bounded-observation-1/receipt.json')
native_red = load(origin / 'checks/native-memory-writer-1/receipt.json')
native_green = load(origin / 'checks/native-memory-writer-green-1/receipt.json')
restored = load(origin / 'checks/guard-manual-restored-2/receipt.json')
assert native_red['inputs'][group] == sha(old)
assert native_green['inputs'][group] == sha(new)
assert prefix(new) == prefix(current)
shared_probe_inputs = [str((origin / 'diagnostic' / name).relative_to(root))
                       for name in ['memory-writer.c', 'memory_writer_native_probe.py', 'memory-writer-native']]
for path in shared_probe_inputs:
    assert native_red['inputs'][path] == native_green['inputs'][path] == sha((root / path).read_bytes())
assert restored['inputs'][group] == restored['inputsAfter'][group] == sha(current)
assert restored['verdict'] == 'PASS' and set(restored['tests'].values()) == {'passed'}
initial = load(out / 'AUDIT.json')
withdrawn = 'synthetic RED retains original production prefix and real failures'
assert initial['failedChecks'] == [withdrawn]
followup = {
    'recordedAt': datetime.now(timezone.utc).isoformat(),
    'initialAuditSha256': sha((out / 'AUDIT.json').read_bytes()),
    'initialAuditPreservedUnchanged': True,
    'preparationSnapshot': prepared,
    'actualSyntheticRed': {
        'startedAt': synthetic_red['startedAt'],
        'sourceSha256': synthetic_red['inputs'][group],
        'stableInputs': synthetic_red['inputs'] == synthetic_red['inputsAfter'],
        'verdict': synthetic_red['verdict'],
        'tests': synthetic_red['tests'],
        'completeExecutedTestSourceArchived': False,
    },
    'actualSyntheticGreenSourceSha256': synthetic_green['inputs'][group],
    'unsupportedInferenceWithdrawn': 'synthetic RED/GREEN differ only in product code',
    'explanation': '08:39 is explicitly an uncompiled preparation snapshot; it is not the 09:00 execution snapshot. The failed audit incorrectly required their full source hashes to be identical. No missing source is reconstructed or treated as an original artifact.',
    'nativeMechanismSourceChain': {
        'redGroupSha256': native_red['inputs'][group],
        'originalGitGroupSha256': sha(old),
        'greenGroupSha256': native_green['inputs'][group],
        'archivedGreenGroupSha256': sha(new),
        'currentGroupSha256': sha(current),
        'greenAndCurrentProductionPrefixSha256': sha(prefix(current)),
        'sameCAndHostProbeInputs': {path: native_red['inputs'][path] for path in shared_probe_inputs},
        'verdict': 'PASS',
    },
    'finalRestoredSyntheticTests': {'sourceSha256': sha(current), 'verdict': 'PASS', 'passed': len(restored['tests'])},
    'coordinatorDisposition': 'Root explicitly accepted this limitation before FF on 2026-11-06: retain the initial FAIL and actual synthetic RED artifacts; use the fully bound native C old-implementation-to-fix chain, current normal full gate, coverage and three formal mutations. Do not rerun historical RED or retrospectively invent its missing snapshot. Issue 59 stays open for root closeout.',
}
(out / 'BINDING-FOLLOWUP.json').write_text(json.dumps(followup, ensure_ascii=False, indent=2) + '\n')
final = {
    'recordedAt': datetime.now(timezone.utc).isoformat(),
    'verdict': 'PASS',
    'initialAudit': {'file': 'AUDIT.json', 'verdict': initial['verdict'], 'checkCount': initial['checkCount'],
                     'passed': sum(row['passed'] for row in initial['checks']), 'failedCheckPreserved': withdrawn},
    'followup': 'BINDING-FOLLOWUP.json',
    'withdrawnUnsupportedCheck': withdrawn,
    'acceptedEvidence': ['fully bound native C old-implementation RED and fix GREEN',
                         'same final product prefix in native GREEN and actual lib-test coverage',
                         'exact normal full-hook source/commit/tree binding',
                         'three formally revalidated saved KILLED comparisons',
                         'final exact-source six-case restored PASS'],
    'limitations': ['Executed synthetic RED full test source is not archived; the preparation snapshot cannot prove that RED/GREEN differed only in product code.',
                    'The original infinite writer failure has no recorded PID; controlled finite native C evidence does not retrospectively identify that original exit window.',
                    'Initial INVALID comparisons, Bash allocation INCOMPLETE and mutator labels without per-point stdout remain unchanged.',
                    'Ignored tests and all existing acceptance boundaries remain unclaimed.'],
    'reranRust': False,
    'issue59State': 'open',
}
(out / 'FINAL-AUDIT.json').write_text(json.dumps(final, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'verdict': final['verdict'], 'nativeSourceChain': 'PASS', 'initialFailurePreserved': True,
                  'unsupportedSyntheticSourceInferenceWithdrawn': True}, ensure_ascii=False))
