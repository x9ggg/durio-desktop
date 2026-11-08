#!/usr/bin/env python3
"""构建流水线：共享前端／Gateway／staging，普通 unsigned A（只构建、冻结、保持停止）与隔离壳 N。

必须在全局重型锁内运行：
  lockf /Users/nineofour/Documents/Durio-handoffs/2026-11-09/heavy.lock \
    python3 -B pipeline.py PARAMS.json STAGE
STAGE 依次为 frontend、gateway、stage、guard-tests、bundle-a、bundle-n。每步输出新建，不覆盖。
不签名（--no-sign --no-binary-patching）；不启动任何 .app。
"""
import fcntl
import json
import os
import plistlib
import shutil
import subprocess
import sys
import time
from pathlib import Path

import nf_common as c

STAGES = ("frontend", "gateway", "stage", "guard-tests", "bundle-a", "bundle-n")
TARGET = "aarch64-apple-darwin"


def require_heavy_lock(path):
    """锁文件若能被本进程独占，说明没有在 lockf 之内运行。"""
    with open(path, "rb") as f:
        try:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return
        fcntl.flock(f, fcntl.LOCK_UN)
    raise SystemExit("refused: heavy lock is not held; wrap this command in lockf")


def tree_hashes(root):
    return {str(p.relative_to(root)): c.sha(p) for p in sorted(Path(root).rglob("*")) if p.is_file() and not p.is_symlink()}


def verify_sources(lay):
    binding = json.loads((lay["base"] / "source-binding.json").read_text())
    for relative, digest in binding["productSha256"].items():
        if c.sha(lay["src"] / relative) != digest:
            raise ValueError(f"pristine source changed: {relative}")
        if c.sha(lay["srcN"] / relative) != binding["shellOverlaySha256"].get(relative, digest):
            raise ValueError(f"shell source changed: {relative}")
    if c.sha(lay["srcN"] / "apps/desktop/src-tauri/src/native_final_guard.rs") != binding["guardSha256"]:
        raise ValueError("guard module changed")
    return binding


def merged_n_config(lay):
    config = json.loads((lay["stage"] / "tauri.tier-a.json").read_text())
    config["identifier"] = lay["id"]
    config["productName"] = c.N_PRODUCT
    path = lay["work"] / "tauri.n.json"
    if path.exists():
        if json.loads(path.read_text()) != config:
            raise ValueError("tauri.n.json differs from the staged configuration")
    else:
        c.bind(path, config)
    return path


def main(params_path, stage):
    params = c.load_params(params_path)
    lay = c.layout(params)
    require_heavy_lock(params["heavyLock"])
    if stage not in STAGES:
        raise SystemExit(__doc__)
    free = shutil.disk_usage("/").free
    if free < 4 * 2**30 or (stage.startswith("bundle") and free < 8 * 2**30 and not Path(params["targetDir"]).exists()):
        raise SystemExit(f"refused: free space {free} below the build threshold")
    preflight = Path(params["evidenceRoot"]) / "guard" / "build.json"
    if not preflight.is_file() or json.loads(preflight.read_text())["head"] != params["candidateCommit"]:
        raise SystemExit("refused: run `guard.py preflight PARAMS build` before any build stage")
    binding = verify_sources(lay)
    out = Path(params["evidenceRoot"]) / "build" / stage
    out.mkdir(parents=True)
    node = lay["src"] / "apps/desktop/sidecars/node/bin/node"
    tauri = [str(node), str(lay["src"] / "apps/desktop/node_modules/@tauri-apps/cli/tauri.js")]
    scratch = lay["work"] / f"tmp-{stage}"
    scratch.mkdir(mode=0o700)
    env = {k: os.environ[k] for k in ("USER", "LOGNAME", "LANG") if k in os.environ}
    env.update(HOME=os.environ["HOME"], TMPDIR=str(scratch), CARGO_TARGET_DIR=params["targetDir"],
               CARGO_BUILD_JOBS="2", CARGO_INCREMENTAL="0", CARGO_NET_OFFLINE="true",
               PATH=f"{node.parent}:{Path.home()}/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin")
    supervisor = Path(params["supervisor"]["path"])

    def run(label, argv, cwd, extra=None):
        c.bind(out / f"{label}.plan.json", {"argv": [str(a) for a in argv], "cwd": str(cwd),
                                            "envKeys": sorted({**env, **(extra or {})}), "startedAt": time.time_ns()})
        with (out / f"{label}.stdout.txt").open("xb") as so, (out / f"{label}.stderr.txt").open("xb") as se:
            proc = subprocess.run([str(a) for a in argv], cwd=cwd, env={**env, **(extra or {})}, stdout=so, stderr=se)
        c.bind(out / f"{label}.result.json", {"exit": proc.returncode, "endedAt": time.time_ns(),
                                              "stdoutSha256": c.sha(out / f"{label}.stdout.txt"),
                                              "stderrSha256": c.sha(out / f"{label}.stderr.txt")})
        verify_sources(lay)
        if proc.returncode:
            raise SystemExit(f"{label} failed with {proc.returncode}; see {out}")

    if stage == "frontend":
        desktop = lay["src"] / "apps/desktop"
        run("typecheck", [node, lay["src"] / "node_modules/typescript/bin/tsc", "-p", desktop], lay["src"])
        run("vite", [node, desktop / "node_modules/vite/bin/vite.js", "build"], desktop)
        c.bind(out / "frontend.json", tree_hashes(desktop / "dist"))
    elif stage == "gateway":
        run("gateway", [node, "scripts/tier-a/gatewayBundle.ts", lay["gateway"]], lay["src"])
    elif stage == "stage":
        if c.sha(supervisor) != params["supervisor"]["sha256"]:
            raise ValueError("ordinary hook supervisor changed since bind")
        run("stage", [node, "scripts/tier-a/stage.ts", "--target", TARGET, "--gateway", lay["gateway"],
                      "--supervisor", supervisor, "--output", lay["stage"]], lay["src"])
        run("verify", [node, "scripts/tier-a/stage.ts", "--verify", lay["stage"]], lay["src"])
        c.bind(out / "stage.json", tree_hashes(lay["stage"]))
    elif stage == "guard-tests":
        # tauri-build 在编译期要求 frontendDist 存在；用 TAURI_CONFIG 指向同一份 staged 前端。
        config = merged_n_config(lay)
        run("guard-tests", ["cargo", "test", "--locked", "-p", c.N_BINARY, "native_final_guard::tests",
                            "--", "--test-threads=1"], lay["srcN"], {"TAURI_CONFIG": config.read_text()})
    elif stage == "bundle-a":
        run("verify-stage", [node, "scripts/tier-a/stage.ts", "--verify", lay["stage"]], lay["src"])
        run("bundle-a", [*tauri, "build", "--debug", "--bundles", "app", "--no-sign", "--no-binary-patching",
                         "--config", lay["stage"] / "tauri.tier-a.json"], lay["src"] / "apps/desktop")
        built = Path(params["targetDir"]) / f"debug/bundle/macos/{c.A_PRODUCT}.app"
        # 去掉 .app 后缀冻结：LaunchServices 不再把它当作可启动应用，避免误开默认数据区。
        built.rename(lay["frozenA"])
        files = tree_hashes(lay["frozenA"])
        plist = plistlib.loads((lay["frozenA"] / "Contents/Info.plist").read_bytes())
        if plist["CFBundleIdentifier"] != c.DEFAULT_ID or files["Contents/MacOS/durio-supervisor"] != params["supervisor"]["sha256"]:
            raise ValueError("A bundle identity or supervisor differs from the ordinary product")
        c.bind(out / "a-binding.json", {"frozen": str(lay["frozenA"]), "files": files, "identifier": c.DEFAULT_ID,
                                        "noSign": True, "noBinaryPatching": True, "launched": False,
                                        "stageManifestSha256": c.sha(lay["stage"] / "resource-manifest.json")})
    elif stage == "bundle-n":
        run("verify-stage", [node, "scripts/tier-a/stage.ts", "--verify", lay["stage"]], lay["src"])
        config = merged_n_config(lay)
        log = out / "instrumented-rustc.log"
        run("bundle-n", [*tauri, "build", "--debug", "--bundles", "app", "--no-sign", "--no-binary-patching",
                         "--config", config], lay["srcN"] / "apps/desktop",
            {"RUSTC_WORKSPACE_WRAPPER": str(c.HERE / "rustc-llvm-wrapper.sh"), "NF_RUSTC_LOG": str(log)})
        if c.N_BINARY.replace("-", "_") not in log.read_text():
            raise ValueError("LLVM instrumentation was not applied to the N host crate")
        built = Path(params["targetDir"]) / f"debug/bundle/macos/{c.N_PRODUCT}.app"
        built.rename(lay["bundleN"])
        files = tree_hashes(lay["bundleN"])
        plist = plistlib.loads((lay["bundleN"] / "Contents/Info.plist").read_bytes())
        if plist["CFBundleIdentifier"] != lay["id"] or plist["CFBundleExecutable"] != c.N_BINARY:
            raise ValueError("N bundle identity mismatch")
        if c.sha(lay["supervisorN"]) != params["supervisor"]["sha256"]:
            raise ValueError("N supervisor is not the ordinary hook artifact")
        a = json.loads((out.parent / "bundle-a" / "a-binding.json").read_text())
        shared = {k: v for k, v in files.items() if k.startswith(("Contents/Resources/durio/", "Contents/Helpers/", "Contents/Frameworks/"))}
        if any(a["files"].get(k) != v for k, v in shared.items()) or not shared:
            raise ValueError("N resources differ from A (frontend/Gateway/runtime must be identical)")
        built_binding = {
            "candidateCommit": params["candidateCommit"], "candidateTree": params["candidateTree"],
            "hookCommit": params["hookCommit"], "hookTree": params["hookTree"],
            "n": {"bundle": str(lay["bundleN"]), "appSha256": c.sha(lay["binaryN"]),
                  "supervisorSha256": c.sha(lay["supervisorN"]), "files": files},
            "aBindingSha256": c.sha(out.parent / "bundle-a" / "a-binding.json"),
            "sourceBindingSha256": c.sha(lay["base"] / "source-binding.json"),
            "configSha256": c.sha(config), "noSign": True, "noBinaryPatching": True, "launched": False,
            "guardBinding": binding["guardSha256"],
        }
        c.bind(lay["base"] / "built-binding.json", built_binding)
        c.bind(out / "built-binding.json", built_binding)
        subprocess.run([sys.executable, "-B", c.HERE / "guard.py", "marker", params_path, "disable"], check=True)
        refused = subprocess.run([sys.executable, "-B", c.HERE / "launcher.py", params_path], env={}, capture_output=True)
        (out / "disabled-launcher.stderr.txt").write_bytes(refused.stderr)
        if refused.returncode != 64:
            raise ValueError("disabled launcher did not refuse")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    os.umask(0o022)
    main(sys.argv[1], sys.argv[2])
