"""串行续跑一个固定候选上的 Rust 变异批次，保留逐次输出和监督记录。"""
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import time

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
out, file, tickets = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3].split(",")
test_argv = sys.argv[4:]
assert test_argv[:2] == ["cargo", "test"]
assert not out.exists(), out
assert shutil.disk_usage(W).free > 5 * 1024**3, "less than 5 GiB free; retain material and stop"
attrib = json.loads((O / "checks/attrib-1122a57c-pure-followups.json").read_text())
sites = [s for s in attrib[file]["sites"] if s["ticket"] in tickets]
lines = sorted({s["line"] for s in sites})
assert lines, (file, tickets)
before = (W / file).read_bytes()
assert before == subprocess.run(
    ["git", "show", f"1122a57c:{file}"], capture_output=True, check=True
).stdout, "product source differs from pinned candidate"
head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
env = dict(os.environ, CARGO_TARGET_DIR=str(W / "target/mutator-target"), CARGO_INCREMENTAL="0",
           MS_ROOT=str(W), MS_LOG=str(out.with_suffix(".jsonl")), MS_REL=file, MS_LIMIT="900", MS_MIN_LIMIT="180",
           MS_TIMEOUT_REASON="Rust warm baseline0.659s previously gave39.536s and3 compile timeouts; allow180s minimum compile budget, cap900s")
argv = [sys.executable, str(O / "scripts/mutator-safe-compile-budget.py"), "--no-coverage", "--mutate-all",
        "--timeout-factor", "60", "--max-workers", "1", "--lines", ",".join(map(str, lines)),
        "--test-command", shlex.join(test_argv), file]
out.parent.mkdir(parents=True, exist_ok=True)
t0 = time.time()
with out.open("w") as handle:
    handle.write(f"# 票 {','.join(tickets)}；{file}；HEAD {head}；{len(sites)} 个位置、{len(lines)} 行\n")
    handle.write("# 产品源码候选 1122a57c；Rust mutator 原算法，CommandRunner 只逐 PID TERM，不调用组信号/KILL\n")
    handle.write(f"# 环境 CARGO_TARGET_DIR={env['CARGO_TARGET_DIR']} CARGO_INCREMENTAL=0；有新基线；逐次上限 min(max(60×baseline,180s),900s)；超时不算有效杀死\n")
    handle.write("# 口径：" + shlex.join(argv) + "\n")
    handle.write(f"# 开始 {time.strftime('%Y-%m-%d %H:%M:%S')}\n")
    handle.flush()
    result = subprocess.run(argv, cwd=W, env=env, stdout=handle, stderr=subprocess.STDOUT)
    assert (W / file).read_bytes() == before, "mutator changed root source"
    os.utime(W / file, None)
    log = out.with_suffix(".jsonl")
    blocked = log.exists() and any(json.loads(line)["event"] == "BLOCKED" for line in log.read_text().splitlines())
    handle.write(f"exit {result.returncode}\n# 源码 sha256 {hashlib.sha256(before).hexdigest()}\n")
    handle.write(f"# {'中断：有 TERM 未回收现场；持续' if blocked else '耗时'} {time.time() - t0:.0f} s\n")
print(out.name, "exit", result.returncode, f"{time.time()-t0:.0f}s", "BLOCKED" if blocked else "finished")
if blocked:
    raise SystemExit(9)
