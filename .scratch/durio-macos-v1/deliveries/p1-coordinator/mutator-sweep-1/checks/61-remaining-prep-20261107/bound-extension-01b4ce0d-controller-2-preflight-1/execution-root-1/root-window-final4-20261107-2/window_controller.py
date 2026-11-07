"""Resume four unchanged scopes using the newly issued root lease bytes."""

import hashlib
import importlib.util
import json
from pathlib import Path
import sys


OUT = Path(__file__).resolve().parent
PAUSED = OUT.parent / 'root-window-remaining7-20261107-1'
META = Path('/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2-preflight-1')
ISSUED = META / 'root-authorized-final4-20261107-2'
INDEX_SHA = '1020010b512b2397e58b5ebfb7827e4ee7bcb6ea1abc27c71d88fa6f2a49491b'
FIRST_SHA = 'eb91df11e51da819e4035a52f27ce7ae69b8fa0f51d73190f8ef69763759c394'
EXPIRY = '2026-11-07T05:36:57.915533Z'


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


prior = load('paused_window_controller', PAUSED / 'window_controller.py')
control = prior.control
control.OUT = OUT
control.CASES = tuple(prior.templates)[3:]
assert control.CASES == ('wire-nonread-edit', 'F4-two-edit-runs', 'F3-pause-result', 'F5-halted-edit-result')
assert sum(len(prior.templates[case]['variants']) - 1 for case in control.CASES) == 8


def issued(case):
    index_raw = (ISSUED / 'issued-index.json').read_bytes()
    assert sha(index_raw) == INDEX_SHA
    index = json.loads(index_raw)
    assert [entry['case'] for entry in index] == list(control.CASES)
    row = index[control.CASES.index(case)]
    path = ISSUED / (case + '.json')
    assert path.resolve(strict=True) == path and str(path) == row['path']
    raw = path.read_bytes()
    assert sha(raw) == row['sha256']
    if case == control.CASES[0]:
        assert sha(raw) == FIRST_SHA
    lease = json.loads(raw)
    assert lease['expires_at_utc'] == row['expires_at_utc'] == EXPIRY
    assert lease['semantic_scope_sha256'] == row['scope_sha256']
    template_info = prior.templates[case]['template']
    template_raw = Path(template_info['path']).read_bytes()
    assert sha(template_raw) == template_info['sha256']
    template = json.loads(template_raw)
    dynamic = {'runtime_authorized', 'exclusive_target_window', 'window_id', 'issued_at_utc', 'expires_at_utc'}
    assert {k:v for k,v in lease.items() if k not in dynamic} == {k:v for k,v in template.items() if k not in dynamic}
    assert lease['runtime_authorized'] is True and lease['exclusive_target_window'] is True
    return raw


control.issued = issued
sys.modules['group_control'] = control
points = load('resumed_point_control', prior.PREVIOUS / 'point_control.py')


def archive_handoff():
    index = (ISSUED / 'issued-index.json').read_bytes()
    assert sha(index) == INDEX_SHA
    original = (ISSUED / 'previous-completed-original-lease.json').read_bytes()
    assert original == (PAUSED / 'F2-choice/root-authorization.raw.json').read_bytes()
    closed = (ISSUED / 'previous-closed-lease.json').read_bytes()
    closed_fields = json.loads(closed)
    assert closed_fields['runtime_authorized'] is False and closed_fields['exclusive_target_window'] is False
    control.save(OUT / 'root-issued-index.json', index)
    control.save(OUT / 'previous-completed-original-lease.json', original)
    control.save(OUT / 'previous-closed-lease.json', closed)


if __name__ == '__main__':
    action, case, *rest = sys.argv[1:]
    assert case in control.CASES
    if action == 'begin':
        assert not rest
        if case == control.CASES[0]:
            archive_handoff()
        control.begin(case)
    elif action == 'close':
        assert not rest
        control.close(case)
    elif action == 'release':
        assert not rest
        report = control.observe(case, 'release')
        assert report['resources_clear'] and report['runtime_authorized_at_observation'] is False
    else:
        assert action == 'run'
        [stage] = rest
        sys.modules['window_controller'] = sys.modules[__name__]
        runner = load('resumed_one_plan', PAUSED / 'run_one.py')
        raise SystemExit(runner.main(action, case, stage))
