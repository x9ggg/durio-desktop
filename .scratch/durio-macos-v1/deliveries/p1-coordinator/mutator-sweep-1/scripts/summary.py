# 汇总 checks/**/mutator-*.txt：按票统计 KILLED／SURVIVED／UNCOVERED，列出存活位置。
import json, re, pathlib, collections, sys
O = pathlib.Path(__file__).resolve().parent.parent
attrib = json.load(open(O / 'checks/attrib.json'))
tick = {(f, s['line']): s['ticket'] for f, v in attrib.items() for s in v['sites']}
form = {(f, s['line']): s['form'] for f, v in attrib.items() for s in v['sites']}
res = collections.defaultdict(collections.Counter); surv = collections.defaultdict(list); rows = []
for p in sorted((O / 'checks').glob('b*/mutator-*.txt')):
    if 'interrupted' in p.name: continue
    text = p.read_text()
    # mutator 的清单会并入同一文件上一次快照的结论；只计本批 --lines 中的行
    sel = {int(x) for x in re.search(r'--lines (\S+)', text).group(1).split(',')}
    for l in text.splitlines():
        m = re.match(r'^(KILLED|SURVIVED|UNCOVERED)\s+(\S+):(\d+) (.+)$', l)
        if not m: continue
        st, f, ln, desc = m.group(1), m.group(2), int(m.group(3)), m.group(4).strip()
        if ln not in sel: continue
        t = tick.get((f, ln), '?')
        res[t][st] += 1
        rows.append((t, f, ln, desc, st, form.get((f, ln), ''), p.relative_to(O).as_posix()))
        if st != 'KILLED': surv[t].append(f'{f}:{ln} {desc} [{form.get((f, ln), "")}] {st}')
for t in sorted(res):
    c = res[t]; print(f"票 {t}: KILLED {c['KILLED']} SURVIVED {c['SURVIVED']} UNCOVERED {c['UNCOVERED']}")
    for s in surv[t]: print('   ', s)
if len(sys.argv) > 1: json.dump(rows, open(sys.argv[1], 'w'), ensure_ascii=False, indent=0)
