# 手工复核：用 mutator 自身的位置发现（mutator.functions.sites_in_file）在 worktree 原地施加单个变异，
# 以 check:evidence run 记录（phase mutant），之后按原字节写回并 touch；随后 check:evidence compare。
# 用法：~/.local/share/uv/tools/mutator/bin/python manual.py OUT_DIR 'CARGO_TEST_ARGS' [baseline] [FILE:LINE:DESC[:N] ...]
#   CARGO_TEST_ARGS 为 cargo test 之后的参数（空格分隔，原样作为 argv，不经 shell），如 '-p durio-desktop verification -- --test-threads=4'
#   DESC 为 mutator 输出的描述（如 '== -> !='、'delete !'），N 为同一行同一描述的第 N 个（从 1 起，默认 1）
import json, os, subprocess, sys, time, pathlib, re
import signal
from mutator.functions import sites_in_file
import resource
assert resource.getrlimit(resource.RLIMIT_CORE)[0] == 0, "native subprocess core dump must be disabled"
W = pathlib.Path('/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop')
ENV = dict(os.environ, CARGO_INCREMENTAL='0', CARGO_TARGET_DIR=str(W / 'target/mutator-target'),
           PATH=f"{os.environ['HOME']}/.cargo/bin:" + os.environ['PATH'])
# 此续跑用于已确认无 runaway fork 的 macos::tests/account 受控账户元信息测试范围（无Keychain）。
# evidence 自带 timeout／interrupt 会对组发强信号；把计时器延至最大值，
# 续跑者保持监督，不中断 evidence；若异常只对已证实归属的 cargo/test PID 发 TERM，
# 不使用 cap.sh/cap2.sh，不向任何组或 PID 发 KILL。
out_dir = pathlib.Path(sys.argv[1]).resolve(); out_dir.mkdir(parents=True, exist_ok=True)
cargo_args = sys.argv[2].split()
argv = ['cargo', 'test', *cargo_args[:cargo_args.index('--')], '--', *cargo_args[cargo_args.index('--') + 1:], '--color', 'never'] if '--' in cargo_args else ['cargo', 'test', *cargo_args, '--', '--color', 'never']
# 默认不执行的子进程入口不能列作必须通过的测试；其调用者仍在范围中，
# 调用者自启它们的 --ignored 命令不继承这里的 skip 参数。
for helper in ['forced_exit_child_process', 'save_cut_short_child_process', 'seed_a_current_workspace_for_a_desktop_check']:
    argv += ['--skip', helper]
signal.signal(signal.SIGTERM, lambda *_: (_ for _ in ()).throw(KeyboardInterrupt()))
tests_file = out_dir / 'tests.txt'
if not tests_file.exists():
    lst = subprocess.run([*argv[:argv.index('--') + 1], *[a for a in argv[argv.index('--') + 1:] if not a.startswith('--test-threads')], '--list'],
                         cwd=W, env=ENV, capture_output=True, text=True).stdout
    names = []
    for l in lst.splitlines():
        m = re.match(r'^(\S+): test$', l)
        if m: names.append(m.group(1))
    assert names, ('no listed tests', lst)
    tests_file.write_text('\n'.join(names) + '\n')
tests = [t for t in tests_file.read_text().split('\n') if t]
def plan(phase):
    return {'argv': argv, 'parser': 'cargo', 'phase': phase,
            'inputs': ['apps/desktop/src-tauri/src', 'crates', 'packages/gateway/src', 'scripts/fake-upstream', 'Cargo.toml', 'Cargo.lock', 'pnpm-lock.yaml'],
            'expectedTests': tests, 'timeoutMs': 2147483647,
            'environment': 'macOS arm64；macos::tests/account；id/dscl只读账户Shell/UID与临时输出目录；不执行Keychain、open_externally、process_group或terminal；RLIMIT_CORE=0；不启动原生宿主或访问默认数据区；共享 CARGO_TARGET_DIR=<worktree>/target/mutator-target，CARGO_INCREMENTAL=0；argv 相同的基线与单个手工变异（每次记录 uptime）'}
def run(name, phase):
    pf = out_dir / f'{name}.plan.json'
    pf.write_text(json.dumps(plan(phase), ensure_ascii=False, indent=2) + '\n')
    load = subprocess.run(['uptime'], capture_output=True, text=True).stdout.strip()
    (out_dir / f'{name}.uptime.txt').write_text(load + '\n')
    t0 = time.time()
    r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'run', str(pf), str(out_dir / name)], cwd=W, env=ENV, capture_output=True, text=True)
    print(name, '|', load.split('load averages:')[-1].strip(), '|', f'{time.time() - t0:.0f}s', '|', r.stdout.strip()[-200:], r.stderr.strip()[-200:], flush=True)
def first_panic(stdout):
    # 变异体里第一个失败用例 panic 消息的首个非空行（libtest 捕获段）；没有则给一个不会命中的占位，比较据实判为 INVALID
    lines = stdout.read_text(errors='replace').split('\n')
    for i, l in enumerate(lines):
        m = re.match(r'^---- (.+) stdout ----$', l)
        if not m: continue
        for j in range(i + 1, len(lines)):
            if re.match(r'^(---- .+ stdout ----|failures:|successes:|test result:)', lines[j]): break
            if lines[j].startswith(f"thread '{m.group(1)}'") and ' panicked at ' in lines[j]:
                for k in range(j + 1, len(lines)):
                    if lines[k].strip(): return lines[k].strip()[:120]
    return '<no captured panic>'
def compare(name, f, tag=''):
    cfg = {'baseline': str((out_dir / 'baseline/receipt.json').relative_to(W)), 'mutant': str((out_dir / name / 'receipt.json').relative_to(W)),
           'changedInputs': [f], 'failureContains': [first_panic(out_dir / name / 'stdout.txt')]}
    cf = out_dir / f'{name}.compare{tag}.json'; cf.write_text(json.dumps(cfg, ensure_ascii=False, indent=2) + '\n')
    subprocess.run(['pnpm', '--silent', 'check:evidence', 'compare', str(cf), str(out_dir / f'{name}.report{tag}.json')], cwd=W, env=ENV, capture_output=True, text=True)
    rep = json.loads((out_dir / f'{name}.report{tag}.json').read_text())
    print('  =>', name, rep['verdict'], '|', rep['reason'][:90], '|', rep['killedBy'], flush=True)
if sys.argv[3:4] == ['recompare']:
    # 对已有变异运行重做比较（新诊断串），写 <name>.compare-2.json／report-2.json，保留第一次的比较
    for r in sorted(out_dir.glob('*.report.json')):
        name = r.name[:-len('.report.json')]
        if json.loads(r.read_text())['verdict'] == 'INVALID' and not (out_dir / f'{name}.report-2.json').exists():
            compare(name, json.loads((out_dir / f'{name}.compare.json').read_text())['changedInputs'][0], '-2')
    sys.exit(0)
for arg in sys.argv[3:]:
    if arg == 'baseline':
        # 先 touch 本次要变异的文件：mutator 副本与根目录共用产物，防止基线沿用上一个变异体的构建
        for a in sys.argv[3:]:
            if ':' in a: os.utime(W / a.split(':')[0], None)
        if not (out_dir / 'baseline').exists(): run('baseline', 'green')
        receipt = json.loads((out_dir / 'baseline/receipt.json').read_text())
        assert receipt['verdict'] == 'PASS', ('baseline did not pass; preserve and stop', receipt['verdict'])
        continue
    parts = arg.split(':')
    f, line, desc = parts[0], int(parts[1]), parts[2]
    nth = int(parts[3]) if len(parts) > 3 else 1
    sym = {'==': 'eq', '!=': 'ne', '>=': 'ge', '<=': 'le', '>': 'gt', '<': 'lt', '&&': 'and', '||': 'or', '+': 'plus', '-': 'minus', '*': 'mul', '/': 'div', '%': 'mod', '!': 'not', '?.': 'opt', '??': 'nullish', '->': 'to'}
    slug = '_'.join(sym.get(t, re.sub(r'[^A-Za-z0-9]+', '', t)) for t in desc.split())
    name = f"{pathlib.Path(f).stem}-{line}-{slug}-{nth}"
    if (out_dir / f'{name}.report.json').exists():
        print(name, 'already done'); continue
    src = W / f
    original = src.read_bytes()
    text = original.decode()
    cands = [s for s in sites_in_file(text, src, W, f) if s.line == line and s.description == desc]
    assert len(cands) >= nth, (arg, [(s.line, s.description) for s in sites_in_file(text, src, W, f) if s.line == line])
    s = cands[nth - 1]
    try:
        src.write_bytes(original[:s.start] + s.mutant.encode() + original[s.end:])
        (out_dir / f'{name}.diff.txt').write_text(subprocess.run(['git', 'diff', '--', f], cwd=W, capture_output=True, text=True).stdout)
        run(name, 'mutant')
    finally:
        src.write_bytes(original); os.utime(src, None)
    assert src.read_bytes() == original
    compare(name, f)
