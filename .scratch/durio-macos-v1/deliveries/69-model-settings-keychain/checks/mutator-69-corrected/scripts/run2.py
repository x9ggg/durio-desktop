# 复制自 deliveries/p1-coordinator/mutator-sweep-1/scripts/run2.py，只改 W、产出目录、共享产物目录与位点文件（sites.json）。
# run.py 的副本，唯一差别：归属文件取环境变量 MS_ATTRIB（相对产出目录，默认 checks/attrib.json）。
# 修正口径的 mutator 批次：只跑 attrib.json 中给定票号在该文件上的变异行。
# 用法：python3 run.py OUT_TXT FILE TICKETS(逗号分隔) 'TEST_CMD(不含 CARGO_TARGET_DIR)'
import json, os, subprocess, sys, time, pathlib
W = pathlib.Path('/Users/nineofour/.codex/worktrees/durio-p1-fix-69-mutants/Durio-desktop')
O = W / '.scratch/durio-macos-v1/deliveries/69-model-settings-keychain/checks/mutator-69-corrected'
T = '/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target'
out, f, tickets, cmd = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3].split(','), sys.argv[4]
FULL = cmd.strip() == 'cargo test -q -p durio-desktop'
if FULL:
    # 全机负载高（其他 agent 同时运行，1 分钟负载 20–50）：全量批次限 4 个测试线程，降低本任务的并发
    cmd = 'cargo test -q -p durio-desktop -- --test-threads=4'
sites = [s for s in json.load(open(O / os.environ.get('MS_ATTRIB', 'sites.json')))[f]['sites'] if s['ticket'] in tickets]
lines = sorted({s['line'] for s in sites})
assert lines, (f, tickets)
# 第二条并行队列用另一个持久目标目录（MS_TARGET=mutator-target-2），两队列互不覆盖产物
test_cmd = f"CARGO_TARGET_DIR={T}/{os.environ.get('MS_TARGET', 'mutator-target')} {cmd}"
# 全量 durio-desktop 测试的基线约 45–60 s，60 倍时限约 50 min；挂起型变异体每个都要等满。对这类批次
# 另加 900 s 的进程组上限（cap.sh），超时同样记 KILLED（与 mutator 自身超时同义），并在批次头注明。
CAP = int(os.environ.get('MS_CAP', '900' if FULL else '0'))
if CAP:
    test_cmd = f"CARGO_TARGET_DIR={T}/{os.environ.get('MS_TARGET', 'mutator-target')} {O}/scripts/cap.sh {CAP} {cmd}"
argv = ['mutator', '--no-coverage', '--mutate-all', '--timeout-factor', '60', '--max-workers', '1',
        '--lines', ','.join(map(str, lines)), '--test-command', test_cmd, f]
env = dict(os.environ, PATH=f"{os.environ['HOME']}/.cargo/bin:" + os.environ['PATH'])
up = lambda: subprocess.run(['uptime'], capture_output=True, text=True).stdout.strip()
head = subprocess.run(['git', 'rev-parse', 'HEAD'], cwd=W, capture_output=True, text=True).stdout.strip()
t0 = time.time()
with open(out, 'w') as fh:
    fh.write(f'# 票 {",".join(tickets)}；{f}；HEAD {head}；{len(sites)} 个位置、{len(lines)} 行\n')
    fh.write(f'# 进程组上限：{CAP or "无"} s（cap.sh）\n' if CAP else '')
    fh.write(f'# 口径：{" ".join(argv[:-3])} --test-command "{test_cmd}" {f}\n')
    fh.write(f'# 开始 {up()}\n'); fh.flush()
    p = subprocess.run(argv, cwd=W, env=env, stdout=fh, stderr=subprocess.STDOUT)
    # 变异体与根目录共用同一产物（元数据哈希相同）：touch 被变异文件，避免下一次根目录构建沿用最后一个变异体
    os.utime(W / f, None)
    fh.write(f'exit {p.returncode}\n# 结束 {up()}\n# 耗时 {time.time() - t0:.0f} s\n')
print(out.name, 'exit', p.returncode, f'{time.time() - t0:.0f}s', flush=True)
