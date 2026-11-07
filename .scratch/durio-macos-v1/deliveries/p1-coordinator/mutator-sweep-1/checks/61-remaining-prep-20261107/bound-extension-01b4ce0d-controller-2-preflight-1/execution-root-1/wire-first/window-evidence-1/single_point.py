"""Apply or restore one manifest-bound source line in the isolated worker."""

from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import sys


OUT = Path(__file__).resolve().parent
BOUND = OUT.parents[2]
SOURCE = 'apps/desktop/src-tauri/src/run_manager.rs'


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def save(path, raw):
    with path.open('xb') as stream:
        stream.write(raw)


def replace_source(path, raw, mode, action, point):
    pending = path.with_name(f'.wire-first-{point}-{action}.tmp')
    save(pending, raw)
    os.chmod(pending, mode)
    os.replace(pending, path)
    assert path.read_bytes() == raw and stat.S_IMODE(path.lstat().st_mode) == mode


def apply_patch(original, raw_patch):
    head, tail, hunk, *edits = raw_patch.splitlines(keepends=True)
    assert head == f'--- a/{SOURCE}\n'.encode() and tail == f'+++ b/{SOURCE}\n'.encode()
    matched = re.fullmatch(rb'@@ -(\d+),(\d+) \+(\d+),(\d+) @@\n', hunk)
    old_start, old_count, new_start, new_count = map(int, matched.groups())
    assert old_start == new_start and old_count == new_count
    assert all(line[:1] in {b' ', b'-', b'+'} for line in edits)
    assert sum(line.startswith(b'-') for line in edits) == sum(line.startswith(b'+') for line in edits) == 1
    old = [line[1:] for line in edits if not line.startswith(b'+')]
    new = [line[1:] for line in edits if not line.startswith(b'-')]
    lines = original.splitlines(keepends=True)
    first = old_start - 1
    assert len(old) == len(new) == old_count and lines[first:first + old_count] == old
    return b''.join([*lines[:first], *new, *lines[first + old_count:]])


def main(action, point):
    assert action in {'apply', 'restore'} and point in {'rm52', 'rm54'}
    binding = json.loads((OUT / 'activated-binding.json').read_bytes())
    worker = Path(binding['worker_path'])
    meta = Path(binding['metadata_path'])
    manifest = json.loads((meta / 'source-manifest.json').read_bytes())
    assert sha((meta / 'source-manifest.json').read_bytes()) == binding['source_manifest_sha256']
    target = worker / SOURCE
    assert target.resolve(strict=True) == target and stat.S_ISREG(target.lstat().st_mode)
    current = target.read_bytes()
    mode = stat.S_IMODE(target.lstat().st_mode)
    baseline = manifest['after'][SOURCE]
    assert mode == baseline['mode']
    expected_mutant = manifest['variants'][point][SOURCE]
    backup = OUT / 'run_manager.rs.baseline'
    record = {'point': point, 'target': str(target), 'before_sha256': sha(current), 'mode': mode}
    if action == 'apply':
        gate = json.loads((OUT / f'before-{point}.json').read_bytes())
        assert gate['build_allowed'] and gate['runtime_authorized_at_observation']
        age = (datetime.now(timezone.utc) - datetime.fromisoformat(gate['time_utc'])).total_seconds()
        assert 0 <= age <= 90 and gate['head'] == binding['worker_head']
        assert (meta / 'binding.json').read_bytes() == (OUT / 'activated-binding.json').read_bytes()
        assert (meta / 'root-authorization.json').read_bytes() == (OUT / 'root-authorization.raw.json').read_bytes()
        assert sha(current) == baseline['sha256']
        if backup.exists():
            assert backup.read_bytes() == current
        else:
            save(backup, current)
        commands = json.loads((BOUND / 'commands.json').read_bytes())
        [entry] = [item for item in commands['comparisons'] if item['point'] == point]
        patch_path = Path(entry['single_patch'])
        raw_patch = patch_path.read_bytes()
        after = apply_patch(current, raw_patch)
        assert sha(after) == expected_mutant
        replace_source(target, after, mode, action, point)
        record.update({'state': 'EXACT_SINGLE_POINT_APPLIED', 'patch': str(patch_path), 'patch_sha256': sha(raw_patch)})
    else:
        assert sha(current) == expected_mutant
        after = backup.read_bytes()
        assert sha(after) == baseline['sha256']
        replace_source(target, after, mode, action, point)
        for name, expected in manifest['after'].items():
            file = worker / name
            info = file.lstat()
            assert stat.S_ISREG(info.st_mode) and stat.S_IMODE(info.st_mode) == expected['mode'], name
            assert info.st_size == expected['bytes'] and sha(file.read_bytes()) == expected['sha256'], name
        record.update({'state': 'EXACT_BASELINE_BYTES_AND_MODES_RESTORED', 'source_files_verified': len(manifest['after']),
            'baseline_pass_reference': str(OUT.parent / 'baseline.audit.json'),
            'restored_test_reexecuted': False})
    record.update({'after_sha256': sha(after), 'time_utc': datetime.now(timezone.utc).isoformat()})
    save(OUT / f'{point}.{action}.json', (json.dumps(record, indent=2) + '\n').encode())
    print(json.dumps(record, indent=2))


if __name__ == '__main__':
    main(*sys.argv[1:])
