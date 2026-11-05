# 复制自 durio-p1-mutator-sweep 的 deliveries/p1-coordinator/mutator-sweep-1/scripts/pick.py；未改动。
# 从一个 mutator 输出挑手工复核对象：全部 SURVIVED/UNCOVERED；KILLED 少于 10 个则全部，否则取首、中、尾 3 个。
# 输出 manual.py 的 FILE:LINE:DESC:N 参数（N 为同行同描述的第几个，按 mutator 的位置顺序）。
import re, sys, collections
for path in sys.argv[1:]:
    seen = collections.Counter(); k, s = [], []
    text = open(path).read()
    sel = {int(x) for x in re.search(r'--lines (\S+)', text).group(1).split(',')}
    for l in text.splitlines(True):
        m = re.match(r'^(KILLED|SURVIVED|UNCOVERED)\s+(\S+):(\d+) (.+)$', l.rstrip('\n'))
        if not m: continue
        key = (m.group(2), m.group(3), m.group(4).strip()); seen[key] += 1
        if int(key[1]) not in sel: continue
        spec = f'{key[0]}:{key[1]}:{key[2]}:{seen[key]}'
        (k if m.group(1) == 'KILLED' else s).append(spec)
    pick = k if len(k) < 10 else [k[0], k[len(k) // 2], k[-1]]
    for x in s + pick: print(x)
