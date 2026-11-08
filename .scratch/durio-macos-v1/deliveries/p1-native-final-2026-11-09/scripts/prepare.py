#!/usr/bin/env python3
"""物化候选源码：原样副本 src（普通 A 与共享前端／Gateway／staging）和隔离壳副本 src-n（N）。

不构建、不启动 App。用法：prepare.py PARAMS.json
覆盖只做文本替换并逐个断言命中次数；锚点在最终候选上不再成立时直接失败，由人工重审而不是放宽匹配。
"""
import difflib
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile

import nf_common as c

PATHS = ["Cargo.toml", "Cargo.lock", "pnpm-lock.yaml", "pnpm-workspace.yaml", "package.json",
         "tsconfig.base.json", "apps", "crates", "packages", "scripts"]
NODE_MODULES = ["node_modules", "apps/desktop/node_modules", "packages/gateway/node_modules"]


def once(source, before, after):
    if source.count(before) != 1:
        raise ValueError(f"anchor must occur exactly once: {before[:80]!r}")
    return source.replace(before, after, 1)


def rename_lock(source):
    for old, new, count in [("durio-desktop", c.N_BINARY, 1), ("durio-platform", c.N_PLATFORM, 3),
                            ("durio-supervisor", c.N_SUPERVISOR_LIB, 2)]:
        if source.count(f'"{old}"') != count:
            raise ValueError(f"Cargo.lock reference count changed for {old}")
        source = source.replace(f'"{old}"', f'"{new}"')
    return source


def alias(source, name, package):
    return once(source, f"{name} = {{ path = ", f'{name} = {{ package = "{package}", path = ')


def main_rs(source):
    source = "mod native_final_guard;\n" + source
    # ① Builder 之前：先校验并把 app 目录覆盖到私有 profile。
    source = once(source, "fn main() {\n    tauri::Builder::default()",
                  "fn main() {\n    let mut context = tauri::generate_context!();\n"
                  "    if let Err(error) = native_final_guard::before_builder(&mut context) {\n"
                  "        eprintln!(\"[native-final] refused before Builder: {error}\");\n"
                  "        std::process::exit(64);\n    }\n    tauri::Builder::default()")
    source = once(source, "        .build(tauri::generate_context!())", "        .build(context)")
    # ② 真实实例认领之前：核对 Tauri 实际解析的路径。
    source = once(source, "fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {\n    match claim_instance(app) {",
                  "fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {\n"
                  "    native_final_guard::before_claim(app)?;\n    match claim_instance(app) {")
    # ③ 空模型来源与 NoCredentials：不读进程环境，不访问钥匙串。
    source = once(source, "        Box::new(|name| std::env::var(name).ok()),", "        Box::new(|_: &str| None::<String>),")
    source = once(source, "        Arc::new(durio_platform::login_keychain()),", "        Arc::new(native_final_guard::NoCredentials),")
    # ④ 记录实际 WKWebView 是否持久（只改这一行；覆盖映射排除它）。
    return once(source, "    window.build()?;\n", "    native_final_guard::record_webview(window.build()?);\n")


def overlays(lay):
    """(相对路径, 变换) 列表；static_audit.py 也用它在当前源码上核对锚点。"""
    return [
        ("Cargo.lock", rename_lock),
        ("apps/desktop/src-tauri/Cargo.toml", lambda s: alias(alias(
            once(s, 'name = "durio-desktop"', f'name = "{c.N_BINARY}"'),
            "durio-platform", c.N_PLATFORM), "durio-supervisor", c.N_SUPERVISOR_LIB)),
        ("crates/platform/Cargo.toml", lambda s: once(s, 'name = "durio-platform"', f'name = "{c.N_PLATFORM}"')),
        ("crates/supervisor/Cargo.toml", lambda s: alias(
            once(s, 'name = "durio-supervisor"', f'name = "{c.N_SUPERVISOR_LIB}"'), "durio-platform", c.N_PLATFORM)),
        ("apps/desktop/src-tauri/tauri.conf.json", lambda s: once(
            once(s, f'"identifier": "{c.DEFAULT_ID}"', f'"identifier": "{lay["id"]}"'),
            '"productName": "durio"', f'"productName": "{c.N_PRODUCT}"')),
        ("apps/desktop/src-tauri/src/main.rs", main_rs),
        # 账户主目录只取自有 launcher 给出的私有目录；缺失即失败，不回退到账户记录。
        ("crates/platform/src/macos.rs", lambda s: once(
            s, 'account_field(|entry| entry.pw_dir, "主目录")',
            'std::env::var_os("DURIO_NF_ACCOUNT_HOME").map(PathBuf::from)'
            '.ok_or_else(|| io::Error::other("native-final account home missing"))')),
    ]


def guard_source(lay):
    text = (c.HERE / "native_final_guard.rs.txt").read_text()
    for key, value in (("@BASE@", str(lay["base"])), ("@ID@", lay["id"]), ("@MARKER@", c.TEST_MARKER)):
        text = once(text, f'"{key}"', f'"{value}"')
    return text


def clone(source, destination):
    """APFS clonefile 递归副本；拒绝 symlink 起点与既有目标。"""
    if source.is_symlink() or destination.exists():
        raise ValueError((source, destination))
    destination.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["/bin/cp", "-cRP", str(source), str(destination)], check=True)


def main(params_path):
    params = c.load_params(params_path)
    lay = c.layout(params)
    repo = c.Path(params["intRepo"])
    head = subprocess.check_output(["git", "-C", str(repo), "rev-parse", "HEAD"], text=True).strip()
    if head != params["candidateCommit"] or subprocess.check_output(["git", "-C", str(repo), "status", "--porcelain"]):
        raise ValueError("INT must be clean at the bound candidate")
    evidence = c.Path(params["evidenceRoot"]) / "prepare"
    evidence.mkdir(parents=True)
    dirs = [lay["src"], lay["srcN"], lay["work"], lay["workspace"], lay["holder"], lay["frozenA"].parent,
            lay["bundleN"].parent]
    for prof in lay["profiles"].values():
        dirs += [prof["home"], prof["keychains"], prof["data"], prof["config"], prof["localData"],
                 prof["cache"], prof["log"], prof["tmp"], prof["out"], prof["profraw"]]
    for directory in dirs:
        c.inside(lay["base"], directory).mkdir(mode=0o700, parents=True, exist_ok=directory == lay["bundleN"].parent)
    archive = subprocess.check_output(["git", "-C", str(repo), "archive", params["candidateCommit"], "--", *PATHS])
    for target in (lay["src"], lay["srcN"]):
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(target, filter="data")
    product = {str(p.relative_to(lay["src"])): c.sha(p) for p in sorted(lay["src"].rglob("*")) if p.is_file()}
    changed, patch = {}, []
    for relative, transform in overlays(lay):
        path = lay["srcN"] / relative
        before = path.read_text()
        after = transform(before)
        path.write_text(after)
        changed[relative] = c.sha(path)
        patch += difflib.unified_diff(before.splitlines(True), after.splitlines(True), "a/" + relative, "b/" + relative)
    guard = lay["srcN"] / "apps/desktop/src-tauri/src/native_final_guard.rs"
    with guard.open("x") as f:
        f.write(guard_source(lay))
    (evidence / "test-shell.patch").write_text("".join(patch))
    for relative in NODE_MODULES:
        clone(repo / relative, lay["src"] / relative)
    clone(c.Path(params["sidecars"]), lay["src"] / "apps/desktop/sidecars")
    budgets = {name: c.socket_budget(p["data"]) for name, p in lay["profiles"].items()}
    if any(n >= c.SOCKET_BUDGET for b in budgets.values() for n in b.values()):
        raise ValueError("socket budget exceeded")
    binding = {
        "candidateCommit": params["candidateCommit"], "candidateTree": params["candidateTree"],
        "productSha256": product, "shellOverlaySha256": changed, "guardSha256": c.sha(guard),
        "guardTemplateSha256": c.sha(c.HERE / "native_final_guard.rs.txt"),
        "testShellPatchSha256": c.sha(evidence / "test-shell.patch"),
        "nodeModulesMeta": {r: c.sha(lay["src"] / r / ".modules.yaml") for r in NODE_MODULES[:1]},
        "socketUtf8Bytes": budgets, "identifierN": lay["id"],
    }
    c.bind(lay["base"] / "source-binding.json", binding)
    c.bind(evidence / "source-binding.json", binding)
    print(json.dumps({"prepared": str(lay["base"]), "overlays": sorted(changed)}))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    os.umask(0o022)
    main(sys.argv[1])
