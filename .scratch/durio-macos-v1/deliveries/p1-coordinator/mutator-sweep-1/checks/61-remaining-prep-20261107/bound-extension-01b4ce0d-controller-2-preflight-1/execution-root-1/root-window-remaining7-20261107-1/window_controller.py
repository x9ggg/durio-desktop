"""Reuse the audited group and point controls with the seven root-issued leases."""

import hashlib
import importlib.util
import json
from pathlib import Path
import sys


OUT = Path(__file__).resolve().parent
PREVIOUS = OUT.parent / 'root-window-next3-20261107-1'
META = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2-preflight-1')
ISSUED = META / 'root-authorized-remaining7-20261107-1'
INDEX_SHA = '01a272953cc31b370c2d327cc172a948ddb65c30b6fca3a4bc58266a72954696'
FIRST_SHA = '85dd30fa9412abb13a553721a0e3d50a24c461972abcb301a4cb586e7c421ce3'
EXPIRY = '2026-11-07T05:22:19.215041Z'
STATIC_INDEX = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/remaining-7-lease-prep-20261107-1/scope-index.json')


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


control = load('prior_group_control', PREVIOUS / 'group_control.py')
static = json.loads(STATIC_INDEX.read_bytes())
templates = {entry['case']: entry for entry in static['groups']}
assert len(templates) == 7 and sum(len(item['variants']) - 1 for item in templates.values()) == 12
control.OUT = OUT
control.CASES = tuple(templates)
control.ISSUED = ISSUED


def issued(case):
    index_raw = (ISSUED / 'issued-index.json').read_bytes()
    assert sha(index_raw) == INDEX_SHA
    index = json.loads(index_raw)
    assert [item['case'] for item in index] == list(control.CASES)
    row = index[control.CASES.index(case)]
    path = ISSUED / (case + '.json')
    assert path.resolve(strict=True) == path and str(path) == row['path']
    raw = path.read_bytes()
    assert sha(raw) == row['sha256']
    if case == control.CASES[0]:
        assert sha(raw) == FIRST_SHA
    lease = json.loads(raw)
    assert lease['expires_at_utc'] == row['expires_at_utc'] == EXPIRY
    template_info = templates[case]['template']
    template_raw = Path(template_info['path']).read_bytes()
    assert sha(template_raw) == template_info['sha256']
    template = json.loads(template_raw)
    assert list(lease) == list(template)
    dynamic = {'runtime_authorized', 'exclusive_target_window', 'window_id', 'issued_at_utc', 'expires_at_utc'}
    assert {k:v for k,v in lease.items() if k not in dynamic} == {k:v for k,v in template.items() if k not in dynamic}
    assert lease['runtime_authorized'] is True and lease['exclusive_target_window'] is True
    assert lease['semantic_scope_sha256'] == row['scope_sha256']
    return raw


control.issued = issued
sys.modules['group_control'] = control
points = load('prior_point_control', PREVIOUS / 'point_control.py')


def archive_root_handoff():
    raw = (ISSUED / 'issued-index.json').read_bytes()
    assert sha(raw) == INDEX_SHA
    control.save(OUT / 'root-issued-index.json', raw)
    previous_raw = (ISSUED / 'previous-completed-original-lease.json').read_bytes()
    assert previous_raw == (PREVIOUS / 'wire-total-decision/root-authorization.raw.json').read_bytes()
    closed = (ISSUED / 'previous-closed-lease.json').read_bytes()
    closed_fields = json.loads(closed)
    assert closed_fields['runtime_authorized'] is False and closed_fields['exclusive_target_window'] is False
    control.save(OUT / 'previous-completed-original-lease.json', previous_raw)
    control.save(OUT / 'previous-closed-lease.json', closed)


if __name__ == '__main__':
    action, case, *arguments = sys.argv[1:]
    assert case in control.CASES
    if action == 'begin':
        assert not arguments
        if case == control.CASES[0]:
            archive_root_handoff()
        control.begin(case)
    elif action == 'close':
        assert not arguments
        control.close(case)
    elif action == 'release':
        assert not arguments
        status = control.observe(case, 'release')
        assert status['resources_clear'] and status['runtime_authorized_at_observation'] is False
    else:
        [point] = arguments
        points.main(action, case, point)
