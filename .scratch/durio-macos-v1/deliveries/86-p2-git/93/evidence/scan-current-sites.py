"""Bind actual mutator sites to changed code, preserving exact unchanged-site evidence."""
from pathlib import Path
import difflib
import hashlib
import json
import re
import subprocess
from crapper.discover import language_of
from crapper.languages import functions_in_file

ROOT = Path('/Users/nineofour/Durio-desktop/.claude/worktrees/93-panel-git-operations-init-and-staging')
OUT = Path('/Users/nineofour/Durio-artifacts/p2-git-86/93')
BASE = '4541715f4f0ee3c176d297c80b6c63fef9c9fe9b'


def sha(data):
    return hashlib.sha256(data).hexdigest()


files = set(subprocess.check_output(['git', 'diff', '--name-only', BASE], cwd=ROOT, text=True).splitlines())
files.update(subprocess.check_output(['git', 'ls-files', '--others', '--exclude-standard'], cwd=ROOT, text=True).splitlines())
changed, unchanged, fixtures = [], [], []
sources = {}
for source in sorted(files):
    path = ROOT / source
    if not source.startswith(('apps/', 'crates/', 'packages/')) or not path.is_file():
        continue
    if any(marker in source for marker in ['/tests/', '/tests.rs', '_tests.rs', '.test.']):
        continue
    language = language_of(path)
    if language is None:
        continue
    current = path.read_text()
    old = subprocess.run(['git', 'show', f'{BASE}:{source}'], cwd=ROOT, capture_output=True)
    previous = old.stdout.decode() if old.returncode == 0 else ''
    current_functions = list(functions_in_file(language, current, source, str(ROOT)))
    previous_functions = {(fn.namespace, fn.name): fn for fn in functions_in_file(language, previous, source, str(ROOT))}
    before_lines, after_lines = previous.splitlines(keepends=True), current.splitlines(keepends=True)
    mappings = {}
    for fn in current_functions:
        prior = previous_functions.get((fn.namespace, fn.name))
        if prior is None:
            continue
        a = before_lines[prior.start_line - 1:prior.end_line]
        b = after_lines[fn.start_line - 1:fn.end_line]
        mapping = {}
        for block in difflib.SequenceMatcher(a=a, b=b, autojunk=False).get_matching_blocks():
            for offset in range(block.size):
                mapping[fn.start_line + block.b + offset] = prior.start_line + block.a + offset
        mappings[(fn.namespace, fn.name)] = mapping
    scan = subprocess.check_output(['mutator', '--scan', source], cwd=ROOT, text=True)
    (OUT / ('scan-final-' + source.replace('/', '__') + '.txt')).write_text(scan)
    sources[source] = {'currentSha256': sha(current.encode()), 'baseSha256': sha(previous.encode())}
    for line, mutation, tool_name in re.findall(r':(\d+) (.*?)  \[defn-?/([^]]+)\]', scan):
        line = int(line)
        owners = [fn for fn in current_functions if fn.start_line <= line <= fn.end_line]
        owner = min(owners, key=lambda fn: fn.end_line - fn.start_line) if owners else None
        row = {'source': source, 'line': line, 'mutation': mutation, 'toolFunction': tool_name,
               'function': None if owner is None else [owner.namespace, owner.name]}
        if '/test_support' in source or (owner and ('::tests' in owner.namespace or owner.name.endswith('_for_test'))):
            row['reason'] = 'test-only fixture or cfg(test) helper, outside product mutation scope'
            fixtures.append(row)
            continue
        base_line = mappings.get((owner.namespace, owner.name), {}).get(line) if owner else None
        if base_line is not None:
            before = before_lines[base_line - 1]
            after = after_lines[line - 1]
            assert before == after
            row.update({'baseLine': base_line, 'lineSha256': sha(after.encode()),
                        'reason': 'identical whole source line in the same AST-owned function at the fixed base'})
            unchanged.append(row)
        else:
            changed.append(row)
result = {'base': BASE, 'sources': sources, 'changed': changed, 'unchanged': unchanged, 'testOnly': fixtures}
(OUT / 'mutation-current-sites.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'changed': len(changed), 'unchanged': len(unchanged), 'testOnly': len(fixtures),
                  'changedTsx': [row for row in changed if row['source'].endswith('.tsx')]}))
