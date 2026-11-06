"""Execute only the root-authorized approved six points after the valid current-product baseline."""
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
from review import HEAD, O, review, sha

E = Path(__file__).resolve().parent
W = O.parents[5]
DRIVER = json.loads((O / 'commands/approved.baseline.json').read_text())
WORKER = Path(DRIVER['cwd'])
MANIFEST = json.loads((O / 'source-manifest.json').read_text())
ROWS = [row for row in json.loads((O / 'source-map.json').read_text())['rows'] if row['scope'] == 'approved']
assert [row['id'] for row in ROWS] == ['a01-answer_approval-1074', 'a02-authorize_tool-2097', 'a04-authorize_tool-2098', 'a05-approve_access-2186', 'a06-ask_user-2205', 'a07-await_decision-2232']
BASE_REVIEW = json.loads((E / 'baseline.review.json').read_text())
assert BASE_REVIEW['measurement_decision'] == 'PASS' and all(BASE_REVIEW['checks'].values())
assert BASE_REVIEW['receipt_sha256'] == sha(O / 'runs/approved/baseline/receipt.json')
ENV = os.environ.copy()
ENV.update(json.loads(Path(DRIVER['environment_file']).read_text()))
ENV['PATH'] = DRIVER['inherited_PATH_prefix'] + ENV.get('PATH', '')


def now():
    return datetime.datetime.now(datetime.timezone.utc).isoformat()


def save(name, value):
    path = E / name
    assert not path.exists(), 'preserve original execution artifact: ' + name
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n')


def head():
    return subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=WORKER, text=True).strip()


def gate(name):
    assert head() == HEAD, 'HEAD drift'
    assert 'DURIO_TEST_SUPERVISOR' not in ENV, 'supervisor binary override forbidden'
    for file, expected in MANIFEST['worker_files'].items():
        assert sha(WORKER / file) == expected, file
    for file, expected in MANIFEST['added_helper'].items():
        assert sha(WORKER / file) == expected, file
    assert sha(O / 'command.py') == sha(WORKER / '.measurement-ordinary/command.py')
    assert sha(O / 'runtime-manifest.json') == sha(WORKER / '.measurement-ordinary/runtime-manifest.json')
    runtime = json.loads((O / 'runtime-manifest.json').read_text())
    for file, expected in runtime['files'].items():
        assert sha(file) == expected, file
    v = os.statvfs(WORKER)
    available = v.f_bavail * v.f_frsize
    save(name + '.gate.json', {'checked_at': now(), 'head': head(), 'available_bytes': available, 'available_GiB': available / 1024**3, 'source_fixture_runtime_hashes_match': True, 'environment_sha256': sha(O / 'environment.json'), 'PATH_sha256': hashlib.sha256(ENV['PATH'].encode()).hexdigest()})
    assert available >= 5 * 1024**3, 'disk below 5GiB; no next run'


def run(name, mutant):
    plan = O / ('plans/approved.mutant.json' if mutant else 'plans/approved.baseline.json')
    output = O / 'runs/approved' / name
    assert not output.exists(), 'preserve original run output'
    argv = DRIVER['argv'][:2] + ['run', str(plan), str(output)]
    with (E / (name + '.runner.stdout.txt')).open('x') as out, (E / (name + '.runner.stderr.txt')).open('x') as err:
        process = subprocess.Popen(argv, cwd=WORKER, env=ENV, stdout=out, stderr=err)
        save(name + '.launch.json', {'started_at': now(), 'driver_pid': process.pid, 'argv': argv, 'cwd': str(WORKER), 'head': head()})
        print(json.dumps({'started': name, 'driver_pid': process.pid, 'at': now()}, ensure_ascii=False), flush=True)
        code = process.wait()
    save(name + '.driver-complete.json', {'exit_code': code, 'ended_at': now()})
    return code


completed = []
sequence = {'authorized_points': [r['id'] for r in ROWS], 'head': HEAD, 'baseline_receipt_sha256': BASE_REVIEW['receipt_sha256'], 'started_at': now(), 'status': 'RUNNING'}
try:
    for row in ROWS:
        name = row['id']
        gate(name)
        source = WORKER / row['file']
        original = source.read_bytes()
        a, b = row['current_byte_range']
        assert original[a:b].decode() == row['original_token']
        changed = original[:a] + row['replacement_token'].encode() + original[b:]
        diff = ''.join(difflib.unified_diff(original.decode().splitlines(True), changed.decode().splitlines(True), fromfile='a/' + row['file'], tofile='b/' + row['file']))
        assert hashlib.sha256(diff.encode()).hexdigest() == row['mutant_diff_sha256']
        (E / (name + '.applied.diff')).write_text(diff)
        save(name + '.source.json', {'file': row['file'], 'before_sha256': hashlib.sha256(original).hexdigest(), 'mutant_sha256': hashlib.sha256(changed).hexdigest(), 'byte_range': [a, b], 'original': row['original_token'], 'replacement': row['replacement_token'], 'diff_sha256': hashlib.sha256(diff.encode()).hexdigest(), 'applied_at': now()})
        try:
            source.write_bytes(changed)
            os.utime(source, None)
            assert source.read_bytes() == changed
            driver_code = run(name, True)
        finally:
            source.write_bytes(original)
            os.utime(source, None)
            save(name + '.source-restored.json', {'restored_at': now(), 'file': row['file'], 'sha256': sha(source), 'matches_original': source.read_bytes() == original, 'head': head()})
        assert source.read_bytes() == original
        report = O / 'runs/approved' / (name + '.report.json')
        assert not report.exists()
        argv = DRIVER['argv'][:2] + ['compare', str(O / 'comparisons' / (name + '.json')), str(report)]
        comparison = subprocess.run(argv, cwd=WORKER, env=ENV, capture_output=True, text=True)
        (E / (name + '.compare.stdout.txt')).write_text(comparison.stdout)
        (E / (name + '.compare.stderr.txt')).write_text(comparison.stderr)
        save(name + '.compare-process.json', {'exit_code': comparison.returncode, 'argv': argv, 'completed_at': now()})
        result = review(name, report)
        completed.append({'id': name, 'measurement_decision': result['measurement_decision'], 'receipt_sha256': result['receipt_sha256'], 'report_sha256': result['report_sha256'], 'source_restored': True, 'driver_exit_code': driver_code})
        print(json.dumps(completed[-1], ensure_ascii=False), flush=True)
        if result['measurement_decision'] != 'KILLED':
            sequence['status'] = 'STOPPED_ON_' + result['measurement_decision']
            break
    else:
        gate('restored')
        run('restored', False)
        restored = review('restored')
        sequence['restored_measurement'] = restored['measurement_decision']
        sequence['restored_receipt_sha256'] = restored['receipt_sha256']
        sequence['status'] = 'COMPLETE' if restored['measurement_decision'] == 'PASS' else 'RESTORED_INVALID'
except BaseException as error:
    sequence['status'] = 'EXECUTION_DRIVER_INVALID'
    sequence['exception_type'] = type(error).__name__
    sequence['exception'] = str(error)
    raise
finally:
    sequence['completed'] = completed
    sequence['ended_at'] = now()
    sequence['head_after'] = head()
    sequence['all_worker_sources_restored'] = all(sha(WORKER / f) == expected for f, expected in MANIFEST['worker_files'].items())
    save('sequence-complete.json', sequence)
    print(json.dumps(sequence, ensure_ascii=False), flush=True)
