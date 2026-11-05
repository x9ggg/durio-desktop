# 按给定提交集合（某票的提交）在当前 HEAD 上做行归属与变异位置；与 attrib.py 同一排除规则（#[cfg(test)] 内联模块、测试文件）。
# 用法：python3 attrib2.py OUT.json TICKET COMMIT[,COMMIT...] FILE...   （cwd = worktree）
import subprocess, re, json, sys
def g(*a): return subprocess.run(['git', *a], capture_output=True, text=True, check=True).stdout
out_path, ticket, commits, files = sys.argv[1], sys.argv[2], sys.argv[3].split(','), sys.argv[4:]
head = g('rev-parse', 'HEAD').strip()
out = {'_meta': {'head': head, 'ticket': ticket, 'commits': commits}}
for f in files:
    lines = open(f).read().split('\n')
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
        if m: blame[int(m.group(2))] = m.group(1)
    mine = lambda c: any(c.startswith(x) for x in commits)
    scan = subprocess.run(['mutator', '--scan', f], capture_output=True, text=True).stdout.splitlines()
    sites, all_sites = [], 0
    for s in scan:
        m = re.match(r'^\s+\S+:(\d+) (.+?)  \[(.+)\]$', s)
        if not m: continue
        all_sites += 1
        ln = int(m.group(1)); c = blame.get(ln, '')
        if ln in test_lines or not mine(c): continue
        sites.append({'line': ln, 'mutation': m.group(2), 'form': m.group(3), 'commit': c[:8], 'ticket': ticket})
    owned = sorted(ln for ln, c in blame.items() if mine(c) and ln not in test_lines)
    out[f] = {'p1_lines': len(owned), 'owned_lines': owned, 'file_sites': all_sites, 'sites': sites}
    print(f, 'owned non-test lines', len(owned), 'sites', len(sites), 'of', all_sites)
json.dump(out, open(out_path, 'w'), ensure_ascii=False, indent=1)
