"""把 mutator 标签与实际测试/编译/超时事实分开；保留原逐次输出与 SHA。"""
import collections
import difflib
import hashlib
import json
from pathlib import Path
import re

from mutator.functions import sites_in_file
W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
FROZEN = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
attrib = json.loads((FROZEN / 'checks/attrib-1d17fb81.json').read_text())

def body(diff):
    return '\n'.join(diff.splitlines()[2:])

def classify(start, end, raw):
    passed = re.findall(r'^test (.+) \.\.\. ok$', raw, re.M)
    failed = re.findall(r'^test (.+) \.\.\. FAILED$', raw, re.M)
    if end is None:
        verdict = 'RUNNING'
    elif end['timed_out']:
        verdict = 'TIMED_OUT'
    elif end['rc'] < 0:
        verdict = 'SIGNAL'
    elif re.search(r'^error(?:\[E\d+\])?:|could not compile', raw, re.M) and not failed:
        verdict = 'COMPILE_FAILED'
    elif failed:
        verdict = 'TEST_FAILED'
    elif end['rc'] == 0 and passed:
        verdict = 'PASS' if not start.get('diff') else 'SURVIVED'
    else:
        verdict = 'INVALID'
    return verdict, passed, failed

answer = []
for rel in ['apps/desktop/src-tauri/src/restore.rs', 'apps/desktop/src-tauri/src/store/restore.rs', 'apps/desktop/src-tauri/src/host.rs']:
    key = 'store-restore' if '/store/' in rel else Path(rel).stem
    log = O / 'checks' / f'mutator-{key}.jsonl'
    wanted = [s for s in attrib[rel]['sites'] if s['ticket'] == '63']
    if not log.exists():
        answer.append({'file': rel, 'expectedSites': len(wanted), 'status': 'NOT_STARTED'})
        continue
    src = (W / rel).read_bytes()
    expected = []
    duplicate_count = collections.Counter()
    for s in sites_in_file(src.decode(), W / rel, W, rel):
        if s.line not in {s['line'] for s in wanted}:
            continue
        duplicate_count[s.line, s.description] += 1
        changed = src[:s.start] + s.mutant.encode() + src[s.end:]
        diff = ''.join(difflib.unified_diff(src.decode().splitlines(True), changed.decode().splitlines(True), n=0))
        expected.append({'line': s.line, 'mutation': s.description, 'nth': duplicate_count[s.line, s.description],
                         'function': s.name, 'diffBody': body(diff)})
    assert len(expected) == len(wanted), (rel, len(expected), len(wanted))
    events = [json.loads(line) for line in log.read_text().splitlines()]
    ends = {event['id']: event for event in events if event['event'] == 'end'}
    rows = []
    for start in (event for event in events if event['event'] == 'start'):
        end = ends.get(start['id'])
        output = Path(str(log) + '.d') / f"{start['id']}.out"
        raw = output.read_text(errors='replace')
        digest = hashlib.sha256(output.read_bytes()).hexdigest()
        verdict, passed, failed = classify(start, end, raw)
        row = {'id': start['id'], 'verdict': verdict, 'passed': len(passed), 'failedTests': failed,
               'output': str(output.relative_to(W)), 'outputSha256': digest,
               'hashVerified': end is None or digest == end['output_sha256'],
               'budget': {k: start.get(k) for k in ['timeout', 'limit', 'minimum_compile_budget', 'budget_reason']},
               'end': end}
        if start.get('diff'):
            matches = [site for site in expected if site['diffBody'] == body(start['diff'])]
            assert len(matches) == 1, (rel, start, matches)
            row.update({k: v for k, v in matches[0].items() if k != 'diffBody'})
        else:
            row['baseline'] = True
        rows.append(row)
    answer.append({'file': rel, 'expectedSites': len(wanted), 'runs': rows,
                   'counts': dict(collections.Counter(r['verdict'] for r in rows if not r.get('baseline'))),
                   'safetyEvents': [e for e in events if e['event'] not in ['start', 'end']]})
report = {'scope': 'ticket 63 remaining 39+17+2 sites; test failures do not include compilation/timeouts/signals', 'batches': answer}
(O / 'checks/site-matrix-progress.json').write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n')
for a in answer:
    print(a['file'], a.get('counts', a.get('status')), '/', a['expectedSites'], flush=True)
