# 本轮（d8b8edea..HEAD）非测试 Rust 行的票号归属与变异位置。
# 用法：python3 attrib.py OUT.json   （cwd = worktree）
import subprocess, re, json, sys, collections
from pathlib import Path
from mutator.functions import sites_in_file
PIN = "1d17fb81b577c2037f75a1b58d2f0882b292b362"
BASE = 'd8b8edea'
def g(*a): return subprocess.run(['git', *a], capture_output=True, text=True, check=True).stdout
COORD = {  # 非票号分支（协调者修复分支）
  '32a68d47': 'coord:fix-setup-crap', '66ddaabb': 'coord:gateway-log-flush', '2ee85347': 'coord:gateway-shutdown-log',
  '025bc70b': 'coord:supervisor-stop-flake', 'f7c2f87e': 'coord:supervisor-stop-flake', '2befac8c': 'coord:supervisor-stop-flake',
  'a7cd1ca3': 'coord:supervisor-stop-flake', '9a519748': 'coord:pause-flake', 'c93ea168': 'coord:flakes-2', '85a3a812': 'coord:load-flakes',
}
# 由分支后继 docs(NN) 推得（见 README「归属」）
TICKET = {'eb48da53':'67','2f4ebc90':'68','cfac6631':'68','76b1eefc':'67','3ad220b9':'67','42e60dae':'67','43102f74':'61','fae5f3d4':'61',
 '7096b130':'64','3753b9ce':'64','8e93594d':'64','6dfb1342':'64','1ae25c57':'64','9b826429':'63','ffa043b2':'64','fa5887a9':'63','c3f13c3e':'64',
 '13d1c63b':'59','7164ee38':'59','cc5a1b06':'60','9e3b5ce7':'60','63d9c8a5':'59','a3c82d38':'59','57f8de58':'58','1debd1c2':'58','6c597082':'60',
 '8b4fb4e3':'60','fe7e84e2':'57','11dc5e27':'57','e762715d':'57','88b563b1':'56','6814626c':'62','c5ba33d2':'52','b03a0323':'62','5d02b49b':'56',
 'ce7e289b':'52','f05d322b':'55','5a57ba8f':'51','14e5c6ea':'55','5ddccae5':'69','e0708541':'69','ae0ea6c4':'50','6157146b':'53','b5510963':'53',
 '4c60415c':'50','81edd161':'54','fda4e8d0':'54','be9c1279':'54','d511238f':'51','eb41a77c':'52','12f9979b':'50'}
p1 = set(g('rev-list', f'{BASE}..HEAD').split())
subj = {h[:8]: s for h, s in (l.split(' ', 1) for l in g('log', '--format=%H %s', f'{BASE}..HEAD').splitlines())}
def ticket(c):
    c = c[:8]
    if c in COORD: return COORD[c]
    if c in TICKET: return TICKET[c]
    m = re.search(r'into (?:ticket (\d\d)|(.*))$', subj[c])
    if subj[c].startswith('merge') and m: return m.group(1) or 'coord-merge:' + m.group(2)
    m = re.search(r'\((\d\d)\)', subj[c])
    return m.group(1) if m else 'UNMAPPED:' + c + ' ' + subj[c]
files = [f for f in g('diff', '--name-only', '--diff-filter=AM', f'{BASE}..HEAD', '--', '*.rs').split()
         if not re.search(r'(^|/)tests?(/|\.rs$)|_tests\.rs$|/tests/|test_support', f) and f.endswith('.rs')]
out = {}
for f in files:
    lines = g('show', f'{PIN}:{f}').split('\n')
    # 排除 #[cfg(test)] 内联模块
    test_lines = set(); i = 0
    while i < len(lines):
        if lines[i].strip().startswith('#[cfg(test)]'):
            j = i + 1
            while j < len(lines) and lines[j].strip().startswith('#['): j += 1
            if j < len(lines) and '{' in lines[j]:
                depth = 0
                for k in range(j, len(lines)):
                    depth += lines[k].count('{') - lines[k].count('}')
                    test_lines.add(k + 1)
                    if depth == 0: break
                for k in range(i, j): test_lines.add(k + 1)
                i = k + 1; continue
            test_lines.add(i + 1); test_lines.add(j + 1)
        i += 1
    blame = {}
    for l in g('blame', '-l', '-s', 'HEAD', '--', f).splitlines():
        m = re.match(r'^\^?([0-9a-f]+)\s+(?:\S+\s+)?(\d+)\)', l) or re.match(r'^\^?([0-9a-f]+)\s+(\d+)\)', l)
        if not m: continue
        blame[int(m.group(2))] = m.group(1)
    scan = sites_in_file('\n'.join(lines), Path(f).resolve(), Path.cwd(), f)
    sites = []
    for s in scan:
        ln = s.line; c = blame.get(ln, '')
        if ln in test_lines or c not in p1: continue
        sites.append({'line': ln, 'mutation': s.description, 'form': s.name, 'commit': c[:8], 'ticket': ticket(c)})
    p1_lines = {ln: ticket(c) for ln, c in blame.items() if c in p1 and ln not in test_lines}
    out[f] = {'p1_lines': len(p1_lines), 'lines_by_ticket': collections.Counter(p1_lines.values()), 'sites': sites}
json.dump({'_meta': {'head': PIN, 'method': 'mutator.functions.sites_in_file on git-show pinned source; no working-tree source reads'}, **out}, open(sys.argv[1], 'w'), ensure_ascii=False, indent=1)
tot = collections.Counter(); files_by = collections.defaultdict(set)
for f, d in out.items():
    for s in d['sites']: tot[s['ticket']] += 1; files_by[s['ticket']].add(f)
for t, n in sorted(tot.items()): print(t, n, 'sites in', len(files_by[t]), 'files')
print('files', len(out), 'sites', sum(tot.values()))
