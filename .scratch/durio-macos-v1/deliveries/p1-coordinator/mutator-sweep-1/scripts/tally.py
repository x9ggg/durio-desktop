# 汇总全部批次输出（checks/b*/mutator-*.txt，含中断与无效的），按票给出事实表。
# 归属：按批次头的 HEAD 选归属文件（ff82a86a → attrib.json；f6fe8e5c 的 b5 → attrib-69.json、b6 → attrib.json；
# 65f557c6 → attrib-65f557c6.json）。只计本批 --lines 中的行。
# 有 .caplog（cap2.sh）的批次：按「行号＋同行第 N 个」把结果行与逐次记录对上，给出 KILLED 的成因
# （编译失败／用例 panic／触达 900 s 上限／被 mutator 自身超时结束／其他非零退出）。
# 用法：python3 tally.py OUT.json   （cwd 任意）
import json, re, pathlib, collections, sys
O = pathlib.Path(__file__).resolve().parent.parent
W = O.parents[4]
ANSI = re.compile(r'\x1b\[[0-9;]*m')
attribs = {}
def attrib_for(path, head):
    if head.startswith('65f557c6'): name = 'attrib-65f557c6.json'
    elif head.startswith('f6fe8e5c') and '/b5-69/' in path.as_posix(): name = 'attrib-69.json'
    else: name = 'attrib.json'
    if name not in attribs: attribs[name] = json.load(open(O / 'checks' / name))
    return name, attribs[name]

def caplog_entries(cap):
    # [{id, diff_line, minus, plus, end:{secs,rc,ce,panicked}|None, cap_hit}]
    out, cur = [], None
    for l in cap.read_text(errors='replace').splitlines():
        m = re.match(r'^=== start (\S+) ', l)
        if m: cur = {'id': m.group(1), 'line': None, 'minus': '', 'plus': '', 'end': None, 'cap_hit': False}; out.append(cur); continue
        m = re.match(r'^    @@ -(\d+)', l)
        if m and cur: cur['line'] = int(m.group(1)); continue
        if l.startswith('    -') and cur: cur['minus'] += l[5:].strip(); continue
        if l.startswith('    +') and cur: cur['plus'] += l[5:].strip(); continue
        m = re.match(r'^=== cap-hit (\S+)', l)
        if m:
            for e in out:
                if e['id'] == m.group(1): e['cap_hit'] = True
            continue
        m = re.match(r'^=== end (\S+) \S+ \S+ (\d+)s rc=(-?\d+) compile_errors=(\d+) panicked=\[(.*)\]', l)
        if m:
            for e in out:
                if e['id'] == m.group(1): e['end'] = {'secs': int(m.group(2)), 'rc': int(m.group(3)), 'ce': int(m.group(4)), 'panicked': m.group(5).split()}
    # 成因以原始输出为准（cap2.sh 早期两次调用的 end 行把 `error: test failed` 记成编译错误、漏记带线程号的 panic）
    for e in out:
        o = pathlib.Path(str(cap) + '.d') / f"{e['id']}.out"
        if e['end'] and o.exists():
            t = o.read_text(errors='replace')
            e['end']['ce'] = len(re.findall(r'^error(?:\[E\d+\]: |: could not compile)', t, re.M))
            e['end']['panicked'] = sorted(set(re.findall(r'^(\S+) --- FAILED$', t, re.M)))
    return out

def cause(e):
    if e is None: return '无逐次记录'
    if e['cap_hit']: return '超时：触达 900 s 上限'
    if e['end'] is None: return '超时：被 mutator 自身超时结束'
    en = e['end']
    if en['rc'] == 0: return '通过'
    if en['ce']: return f'编译失败（{en["ce"]} 处 error）'
    if en['panicked']: return '用例失败：' + ' '.join(en['panicked'])
    return f'非零退出 rc={en["rc"]}（无 panic、无编译错误）'

batches, rows = [], []
for p in sorted((O / 'checks').glob('b*/mutator-*.txt')):
    rel = p.relative_to(O).as_posix()
    raw = p.read_text(errors='replace'); text = ANSI.sub('', raw)
    h = re.search(r'^# 票 (\S+)；(\S+)；HEAD (\S+)；', text, re.M)
    sel = re.search(r'--lines (\S+)', text)
    done = '# 耗时' in text
    results = [m for m in re.finditer(r'^(KILLED|SURVIVED|UNCOVERED)\s+(\S+):(\d+) (.+)$', text, re.M)]
    status = 'ok'
    if 'interrupted' in p.name or not done: status = '中断'
    elif 'No space left on device' in text: status = '无效：磁盘不足（ENOSPC）'
    elif 'Baseline failed' in text: status = '无效：基线失败'
    elif 'invalid' in p.name: status = '无效：' + p.name
    elif not results: status = '无结果'
    b = {'path': rel, 'tickets': h.group(1).split(',') if h else [], 'file': h.group(2) if h else '', 'head': h.group(3)[:8] if h else '',
         'lines': [int(x) for x in sel.group(1).split(',')] if sel else [], 'status': status,
         'secs': int(re.search(r'# 耗时 (\d+) s', text).group(1)) if done else None,
         'cap': '900 s（cap.sh）' if '（cap.sh）' in text else ('900 s（cap2.sh）' if '（cap2.sh）' in text else '无（仅 mutator 60× 超时）'),
         'test_command': (re.search(r'--test-command "(.+?)" ', text) or re.search(r'--test-command (.+)$', text, re.M)).group(1) if '--test-command' in text else ''}
    batches.append(b)
    if status != 'ok': continue
    an, att = attrib_for(p, b['head'])
    tick = {s['line']: s['ticket'] for s in att[b['file']]['sites']}
    cap = p.with_suffix('.caplog')
    ents = caplog_entries(cap) if cap.exists() else None
    by_line = collections.defaultdict(list)
    if ents:
        for e in ents[1:] if ents and ents[0]['line'] is None else ents:
            if e['line'] is not None: by_line[e['line']].append(e)
    seen = collections.Counter(); seen_d = collections.Counter()   # 同行第 k 个（对 caplog）；同行同描述第 n 个（对 pick.py／manual.py）
    src = (W / b['file']).read_text().split('\n') if b['head'] == '65f557c6' else None
    for m in results:
        st, f, ln, desc = m.group(1), m.group(2), int(m.group(3)), m.group(4).strip()
        if ln not in b['lines']: continue
        seen[ln] += 1; seen_d[(ln, desc)] += 1
        e = by_line[ln][seen[ln] - 1] if ents is not None and len(by_line[ln]) >= seen[ln] else None
        rows.append({'batch': rel, 'head': b['head'], 'attrib': an, 'ticket': tick.get(ln, '?'), 'file': f, 'line': ln, 'desc': desc, 'nth': seen_d[(ln, desc)], 'k': seen[ln],
                     'status': st, 'cause': cause(e) if ents is not None else '（无 caplog）',
                     'diff': (e['minus'] + '  =>  ' + e['plus']) if e else ''})
json.dump({'batches': batches, 'rows': rows}, open(sys.argv[1], 'w'), ensure_ascii=False, indent=1)
c = collections.defaultdict(collections.Counter)
for r in rows: c[r['ticket']][r['status']] += 1
for t in sorted(c): print(t, dict(c[t]))
for b in batches:
    if b['status'] != 'ok': print('非 ok：', b['path'], b['status'])
