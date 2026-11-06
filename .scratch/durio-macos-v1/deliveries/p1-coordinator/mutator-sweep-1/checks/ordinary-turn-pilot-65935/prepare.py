"""只准备 ordinary Turn 四个位点：隔离副本、当前映射、静态审计和未执行的计划。"""
import ast
from collections import Counter, defaultdict
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from mutator.crapper_link import ensure_crapper
from mutator.functions import project_functions, sites_in_file

W = Path.cwd()
A = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
O = A / "checks/ordinary-turn-pilot-65935"
PIN = "65935cf00aea828eb946e307f59759d091f88335"
PREVIOUS = "856b102d0dbd544155836f79c16b32c9f602805e"
FROM = "1122a57c2a84b2b304b2d9baa2090496240826bb"
WORKER = W / "target/mutation-workers/ordinary-turn-65935"
TEST = "run_manager::tests::turns::the_same_key_replays_only_the_same_turn_with_the_same_attachments"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=W)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def once(source, before, after):
    assert source.count(before) == 1, before
    return source.replace(before, after, 1)


def body(source, function):
    return "".join(source.splitlines(True)[function.start_line - 1:function.end_line])


def unified(file, before, after):
    return "".join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True), fromfile="a/" + file if before else "/dev/null", tofile="b/" + file))


assert git("rev-parse", "HEAD").decode().strip() == PIN
subprocess.run(["git", "merge-base", "--is-ancestor", PREVIOUS, PIN], check=True, cwd=W)
assert not git("diff", PREVIOUS, PIN, "--", str(A.relative_to(W)))
assert not git("diff", "--name-only") and not git("diff", "--cached", "--name-only")
assert not WORKER.exists() and not (O / "manifest.json").exists(), "retain existing preparation"

old_diff = A / "checks/fixture13-minimal-plan-90a9/ordinary-turn-pilot.diff"
old_check = subprocess.run(["git", "apply", "--check", str(old_diff)], cwd=W, capture_output=True, text=True)
(O / "original-diff.apply-check.stdout.txt").write_text(old_check.stdout)
(O / "original-diff.apply-check.stderr.txt").write_text(old_check.stderr)
dump(O / "original-diff.apply-check.json", {"argv": ["git", "apply", "--check", str(old_diff)], "exit_code": old_check.returncode, "original_diff_sha256": sha(old_diff.read_bytes()), "rust_runs": 0, "product_patch_applied": False})

tracked = [p.decode() for p in git("ls-files", "-z").split(b"\0") if p and not p.startswith(b".scratch/")]
originals = {file: (W / file).read_bytes() for file in tracked}
WORKER.mkdir(parents=True)
for file, content in originals.items():
    assert not (W / file).is_symlink(), file
    target = WORKER / file
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(content)

tests = "apps/desktop/src-tauri/src/run_manager/tests.rs"
supervisor = "apps/desktop/src-tauri/src/supervisor.rs"
turns = "apps/desktop/src-tauri/src/run_manager/tests/turns.rs"
helper = "apps/desktop/src-tauri/src/run_manager/tests/measurement_no_tools.rs"
changes = {}
before = originals[tests].decode()
after = once(before, "    let supervisors = SupervisorHub::start(\n", "    let mut supervisors = SupervisorHub::start(\n")
after = once(after, "    supervisors.self_check().await;", """    // measurement-only：在任何 authorize/probe 之前换成自建空账户 home。
    let synthetic_account_home = data.path().join("measurement-account-home");
    std::fs::create_dir_all(synthetic_account_home.join("Library/Keychains")).unwrap();
    supervisors.measurement_home(synthetic_account_home.clone());
    supervisors.self_check().await;""")
after = once(after, "    let home = durio_platform::Platform::user_home(&durio_platform::current()).unwrap();", "    let home = synthetic_account_home;")
drop = """impl Drop for Fx {
    /// 用例在服务实例收束之前失败时，执行监督器随运行时被强制结束，实例的进程来不及收束：按记录的组长收回（票 65）。
    fn drop(&mut self) {
        crate::test_support::kill_fakes(&self.data);
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        crate::test_support::kill_unended_terminals(&store);
    }
}"""
after = once(after, drop, "// measurement-only：只移除 Fx 的额外裸 PID/组/数据库枚举清理；本副本只准运行 ordinary Turn pilot。")
after += "\nmod measurement_no_tools;\n"
changes[tests] = (before.encode(), after.encode())

before = originals[supervisor]
after = before + b"\n" + """// measurement-only：只改测试对象的参数，不改任何生产函数或 Child 策略。
#[cfg(test)]
impl SupervisorHub {
    pub(crate) fn measurement_home(&mut self, home: PathBuf) {
        self.home = home;
    }
}
""".encode()
changes[supervisor] = (before, after)

before = originals[turns].decode()
found = [fn for fn in project_functions(before, W / turns, W) if fn.name == TEST.rsplit("::", 1)[-1]]
assert len(found) == 1
fn = found[0]
lines = before.splitlines(True)
start = fn.start_line - 1
while start > 0 and lines[start - 1].strip().startswith("#["):
    start -= 1
after = "".join(lines[:start]) + (O / "ordinary_turn.rs").read_text() + "\n" + "".join(lines[fn.end_line:])
changes[turns] = (before.encode(), after.encode())
changes[helper] = (b"", (O / "measurement_no_tools.rs").read_bytes())

fixture = ""
records = []
for file, (before, after) in changes.items():
    target = WORKER / file
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(after)
    for label, data in [("before", before), ("after", after)]:
        snapshot = O / "sources" / label / file
        snapshot.parent.mkdir(parents=True, exist_ok=True)
        snapshot.write_bytes(data)
    fixture += unified(file, before, after)
    records.append({"file": file, "before_sha256": sha(before), "after_sha256": sha(after)})
(O / "fixture.diff").write_text(fixture)

preserved = []
for file in ["apps/desktop/src-tauri/src/run_manager.rs", supervisor, "apps/desktop/src-tauri/src/gateway.rs", "apps/desktop/src-tauri/src/test_support.rs"]:
    before, after = originals[file].decode(), (WORKER / file).read_text()
    current_functions = project_functions(after, W / file, W)
    for fn in project_functions(before, W / file, W):
        candidates = [f for f in current_functions if f.namespace == fn.namespace and f.name == fn.name and f.start_line == fn.start_line and f.end_line == fn.end_line]
        assert len(candidates) == 1 and body(before, fn) == body(after, candidates[0]), (file, fn)
    preserved.append({"file": file, "before_sha256": sha(before.encode()), "after_sha256": sha(after.encode()), "all_existing_function_bodies_unchanged": True, "entire_file_unchanged": before == after})

# 只借既有固定依赖；Gateway 本身和 workspace protocol 指向 worker 源码。
links = []
for rel, target in [("node_modules", W / "node_modules"), ("apps/desktop/sidecars", W / "apps/desktop/sidecars")]:
    link = WORKER / rel
    link.symlink_to(target, target_is_directory=True)
    links.append({"link": str(link), "target": str(target)})
modules = WORKER / "packages/gateway/node_modules"
modules.mkdir()
for entry in (W / "packages/gateway/node_modules").iterdir():
    link = modules / entry.name
    if entry.name == "@durio":
        link.mkdir()
        for dependency in entry.iterdir():
            target = WORKER / "packages/protocol" if dependency.name == "protocol" else dependency.resolve()
            (link / dependency.name).symlink_to(target, target_is_directory=True)
            links.append({"link": str(link / dependency.name), "target": str(target)})
    else:
        link.symlink_to(entry.resolve(), target_is_directory=entry.is_dir())
        links.append({"link": str(link), "target": str(entry.resolve())})

runtime_files = [W / "apps/desktop/sidecars/node/bin/node", W / "packages/gateway/node_modules/@earendil-works/pi-coding-agent/package.json", W / "packages/gateway/node_modules/@earendil-works/pi-ai/package.json", W / "pnpm-lock.yaml"]
runtime = {str(path): sha(path.read_bytes()) for path in runtime_files}
versions = {path.parent.name: json.loads(path.read_text()).get("version") for path in runtime_files if path.name == "package.json"}
local = WORKER / ".measurement-ordinary"
(local / "tmp").mkdir(parents=True)
dump(local / "runtime-manifest.json", {"files": runtime, "versions": versions, "links": links})
dump(O / "runtime-manifest.json", {"files": runtime, "versions": versions, "links": links})
command = (A / "checks/fixture14-memory-85de/command.py").read_text()
tree = ast.parse(command)
assignment = next(node for node in tree.body if isinstance(node, ast.Assign) and any(isinstance(target, ast.Name) and target.id == "TESTS" for target in node.targets))
clines = command.splitlines(True)
command = "".join(clines[:assignment.lineno - 1]) + f"TESTS = {{{TEST!r}}}\n" + "".join(clines[assignment.end_lineno:])
command = once(command, "import json\n", "import hashlib\nimport json\n")
command = once(command, "assert len(args) == 12", "assert len(args) == 13")
command = once(command, '["--", "--exact", "--color", "never", "--test-threads=1"]', '["--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]')
command = once(command, '    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)\n', '    assert os.environ.get("CARGO_TARGET_DIR") == str(TARGET)\n    assert os.environ.get("TMPDIR") == str(ROOT / ".measurement-ordinary/tmp") + "/"\n    if not runtime_matches():\n        return 125\n')
dependency_check = '''def runtime_matches():
    manifest = json.loads((ROOT / ".measurement-ordinary/runtime-manifest.json").read_text())
    for path, expected in manifest["files"].items():
        if hashlib.sha256(Path(path).read_bytes()).hexdigest() != expected:
            emit("runtime_dependency_invalid", path=path)
            return False
    return True


'''
command = once(command, "def main():\n", dependency_check + "def main():\n")
command = once(command, '    emit("command_complete", exit_code=process.returncode, signals_sent=0, elapsed_seconds=time.monotonic() - started)\n', '    if not runtime_matches():\n        return 125\n    emit("command_complete", exit_code=process.returncode, signals_sent=0, elapsed_seconds=time.monotonic() - started)\n')
command = command.replace("仅用于本批 11 点的有限 cargo 命令；当前准备阶段不执行本文件。", "仅用于本次 ordinary Turn 四点 pilot；当前准备阶段不执行本文件。")
(O / "command.py").write_text(command)
(local / "command.py").write_text(command)
ast.parse(command)
ast.parse((O / "prepare.py").read_text())

inputs = ["apps/desktop/src-tauri/src", "apps/desktop/src-tauri/Cargo.toml", "apps/desktop/src-tauri/build.rs", "apps/desktop/src-tauri/tauri.conf.json", "apps/desktop/src-tauri/capabilities", "apps/desktop/src-tauri/icons", "crates", "packages/gateway/src", "packages/gateway/package.json", "packages/protocol/src", "packages/protocol/package.json", "scripts/fake-upstream", "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml", ".measurement-ordinary/command.py", ".measurement-ordinary/runtime-manifest.json"]
environment = {"CARGO_TARGET_DIR": str(W / "target/mutator-target"), "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "2", "RUST_TEST_THREADS": "1", "LC_ALL": "C", "TZ": "UTC", "RUST_BACKTRACE": "0", "TMPDIR": str(local / "tmp") + "/"}
dump(O / "environment.json", environment)
argv = [sys.executable, str(local / "command.py"), "cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop", TEST, "--", "--exact", "--color", "never", "--test-threads=1", "--show-output"]
for phase in ["green", "mutant"]:
    dump(O / ("baseline.plan.json" if phase == "green" else "mutant.plan.json"), {"argv": argv, "parser": "cargo", "phase": phase, "inputs": inputs, "expectedTests": [TEST], "timeoutMs": 2147483647, "environment": "macOS arm64；固定产品65935cf00aea828eb946e307f59759d091f88335；同一ordinary Turn measurement fixture、真实RunManager→Gateway/Pi1.4.0→假上游、hi/临时a/b附件；真实startup self_check保留，仅替换测试home；Gateway HOME和所有tempdir合成；生产owned Child策略原字节；无额外裸PID/组/KILL清理；CARGO_INCREMENTAL=0、CARGO_BUILD_JOBS=2、RUST_TEST_THREADS=1、LC_ALL=C、TZ=UTC、RUST_BACKTRACE=0；TMPDIR固定本worker；默认捕获加--show-output保存fixture proof；900s单命令上限，异常只对正PID/start/cwd核实的本次后代TERM，未知或不退出保留INVALID"})

prior = json.loads((A / "summary/resume-13-prep/remaining62-static-map.json").read_text())
selected = [row for row in prior["rows"] if row["file"] == "apps/desktop/src-tauri/src/run_manager.rs" and row["form"] in {"start_run", "receipted", "accept_new"}]
assert len(selected) == 4
mapped = []
for number, row in enumerate(selected, 1):
    file = row["file"]
    old = git("show", FROM + ":" + file).decode()
    current = originals[file].decode()
    def owned(text):
        owners = [f for f in project_functions(text, W / file, W) if f.name == row["form"] and f.namespace == row["namespace"]]
        assert len(owners) == 1
        return owners[0]
    a, b = owned(old), owned(current)
    old_sites = [s for s in sites_in_file(old, W / file, W, file) if a.start_line <= s.line <= a.end_line]
    new_sites = [s for s in sites_in_file(current, W / file, W, file) if b.start_line <= s.line <= b.end_line]
    assert [(s.description, s.original, s.mutant) for s in old_sites] == [(s.description, s.original, s.mutant) for s in new_sites], row
    candidates = [s for s in old_sites if s.line == row["line_1122"] and s.description == row["mutation"]]
    original = candidates[row["same_description_occurrence"] - 1]
    site = new_sites[old_sites.index(original)]
    assert (site.original, site.mutant) == (row["original_token"], row["replacement_token"])
    data = current.encode()
    assert data[site.start:site.end].decode() == site.original
    mutant = data[:site.start] + site.mutant.encode() + data[site.end:]
    name = f"o{number:02d}-{row['form']}-{site.line}"
    diagnostic = "empty idempotency key is refused" if number == 1 else "same submission replays the original run" if row["form"] == "receipted" else "maximum key creates a new run"
    path = O / "mutants" / (name + ".diff")
    path.parent.mkdir(exist_ok=True)
    path.write_text(unified(file, data, mutant))
    mapped.append({**row, "id": name, "candidate": PIN, "current_line": site.line, "worker_token_byte_range": [site.start, site.end], "current_function_sha256": sha(body(current, b).encode()), "old_function_sha256": sha(body(old, a).encode()), "function_unchanged_since_1122": body(current, b) == body(old, a), "current_file_sha256": sha(data), "source_site_sequence_unchanged": True, "test": TEST, "failureContains": [diagnostic], "runtime_authorized": False, "mutant_diff_sha256": sha(path.read_bytes())})
    dump(O / "comparisons" / (name + ".json"), {"baseline": str(O / "runs/baseline/receipt.json"), "mutant": str(O / "runs" / name / "receipt.json"), "changedInputs": [file], "failureContains": [diagnostic]})
    if body(current, b) != body(old, a):
        (O / (row["form"] + ".source-drift.diff")).write_text(unified(file, body(old, a).encode(), body(current, b).encode()))
dump(O / "source-map.json", {"candidate": PIN, "from_product": FROM, "rows": mapped})

remaining = [r for r in prior["rows"] if r["safety_bucket"] == "RUNMANAGER_FX_TEARDOWN_GATE" and not (r["file"] == "apps/desktop/src-tauri/src/run_manager.rs" and r["form"] in {"start_run", "receipted", "accept_new"})]
assert len(remaining) == 42
groups = defaultdict(list)
for row in remaining:
    groups[(row["ticket"], row["file"], row["form"])].append({"old_line": row["line_1122"], "mutation": row["mutation"]})
dump(O / "readonly-remaining-groups.json", {"runtime_authorized": False, "remaining_fx_points": 42, "ticket_counts": dict(Counter(r["ticket"] for r in remaining)), "groups": [{"ticket": k[0], "file": k[1], "form": k[2], "count": len(v), "sites": v} for k, v in groups.items()], "home_probe": [r for r in prior["rows"] if r["safety_bucket"] == "SUPERVISOR_PROBE_BLOCKED"], "home_probe_runtime_authorized": False, "limits": "only grouping from retained checkpoint plus current source audit for the selected four; no broad Fx fixture claim and no other execution"})

c = ensure_crapper()
syntax = []
for file, (_, data) in changes.items():
    _, tree = c.languages.treesitter.parse(data.decode(), "rust")
    assert not tree.root_node.has_error, file
    syntax.append({"file": file, "error_nodes": False})
for row in mapped:
    data = originals[row["file"]]
    a, b = row["worker_token_byte_range"]
    mutant = data[:a] + row["replacement_token"].encode() + data[b:]
    _, tree = c.languages.treesitter.parse(mutant.decode(), "rust")
    assert not tree.root_node.has_error, row["id"]
check = subprocess.run(["git", "apply", "--check", str(O / "fixture.diff")], cwd=W, capture_output=True, text=True)
(O / "fixture.apply-check.stdout.txt").write_text(check.stdout)
(O / "fixture.apply-check.stderr.txt").write_text(check.stderr)
assert check.returncode == 0
assert all((W / file).read_bytes() == content for file, content in originals.items())
assert all((WORKER / file).read_bytes() == content for file, content in originals.items() if file not in changes)
dump(O / "source-manifest.json", {"candidate": PIN, "worker": str(WORKER), "root_files": {file: sha(data) for file, data in originals.items()}, "worker_files": {file: sha((WORKER / file).read_bytes()) for file in tracked}, "added_helper": {helper: sha((WORKER / helper).read_bytes())}, "command_sha256": sha(command.encode()), "runtime_manifest_sha256": sha((local / "runtime-manifest.json").read_bytes())})
dump(O / "static-checks.json", {"candidate": PIN, "python_AST": "PASS", "rust_tree_sitter_syntax": syntax, "mutant_text_syntax_count": 4, "new_fixture_apply_check": check.returncode, "owning_product_unchanged": True, "production_functions_preserved": preserved, "rust_compiles": 0, "runtime_tests": 0, "typecheck": "NOT_RUN"})
dump(O / "manifest.json", {"prepared_at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "candidate": PIN, "previous_sweep": PREVIOUS, "ff_performed": True, "all_old_archive_bytes_unchanged": True, "worker": str(WORKER), "fixture_files": records, "fixture_diff_sha256": sha(fixture.encode()), "old_fixture_diff_sha256": sha(old_diff.read_bytes()), "original_diff_apply_check": old_check.returncode, "mutant_sites": 4, "others_grouped_readonly": 42, "home_probe_unrun": True, "rust_compiles": 0, "runtime_tests": 0, "mutants_run": 0, "baseline_authorized": False, "production_source_changed": False, "raw_or_target_deleted": False, "node_sdk_versions": versions, "requires_root_read_before_single_baseline": True})
print(json.dumps({"candidate": PIN, "worker": str(WORKER), "fixture_sha256": sha(fixture.encode()), "mapped_sites": len(mapped), "readonly_other_fx": len(remaining), "original_diff_apply_check": old_check.returncode, "rust_runs": 0}, ensure_ascii=False))
