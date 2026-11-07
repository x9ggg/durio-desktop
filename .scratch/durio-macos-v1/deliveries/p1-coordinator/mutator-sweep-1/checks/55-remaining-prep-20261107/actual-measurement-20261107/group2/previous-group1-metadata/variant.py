"""Apply one recorded token, or restore the exact recorded baseline bytes. Never runs Rust."""
import hashlib
import json
import os
from pathlib import Path
import sys


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def main():
    bound, action, point_id = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3]
    assert action in ['apply', 'restore'] and point_id in ['a66', 'a79']
    binding = json.loads((bound / 'binding.pre-commit.json').read_text())
    worker = Path(binding['worker'])
    row = next(row for row in json.loads((bound / 'source-map.json').read_text())['rows'] if row['id'] == point_id)
    path = worker / row['file']
    baseline = (bound / 'sources/after' / row['file']).read_bytes()
    assert not path.is_symlink() and sha(baseline) == row['file_sha256']
    start, end = row['byte_start'], row['byte_end']
    assert baseline[start:end] == row['original'].encode()
    mutant = baseline[:start] + row['replacement'].encode() + baseline[end:]
    assert sha(mutant) == row['mutant_file_sha256']
    current = path.read_bytes()
    assert current == (baseline if action == 'apply' else mutant), 'preserve unexpected current source; no reset'
    expected = mutant if action == 'apply' else baseline
    path.write_bytes(expected); os.utime(path, None)
    assert path.read_bytes() == expected
    print(json.dumps({'action': action, 'point': point_id, 'worker': str(worker), 'file': row['file'],
        'sha256': sha(expected), 'mtime_ns': path.stat().st_mtime_ns, 'rust_run': False}))


if __name__ == '__main__':
    main()
