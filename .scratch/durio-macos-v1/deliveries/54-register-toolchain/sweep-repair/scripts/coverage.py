"""只插桩 desktop 测试 crate；复用依赖，避免复制一套全量插桩依赖。

先验证 Cargo artifact 的 profile.test，绝不把普通宿主二进制当测试入口启动。
只运行 Toolchain 的合成夹具，明确排除 fork 风暴测试；用配套 LLVM 工具导出 LCOV。
"""
import json
import os
from pathlib import Path
import subprocess
import sys


root = Path.cwd().resolve()
delivery = root / ".scratch/durio-macos-v1/deliveries/54-register-toolchain/sweep-repair"
out = delivery / "checks/coverage-raw"
out.mkdir()
profiles = out / "profiles"
profiles.mkdir()
environment = os.environ.copy()
environment["CARGO_INCREMENTAL"] = "0"
environment["CARGO_TARGET_DIR"] = str(root / "target/mutator-target")
command = ["cargo", "rustc", "-p", "durio-desktop", "--tests", "--message-format=json", "--", "-C", "instrument-coverage"]
print("Build test artifact:", command, flush=True)
with (out / "build.jsonl").open("w") as stdout, (out / "build.stderr").open("w") as stderr:
    build = subprocess.run(command, env=environment, stdout=stdout, stderr=stderr, timeout=180)
if build.returncode:
    sys.stderr.write((out / "build.stderr").read_text())
    sys.exit(build.returncode)
artifacts = [json.loads(line) for line in (out / "build.jsonl").read_text().splitlines()]
tests = [a for a in artifacts if a.get("reason") == "compiler-artifact"
         and a["target"]["name"] == "durio-desktop" and a["profile"]["test"] and a.get("executable")]
assert len(tests) == 1, "must identify exactly one Cargo test artifact before running"
executable = tests[0]["executable"]
environment["LLVM_PROFILE_FILE"] = str(profiles / "%p-%m.profraw")
result = subprocess.run([executable, "toolchain::", "--color", "never", "--test-threads=4",
                         "--skip", "a_hung_login_shell_whose_children_keep_forking_leaves_nothing_behind"],
                        env=environment, timeout=90)
if result.returncode:
    sys.exit(result.returncode)
sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip()
triple = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
llvm = Path(sysroot) / "lib/rustlib" / triple / "bin"
raw = sorted(profiles.glob("*.profraw"))
assert raw, "the test artifact must produce coverage"
profdata = out / "coverage.profdata"
subprocess.run([str(llvm / "llvm-profdata"), "merge", "-sparse", *map(str, raw), "-o", str(profdata)], check=True)
lcov = root / "target/coverage/rust/54-toolchain/lcov.info"
lcov.parent.mkdir(parents=True, exist_ok=True)
with lcov.open("w") as stdout:
    subprocess.run([str(llvm / "llvm-cov"), "export", executable,
                    "--instr-profile=" + str(profdata), "--format=lcov",
                    str(root / "apps/desktop/src-tauri/src/toolchain.rs"),
                    str(root / "apps/desktop/src-tauri/src/toolchain/tests.rs")], stdout=stdout, check=True)
(out / "lcov.info").write_bytes(lcov.read_bytes())
print("LLVM coverage exported:", lcov)
