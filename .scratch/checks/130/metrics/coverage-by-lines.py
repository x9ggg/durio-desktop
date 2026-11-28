# 按函数行区间从 lcov 计算行覆盖，与 crapper 的 CC 合成 CRAP = CC²(1-c)³ + CC。
import re, sys
lcov, crap, root = sys.argv[1], sys.argv[2], 'apps/desktop/src-tauri/src/'
hits = {}
cur = None
for line in open(lcov):
    if line.startswith('SF:'): cur = line[3:].strip(); hits[cur] = {}
    elif line.startswith('DA:'):
        n, c = line[3:].split(',')[:2]; hits[cur][int(n)] = int(c)
cc = {}
for line in open(crap):
    m = re.match(r'(\w+)\s+(\S+)\s+(\d+)\s', line)
    if m: cc[(m.group(1), m.group(2))] = int(m.group(3))
files = {'store::erasure': 'store/erasure.rs', 'trace_cleanup': 'trace_cleanup.rs', 'ledger': 'ledger.rs',
         'trace_export': 'trace_export.rs', 'run_manager::pause': 'run_manager/pause.rs', 'verification::judge': 'verification/judge.rs'}
wanted = sys.argv[3].split(',')
for (fn, ns), c in sorted(cc.items(), key=lambda x: -x[1]):
    rel = next((v for k, v in files.items() if k in ns), None)
    if rel is None or fn not in wanted: continue
    path = root + rel
    src = open(path).read().split('\n')
    start = next(i for i, l in enumerate(src) if re.search(rf'\bfn {fn}\b', l))
    indent = len(src[start]) - len(src[start].lstrip())
    end = next(i for i in range(start + 1, len(src)) if src[i].startswith(' ' * indent + '}') and len(src[i]) - len(src[i].lstrip()) == indent)
    h = next((v for k, v in hits.items() if k.endswith(rel)), {})
    lines = [h[n] for n in range(start + 1, end + 2) if n in h]
    cov = sum(1 for x in lines if x > 0) / len(lines) if lines else 0
    print(f'{fn:22} {rel:24} CC {c:3}  cov {cov*100:5.1f}%  CRAP {c*c*(1-cov)**3 + c:6.1f}')
