"""Prepare and release a group using root's immutable lease and read-only resource checks."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sys


OUT = Path(__file__).resolve().parent
EXECUTION = OUT.parent
BOUND = EXECUTION.parent
META = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2-preflight-1')
ISSUED = META / 'root-authorized-next3-20261107-1'
CASES = ('wire-second', 'wire-repeat-first', 'wire-total-decision')


def read(path):
    return json.loads(path.read_bytes())


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def save(path, raw):
    with path.open('xb') as stream:
        stream.write(raw)


def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, indent=2) + '\n').encode()


def report(path, value):
    save(path, json_bytes(value))
    print(json.dumps(value, ensure_ascii=False))


def atomic(path, raw, stage):
    pending = path.with_name(path.name + '.' + stage + '.tmp')
    save(pending, raw)
    os.replace(pending, path)
    assert path.read_bytes() == raw


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def issued(case):
    index = read(ISSUED / 'issued-index.json')
    assert [item['case'] for item in index] == list(CASES)
    row = index[CASES.index(case)]
    path = ISSUED / (case + '.json')
    assert str(path) == row['path'] and path.resolve(strict=True) == path
    raw = path.read_bytes()
    assert sha(raw) == row['sha256']
    lease = json.loads(raw)
    assert lease['expires_at_utc'] == row['expires_at_utc'] == '2026-11-07T04:14:45.636248Z'
    if case == 'wire-second':
        assert row['sha256'] == 'a210ed91fa592d12ee36e38c7e8c62664a68b2c33004ac4fcc2a38a9b008585e'
    assert lease['semantic_scope_sha256'] == row['scope_sha256']
    return raw


def directory(case):
    return OUT / case


def observe(case, stage):
    lease_raw = issued(case)
    assert (META / 'root-authorization.json').read_bytes() == lease_raw
    probe = load_module('verified_resource_probe', EXECUTION / 'wire-first/window-evidence-1/resource_probe.py')
    probe.EXPECTED_LEASE_SHA = sha(lease_raw)
    info = probe.observe(stage)
    report(directory(case) / (stage + '.json'), info)
    return info


def begin(case):
    before_raw = (META / 'binding.json').read_bytes()
    binding = json.loads(before_raw)
    assert binding['runtime_authorized'] is False
    assert sha(before_raw) == read(META / 'sealed.json')['binding_sha256']
    assert before_raw == (EXECUTION / 'wire-first/window-evidence-1/sealed-false-binding.json').read_bytes()
    archive = directory(case)
    archive.mkdir()
    raw = issued(case)
    active = META / 'root-authorization.json'
    index = CASES.index(case)
    if index:
        previous = CASES[index - 1]
        assert read(directory(previous) / 'gate-deactivated.json')['runtime_authorized'] is False
        assert active.read_bytes() == issued(previous)
        atomic(active, raw, case)
    assert active.read_bytes() == raw
    save(archive / 'root-authorization.raw.json', raw)
    save(archive / 'sealed-false-binding.json', before_raw)
    scope_raw = (META / 'scopes' / (case + '.json')).read_bytes()
    scope = json.loads(scope_raw)
    scope_sha = sha(scope_raw)
    assert scope_sha == binding['semantic_scope_files'][case]
    authorization = load_module('root_lease_validation', META / 'authorization.py')
    [fqn] = scope['authorized_fqns']
    semantic_sha = authorization.validate(json.loads(raw), scope, scope_sha, binding, fqn, 'baseline', binding['worker_head'])
    observed = observe(case, 'before-baseline')
    assert observed['build_allowed'] and observed['runtime_authorized_at_observation'] is False
    gate = archive / 'before-baseline.json'
    binding.update({'runtime_authorized': True, 'root_scope_reviewed': True,
        'compiler_cache_preflight': {'path': str(gate), 'sha256': sha(gate.read_bytes())}})
    active_binding = json_bytes(binding)
    save(archive / 'activated-binding.json', active_binding)
    atomic(META / 'binding.json', active_binding, case + '.activation')
    report(archive / 'gate-activated.json', {'case': case, 'runtime_authorized': True, 'worker_head': binding['worker_head'],
        'lease_sha256': sha(raw), 'semantic_sha256': semantic_sha, 'scope_sha256': scope_sha,
        'active_binding_sha256': sha(active_binding), 'receipt_head': observed['head']})


def close(case):
    archive = directory(case)
    active = (archive / 'activated-binding.json').read_bytes()
    restored = (archive / 'sealed-false-binding.json').read_bytes()
    assert (META / 'binding.json').read_bytes() == active
    assert (META / 'root-authorization.json').read_bytes() == issued(case)
    assert json.loads(restored)['runtime_authorized'] is False
    atomic(META / 'binding.json', restored, case + '.deactivation')
    report(archive / 'gate-deactivated.json', {'case': case, 'runtime_authorized': False,
        'sealed_false_binding_sha256': sha(restored), 'activated_binding_sha256': sha(active),
        'raw_lease_unchanged_sha256': sha(issued(case))})


if __name__ == '__main__':
    action, case = sys.argv[1:]
    assert case in CASES
    if action == 'begin':
        begin(case)
    elif action == 'close':
        close(case)
    elif action == 'release':
        info = observe(case, 'release')
        assert info['resources_clear'] and info['runtime_authorized_at_observation'] is False
    else:
        raise ValueError(action)
