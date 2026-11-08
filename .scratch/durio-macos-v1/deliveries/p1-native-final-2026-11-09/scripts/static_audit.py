#!/usr/bin/env python3
"""静态审计：语法、禁令词、覆盖锚点与 socket 预算。不构建、不启动、不写源码。

python3 -B static_audit.py OUT.json
"""
import difflib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import nf_common as c
import prepare

ROOT = next(p for p in c.HERE.parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
SELF = Path(__file__).name
# (规则, 正则, 允许出现的 文件:理由)
RULES = [
    ("no-codesign", r"\bcodesign\b", {}),
    ("no-security-cli", r"(/usr/bin/security\b|[\"']security[\"']|^\s*security\s)", {}),
    ("no-tccutil", r"\btccutil\b", {}),
    ("no-keychain-api", r"(SecKeychain|SecItem|login_keychain)", {
        "prepare.py": "锚点文本：把产品的 login_keychain() 替换为 NoCredentials"}),
    ("keychain-paths", r"Library/Keychains", {
        "nf_common.py": "forbidden_roots 禁区常量与私有 acct/Library/Keychains 布局",
        "native_final_guard.rs.txt": "只核对私有 profile 账户下的空目录",
        "launcher.py": "只核对私有 profile 账户下的空目录"}),
    ("default-app-area", r"(app\.durio\.desktop\.dev|Application Support)", {
        "nf_common.py": "DEFAULT_ID 与禁区常量，只做词法比较",
        "native_final_guard.rs.txt": "负例夹具：重定向到默认区的 marker 必须被拒",
        "test_launcher.py": "负例：默认 identifier／默认区路径必须被拒"}),
    ("no-credential-env", r"(os\.environ\[|os\.getenv|std::env::var)", {
        "pipeline.py": "构建子进程只继承 USER／LOGNAME／LANG／HOME，不含凭证变量",
        "native_final_guard.rs.txt": "只读 HOME、DURIO_NF_ACCOUNT_HOME、DURIO_NF_NONCE",
        "prepare.py": "锚点文本：删除产品的模型环境读取改为空来源；账户主目录改读 launcher 给出的私有变量"}),
    ("no-launchservices", r"(\bopen -a\b|lsregister|launch_app|get_app_state|LSOpen)", {}),
    ("no-network", r"(urllib|import requests|http\.client|curl )", {}),
    ("signals", r"(\.kill\(|os\.kill|signal\.SIG|\bpkill\b|\bkillall\b)", {
        "controller.py": "仅二次实例超时时对本控制器刚启动且 image 已核对的子进程"}),
    ("no-real-home-reads", r"(Path\.home\(\)|expanduser\()", {
        "pipeline.py": "构建 PATH 加入 ~/.cargo/bin（只用于定位 cargo，不读取内容）"}),
]


def scan():
    findings = []
    for path in sorted(c.HERE.iterdir()):
        if path.name == SELF or not path.is_file():
            continue
        for number, line in enumerate(path.read_text().splitlines(), 1):
            for rule, pattern, allowed in RULES:
                if re.search(pattern, line):
                    findings.append({"rule": rule, "file": path.name, "line": number, "text": line.strip()[:160],
                                     "allowed": path.name in allowed, "why": allowed.get(path.name)})
    return findings


def syntax():
    results = {}
    for path in sorted(c.HERE.glob("*.py")):
        try:
            compile(path.read_text(), str(path), "exec")
            results[path.name] = "ok"
        except SyntaxError as error:
            results[path.name] = f"syntax error: {error}"
    for path in sorted(c.HERE.glob("*.sh")):
        proc = subprocess.run(["/bin/bash", "-n", str(path)], capture_output=True, text=True)
        results[path.name] = "ok" if proc.returncode == 0 else proc.stderr
    shellcheck = subprocess.run(["/usr/bin/which", "shellcheck"], capture_output=True).returncode == 0
    results["shellcheck"] = "available" if shellcheck else "not installed (skipped)"
    return results


def anchors():
    """在当前工作树的产品源码上内存应用全部覆盖，确认锚点仍唯一命中；不写文件。"""
    lay = c.layout({"base": "/private/tmp/nfaudit", "nIdentifier": "app.durio.tnfaudit"})
    report = {}
    for relative, transform in prepare.overlays(lay):
        before = (ROOT / relative).read_text()
        try:
            after = transform(before)
            delta = difflib.ndiff(before.splitlines(), after.splitlines())
            report[relative] = {"ok": True, "addedOrRemovedLines": sum(1 for d in delta if d[:2] in ("+ ", "- "))}
        except ValueError as error:
            report[relative] = {"ok": False, "error": str(error)}
    guard = prepare.guard_source(lay)
    report["native_final_guard.rs"] = {"ok": not any(f'"{k}"' in guard for k in ("@BASE@", "@ID@", "@MARKER@"))}
    return report


def rust_parse():
    """在源码副本中应用覆盖后用 rustfmt --check 解析（含全部子模块）；不编译、不运行 cargo。"""
    lay = c.layout({"base": "/private/tmp/nfaudit", "nIdentifier": "app.durio.tnfaudit"})
    rustfmt = Path.home() / ".cargo/bin/rustfmt"
    if not rustfmt.exists():
        return {"rustfmt": "not installed (skipped)"}
    results = {}
    with tempfile.TemporaryDirectory(prefix="nf-audit-") as temp:
        for tree in ("apps/desktop/src-tauri/src", "crates/platform/src"):
            shutil.copytree(ROOT / tree, Path(temp) / tree)
        for relative, transform in prepare.overlays(lay):
            if relative.endswith(".rs"):
                path = Path(temp) / relative
                path.write_text(transform(path.read_text()))
        (Path(temp) / "apps/desktop/src-tauri/src/native_final_guard.rs").write_text(prepare.guard_source(lay))
        for entry in ("apps/desktop/src-tauri/src/main.rs", "crates/platform/src/lib.rs"):
            proc = subprocess.run([str(rustfmt), "--edition", "2024", "--check", str(Path(temp) / entry)],
                                  capture_output=True, text=True)
            results[entry] = {"exit": proc.returncode, "errors": proc.stderr.lower().count("error"),
                              "formatDiffs": proc.stdout.count("Diff in "),
                              "diffFiles": sorted({line.split(" at line")[0].removeprefix("Diff in ").replace(os.path.realpath(temp) + "/", "")
                                                   for line in proc.stdout.splitlines() if line.startswith("Diff in ")})}
    return results


def budgets():
    lay = c.layout({"base": "/private/tmp/" + "x" * 12, "nIdentifier": "app.durio.t" + "y" * 16})
    worst = {name: c.socket_budget(p["data"]) for name, p in lay["profiles"].items()}
    return {"longestAllowedBase": worst, "ok": all(n < c.SOCKET_BUDGET for b in worst.values() for n in b.values())}


def main(out):
    head = subprocess.check_output(["git", "-C", str(ROOT), "rev-parse", "HEAD"], text=True).strip()
    report = {"worktreeHead": head, "syntax": syntax(), "anchors": anchors(), "socketBudget": budgets(), "rustParse": rust_parse(),
              "findings": scan()}
    report["unallowed"] = [f for f in report["findings"] if not f["allowed"]]
    report["ok"] = (all(v in ("ok",) or k == "shellcheck" for k, v in report["syntax"].items())
                    and all(v["ok"] for v in report["anchors"].values()) and report["socketBudget"]["ok"]
                    and all(v == "not installed (skipped)" or v["errors"] == 0 for v in report["rustParse"].values())
                    and not report["unallowed"])
    c.bind(out, report)
    print(json.dumps({"ok": report["ok"], "unallowed": len(report["unallowed"]), "findings": len(report["findings"])}))
    if not report["ok"]:
        raise SystemExit(1)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
