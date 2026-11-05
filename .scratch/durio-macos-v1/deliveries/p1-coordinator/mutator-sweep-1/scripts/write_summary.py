# 由 tally.py 的 JSON 生成 summary/<NN>.md 的事实部分；人工部分（存活行为简述、手工复核、与原报告差异）
# 取自 summary/notes/<NN>.json：{"behaviour": {"文件:行:变异:N": "简述"}, "manual": "…markdown…", "original": "…markdown…"}。
# 用法：python3 write_summary.py TALLY.json TICKET...   （cwd 任意）
import json, re, sys, pathlib, subprocess, collections
O = pathlib.Path(__file__).resolve().parent.parent
W = O.parents[4]
HEAD = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=W, capture_output=True, text=True).stdout.strip()
data = json.load(open(sys.argv[1]))
FULLHEAD = {'ff82a86a': 'ff82a86a', 'f6fe8e5c': 'f6fe8e5c', '65f557c6': '65f557c6'}

def fn_of(src, line):
    for i in range(line - 1, -1, -1):
        m = re.search(r'^\s*(?:pub(?:\([\w:]+\))? )?(?:const )?(?:async )?(?:unsafe )?fn (\w+)', src[i])
        if m: return m.group(1)
    return '?'

def drift(head, f, lines):
    # 原基线到当前 HEAD 该文件是否改动；改动是否落在本票位点行（按 diff hunk 的旧行号判断）
    if head == HEAD[:8]: return None
    d = subprocess.run(['git', 'diff', '-U0', f'{head}..HEAD', '--', f], cwd=W, capture_output=True, text=True).stdout
    if not d.strip(): return '无改动'
    hit, hunks = set(), []
    for m in re.finditer(r'^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@', d, re.M):
        a, n = int(m.group(1)), int(m.group(2) or 1)
        hunks.append(m.group(0))
        for ln in lines:
            if n and a <= ln < a + n: hit.add(ln)
    return ('基线后有改动：' + '；'.join(hunks) + '。' +
            (f'改动落在本票位点行 {sorted(hit)}' if hit else '改动未落在本票位点行（纯插入／其他行，位点行内容不变，仅可能行号偏移）'))

for t in sys.argv[2:]:
    notes_p = O / 'summary/notes' / f'{t}.json'
    notes = json.load(open(notes_p)) if notes_p.exists() else {}
    beh = notes.get('behaviour', {})
    rows = [r for r in data['rows'] if r['ticket'] == t]
    bs = [b for b in data['batches'] if t in b['tickets'] or any(r['batch'] == b['path'] for r in rows)]
    out = [f'# 票 {t}：Rust 变异全轮复核（mutator-sweep-1）', '']
    out += ['## 口径与绑定基线', '',
            '- 修正口径：`mutator --no-coverage --mutate-all --timeout-factor 60 --max-workers 1 --lines <本票位点行>`，'
            '共享 `CARGO_TARGET_DIR=<sweep wt>/target/mutator-target`；测试命令外套进程组上限（见下表「上限」列，超过记 KILLED、下文单列）。',
            '- 位点：`scripts/attrib.py` 以 `git blame` 把非测试 Rust 行归到票号提交，再取 `mutator --scan` 在这些行上的变异点；'
            '归属文件随批次基线（`checks/attrib.json`＝ff82a86a，`attrib-65f557c6.json`＝65f557c6）。',
            '- mutator 把「非零退出」一律记 KILLED：编译失败、超时与负载偶发失败都计入 KILLED。带 `.caplog` 的批次（cap2.sh）逐次记录了成因，见下。',
            f'- 当前 sweep HEAD：`{HEAD}`。', '']
    out += ['| 批次输出 | 文件 | 基线 | 测试命令 | 上限 | 状态 | 本票位点 | 耗时 |', '|---|---|---|---|---|---|---|---|']
    for b in bs:
        n = sum(1 for r in rows if r['batch'] == b['path'])
        cmd = re.sub(r'^CARGO_TARGET_DIR=\S+ ', '', b['test_command'])
        cmd = re.sub(r'MS_CAPLOG=\S+ MS_ROOT=\S+ MS_REL=\S+ ', '', cmd)
        cmd = re.sub(r'\S*/scripts/(cap2?\.sh) 900 ', r'\1 900 ', cmd)
        out.append(f"| `{b['path']}` | `{b['file']}` | `{b['head']}` | `{cmd}` | {b['cap']} | {b['status']} | {n if b['status']=='ok' else '—'} | {str(b['secs'])+' s' if b['secs'] is not None else '—'} |")
    out.append('')
    # 基线漂移
    dr = []
    for b in bs:
        if b['status'] != 'ok' or b['head'] == HEAD[:8]: continue
        lines = sorted({r['line'] for r in rows if r['batch'] == b['path']})
        dr.append(f"- `{b['file']}`（`{b['path']}`，基线 `{b['head']}`）：{drift(b['head'], b['file'], lines)}")
    if dr: out += ['### 未重跑批次在当前 HEAD 上的变化', '', *dr, '']
    c = collections.Counter(r['status'] for r in rows)
    kc = collections.Counter()
    for r in rows:
        if r['status'] != 'KILLED': continue
        cs = r['cause']
        kc['超时' if cs.startswith('超时') else '编译失败' if cs.startswith('编译失败') else '用例失败' if cs.startswith('用例失败') else '无逐次记录' if cs in ('（无 caplog）', '无逐次记录') else '其他']  += 1
    invalid = [b for b in bs if b['status'] != 'ok']
    out += ['## 计数', '',
            f"- 有效批次中的本票位点：{len(rows)}；KILLED {c['KILLED']}、SURVIVED {c['SURVIVED']}、UNCOVERED {c['UNCOVERED']}。",
            f"- KILLED 的成因（有 caplog 者）：用例失败 {kc['用例失败']}、编译失败 {kc['编译失败']}、超时 {kc['超时']}、其他 {kc['其他']}；"
            f"无逐次记录（早期批次，仅 mutator 结论）{kc['无逐次记录']}。",
            f"- 无效／中断批次 {len(invalid)} 个（不计入上面的数）：" + ('；'.join(f"`{b['path']}`（{b['status']}）" for b in invalid) or '无') + '。', '']
    to = [r for r in rows if r['status'] == 'KILLED' and r['cause'].startswith(('超时', '编译失败', '其他', '非零'))]
    if to:
        out += ['### 超时、编译失败与其他非用例失败的 KILLED（单列）', '', '| 位置 | 变异 | 成因 | 批次 |', '|---|---|---|---|']
        out += [f"| `{r['file']}:{r['line']}` | `{r['desc'].replace('|', '\\|')}` | {r['cause']} | `{r['batch']}` |" for r in to]
        out.append('')
    sv = [r for r in rows if r['status'] != 'KILLED']
    out += ['## 存活（SURVIVED／UNCOVERED）', '']
    if sv:
        out += ['| 位置（批次基线行号） | 变异 | 结论 | 函数 | 源码行 | 行为简述 |', '|---|---|---|---|---|---|']
        for r in sv:
            src_text = subprocess.run(['git', 'show', f"{r['head']}:{r['file']}"], cwd=W, capture_output=True, text=True).stdout.split('\n')
            key = f"{r['file']}:{r['line']}:{r['desc']}:{r['nth']}"
            code = src_text[r['line'] - 1].strip().replace('|', '\\|')
            out.append(f"| `{r['file']}:{r['line']}` | `{r['desc'].replace('|', '\\|')}`{'（同行第 %d 个）' % r['nth'] if r['nth'] > 1 else ''} | {r['status']} | `{fn_of(src_text, r['line'])}` | `{code}` | {beh.get(key, '（待补）')} |")
    else:
        out.append('无。')
    out += ['', '## 手工抽样复核（KILLED）', '', notes.get('manual', '（待补）'), '', '## 与原报告的差异', '', notes.get('original', '（待补）'), '']
    (O / 'summary').mkdir(exist_ok=True)
    (O / 'summary' / f'{t}.md').write_text('\n'.join(out))
    print(t, len(rows), dict(c), 'missing behaviour:', sum(1 for r in sv if f"{r['file']}:{r['line']}:{r['desc']}:{r['nth']}" not in beh))
