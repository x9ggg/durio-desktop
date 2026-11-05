# 把本轮存活的变异对到票内原 mutator 输出：按源码行文本在原提交的同一文件里找唯一同文行，取原输出中该行同描述的结论。
# 用法：python3 orig_map.py TALLY.json TICKET FILE ORIG_COMMIT ORIG_OUT...   （ORIG_OUT 按时间先后，后者覆盖前者）
import json, re, sys, subprocess, pathlib, collections
O = pathlib.Path(__file__).resolve().parent.parent
W = O.parents[4]
tally, t, f, oc, outs = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5:]
show = lambda c: subprocess.run(['git', 'show', f'{c}:{f}'], cwd=W, capture_output=True, text=True).stdout.split('\n')
old = show(oc)
res = collections.defaultdict(list)   # (line, desc) -> [status per occurrence], 最后一个输出为准
for p in outs:
    cur = collections.defaultdict(list)
    for m in re.finditer(r'^(KILLED|SURVIVED|UNCOVERED)\s+(\S+):(\d+) (.+)$', re.sub(r'\x1b\[[0-9;]*m', '', open(p).read()), re.M):
        if m.group(2).endswith(f): cur[(int(m.group(3)), m.group(4).strip())].append((m.group(1), pathlib.Path(p).name))
    res.update(cur)
for r in json.load(open(tally))['rows']:
    if r['ticket'] != t or r['file'] != f or r['status'] == 'KILLED': continue
    text = show(r['head'])[r['line'] - 1].strip()
    cand = [i + 1 for i, l in enumerate(old) if l.strip() == text]
    if len(cand) != 1:
        print(f"{f}:{r['line']} {r['desc']}#{r['nth']} -> 原提交同文行 {cand or '无'}（无法唯一对应）"); continue
    hits = res.get((cand[0], r['desc']), [])
    st = hits[r['nth'] - 1] if len(hits) >= r['nth'] else None
    print(f"{f}:{r['line']} {r['desc']}#{r['nth']} -> 原 {oc[:8]}:{cand[0]} " + (f'{st[0]}（{st[1]}）' if st else '原输出无此变异'))
