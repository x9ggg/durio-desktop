"""Read a hash-bound frozen closure by reference; never clones or rewrites it."""
import hashlib
import json
from pathlib import Path


def load(path):
    reference = json.loads(Path(path).read_text())
    raw = Path(reference['base_manifest_path']).read_bytes()
    assert hashlib.sha256(raw).hexdigest() == reference['base_manifest_sha256']
    inherited = json.loads(raw)
    assert inherited['frozen_root'] == reference['frozen_root']
    inherited['files'] = {**inherited['files'], **reference['external_source_files']}
    inherited['links'] = [*inherited['links'], *reference['new_worker_links']]
    inherited['reference'] = reference
    return inherited
