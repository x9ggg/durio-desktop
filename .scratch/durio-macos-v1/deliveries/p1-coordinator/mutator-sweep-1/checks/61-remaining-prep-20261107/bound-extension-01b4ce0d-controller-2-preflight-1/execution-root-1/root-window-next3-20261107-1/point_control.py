"""Apply and restore only the one manifest-bound source file for a granted point."""

from datetime import datetime, timezone
import json
from pathlib import Path
import stat
import sys

from group_control import BOUND, CASES, EXECUTION, META, OUT, directory, issued
from group_control import load_module, observe, read, report, save, sha


def verify_baseline(case, lease, binding):
    case_root = EXECUTION / case
    audit = read(case_root / 'baseline.audit.json')
    receipt = case_root / 'baseline-1/receipt.json'
    assert audit['state'] == 'RESOURCE_VALID' and audit['test_verdict'] == 'PASS'
    assert audit['variant'] == 'baseline' and audit['receipt_sha256'] == sha(receipt.read_bytes())
    assert audit['artifact']['sha256'] and audit['artifact']['file_identity_unchanged_during_sha']
    assert audit['exact_fqn'] in lease['authorized_fqns']
    assert audit['authorization']['fixed_scope_sha256'] == binding['semantic_scope_files'][case]
    return case_root / 'baseline.audit.json'


def verify_restored(worker, manifest):
    for name, expected in manifest['after'].items():
        path = worker / name
        info = path.lstat()
        assert stat.S_ISREG(info.st_mode) and stat.S_IMODE(info.st_mode) == expected['mode'], name
        assert info.st_size == expected['bytes'] and sha(path.read_bytes()) == expected['sha256'], name


def main(action, case, point):
    assert action in {'apply', 'restore'} and case in CASES
    group = directory(case)
    raw_binding = (group / 'activated-binding.json').read_bytes()
    binding = json.loads(raw_binding)
    assert binding['case_for_point'][point] == case
    lease_raw = issued(case)
    lease = json.loads(lease_raw)
    assert point in lease['authorized_variants']
    manifest_raw = (META / 'source-manifest.json').read_bytes()
    assert sha(manifest_raw) == binding['source_manifest_sha256']
    manifest = json.loads(manifest_raw)
    baseline_variant = manifest['variants']['baseline']
    changed_variant = manifest['variants'][point]
    [source] = [name for name, expected in baseline_variant.items() if changed_variant[name] != expected]
    worker = Path(binding['worker_path'])
    target = worker / source
    assert target.resolve(strict=True) == target and stat.S_ISREG(target.lstat().st_mode)
    original = manifest['after'][source]
    mode = stat.S_IMODE(target.lstat().st_mode)
    assert mode == original['mode'] and original['sha256'] == baseline_variant[source]
    current = target.read_bytes()
    point_driver = load_module('verified_single_point', EXECUTION / 'wire-first/window-evidence-1/single_point.py')
    point_driver.SOURCE = source
    backup = OUT / 'baseline-source-backup' / source
    if source == 'apps/desktop/src-tauri/src/run_manager.rs':
        backup = EXECUTION / 'wire-first/window-evidence-1/run_manager.rs.baseline'
    result = {'point': point, 'case': case, 'target': str(target), 'mode': mode, 'before_sha256': sha(current),
        'exact_baseline_bytes_path': str(backup)}
    if action == 'apply':
        assert (META / 'binding.json').read_bytes() == raw_binding
        assert (META / 'root-authorization.json').read_bytes() == lease_raw
        verify_baseline(case, lease, binding)
        gate = observe(case, 'before-' + point)
        assert gate['build_allowed'] and gate['runtime_authorized_at_observation'] is True
        assert sha(current) == original['sha256']
        if backup.exists():
            assert backup.read_bytes() == current
        else:
            backup.parent.mkdir(parents=True, exist_ok=True)
            save(backup, current)
        patch_root = Path(read(BOUND / 'source-reference.json')['single_point_patch_root'])
        patch_path = patch_root / (point + '.diff')
        patch_raw = patch_path.read_bytes()
        next_bytes = point_driver.apply_patch(current, patch_raw)
        assert sha(next_bytes) == changed_variant[source]
        point_driver.replace_source(target, next_bytes, mode, action, point)
        result.update({'state': 'EXACT_SINGLE_POINT_APPLIED', 'patch': str(patch_path), 'patch_sha256': sha(patch_raw)})
    else:
        assert sha(current) == changed_variant[source]
        next_bytes = backup.read_bytes()
        assert sha(next_bytes) == original['sha256']
        point_driver.replace_source(target, next_bytes, mode, action, point)
        verify_restored(worker, manifest)
        result.update({'state': 'EXACT_BASELINE_BYTES_AND_MODES_RESTORED', 'source_files_verified': len(manifest['after']),
            'baseline_pass_reference': str(verify_baseline(case, lease, binding)), 'restored_test_reexecuted': False})
    result.update({'after_sha256': sha(next_bytes), 'time_utc': datetime.now(timezone.utc).isoformat()})
    report(group / (point + '.' + action + '.json'), result)


if __name__ == '__main__':
    main(*sys.argv[1:])
