#!/usr/bin/env python3
"""用普通 hook 实际产出的 Desktop 测试二进制运行两个既有 ignored 种子夹具，写入 normal profile 私有数据区。

必须在全局重型锁内运行：lockf <heavy.lock> python3 -B seed.py PARAMS.json
- 票 50：editor::tests::seed_a_current_workspace_for_a_desktop_check（登记私有 Workspace）
- 票 63：restore::tests::seed_a_settled_batch_for_a_desktop_check（留下已收束批次与一个 accepted Run）
夹具按账户记录主目录计算禁区，只做路径元数据比较，不读取钥匙串内容。
"""
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import nf_common as c
import readback
from pipeline import require_heavy_lock

TESTS = {
    "workspace": "editor::tests::seed_a_current_workspace_for_a_desktop_check",
    "restore": "restore::tests::seed_a_settled_batch_for_a_desktop_check",
}


def main(params_path):
    params = c.load_params(params_path)
    lay = c.layout(params)
    require_heavy_lock(params["heavyLock"])
    prof = lay["profiles"]["normal"]
    data, ws = c.inside(lay["base"], prof["data"]), c.inside(lay["base"], lay["workspace"])
    if any(data.iterdir()) or any(ws.iterdir()):
        raise ValueError("seed requires an empty private data area and Workspace")
    ps = subprocess.check_output(["/bin/ps", "-axo", "comm="], text=True)
    if str(lay["base"]) in ps:
        raise ValueError("a process from the native-final base is still running")
    binary = Path(params["desktopTestBinary"]["path"])
    out = Path(params["evidenceRoot"]) / "seed"
    out.mkdir(parents=True)
    env = {"DURIO_SEED_DATA": str(data), "DURIO_SEED_WORKSPACE": str(ws), "HOME": str(prof["home"]),
           "TMPDIR": str(prof["tmp"]), "PATH": "/usr/bin:/bin"}
    for label, test in TESTS.items():
        if c.sha(binary) != params["desktopTestBinary"]["sha256"]:
            raise ValueError("desktop test binary differs from the ordinary hook artifact")
        argv = [str(binary), "--ignored", "--exact", test, "--nocapture", "--test-threads=1"]
        c.bind(out / f"{label}.plan.json", {"argv": argv, "envKeys": sorted(env), "startedAt": time.time_ns()})
        proc = subprocess.run(argv, env=env, capture_output=True, timeout=300)
        (out / f"{label}.stdout.txt").write_bytes(proc.stdout)
        (out / f"{label}.stderr.txt").write_bytes(proc.stderr)
        ok = proc.returncode == 0 and b"1 passed" in proc.stdout and b"SEEDED" in proc.stdout
        c.bind(out / f"{label}.result.json", {"exit": proc.returncode, "ok": ok, "binarySha256": c.sha(binary)})
        if not ok:
            raise SystemExit(f"seed {label} failed; see {out}")
    after = readback.state(lay, "normal")
    c.bind(out / "after-seed.json", after)
    if not after["editTxt"]["isSeedBatchResult"] or after["db"]["counts"]["activeRuns"] != 1:
        raise SystemExit("seed did not leave the expected settled batch and one accepted Run")
    print(json.dumps({"seeded": str(data)}))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    os.umask(0o022)
    main(sys.argv[1])
