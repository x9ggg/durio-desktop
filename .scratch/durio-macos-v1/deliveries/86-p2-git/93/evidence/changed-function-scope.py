"""Bind CRAP rows to changed product function bytes from the ticket's actual base."""
from pathlib import Path
import hashlib
import json
import re
import subprocess
import sys

from crapper.discover import language_of
from crapper.languages import functions_in_file

ROOT = Path('/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging')
OUT = Path('/Users/nineofour/Durio-artifacts/p2-git-86/93')
BASE = '4541715f4f0ee3c176d297c80b6c63fef9c9fe9b'


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def functions(source, path, language):
    data = source.encode()
    rows = {}
    for fn in functions_in_file(language, source, path, str(ROOT)):
        raw = data[fn.start_byte:fn.end_byte] if fn.start_byte >= 0 else '\n'.join(source.splitlines()[fn.start_line-1:fn.end_line]).encode()
        rows[(fn.namespace, fn.name)] = (fn, raw)
    return rows


files = set(git('diff', '--name-only', BASE).decode().splitlines())
files.update(git('ls-files', '--others', '--exclude-standard').decode().splitlines())
metrics = {}
for name, namespace, complexity, coverage, crap in re.findall(r':name "([^"]+)", :namespace "([^"]+)", :complexity ([\d.]+), :coverage ([\d.]+), :crap ([\d.]+)', (ROOT/'.metrics/crap.edn').read_text()):
    metrics[(namespace, name)] = {'complexity': float(complexity), 'coverage': float(coverage), 'crap': float(crap)}

changed, unchanged = [], []
for path in sorted(files):
    if not path.startswith(('apps/', 'crates/', 'packages/')) or any(x in path for x in ['/tests/', '/tests.rs', '_tests.rs', '.test.', '.spec.']):
        continue
    file = ROOT/path
    language = language_of(file)
    if not file.is_file() or language is None:
        continue
    current = file.read_text()
    old = subprocess.run(['git', 'show', f'{BASE}:{path}'], cwd=ROOT, capture_output=True)
    previous = functions(old.stdout.decode() if old.returncode == 0 else '', path, language)
    for key, (fn, raw) in functions(current, path, language).items():
        same = key in previous and previous[key][1] == raw
        row = {'path': path, 'namespace': key[0], 'name': key[1], 'line': fn.start_line, 'endLine': fn.end_line,
               'sourceSha256': hashlib.sha256(file.read_bytes()).hexdigest(),
               'functionSha256': hashlib.sha256(raw).hexdigest(), 'base': BASE,
               'metric': metrics.get(key)}
        (unchanged if same else changed).append(row)

result = {'changed': changed, 'unchanged': unchanged, 'metricRowsMissing': [r for r in changed if r['metric'] is None],
          'atOrAboveTen': [r for r in changed if r['metric'] and r['metric']['crap'] >= 10]}
target = OUT/(sys.argv[1] if len(sys.argv) > 1 else 'changed-functions-draft.json')
target.write_text(json.dumps(result, ensure_ascii=False, indent=2)+'\n')
print(json.dumps({'changed': len(changed), 'unchanged': len(unchanged), 'missing': [(r['namespace'],r['name']) for r in result['metricRowsMissing']], 'atOrAboveTen': [(r['namespace'],r['name'],r['metric']['crap']) for r in result['atOrAboveTen']]}))
