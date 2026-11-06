"""按协调者澄清生成最小measurement-only草案；只写归档，不应用diff、不运行Rust/测试。"""
import difflib
import hashlib
import json
from pathlib import Path
import subprocess

from mutator.functions import project_functions

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
PIN = "90a9c3a384994b7d04105b87a50bd74dc6dbf015"
OUT = O / "checks/fixture13-minimal-plan-90a9"
F = O / "fixtures/measurement13"
assert not OUT.exists()
OUT.mkdir(parents=True)


def source(file):
    return subprocess.check_output(["git", "show", f"{PIN}:{file}"], cwd=W).decode()


def replace_once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new, 1)


def append(text, part):
    return text.rstrip() + "\n\n" + part.rstrip() + "\n"


def patch(name, changes):
    result, records = [], []
    for file, (before, after) in sorted(changes.items()):
        for version, text in [("before", before), ("after", after)]:
            target = OUT / name / version / file
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text)
        result += difflib.unified_diff(before.splitlines(keepends=True), after.splitlines(keepends=True), fromfile="a/" + file if before else "/dev/null", tofile="b/" + file)
        records.append({"file": file, "before_sha256": hashlib.sha256(before.encode()).hexdigest(), "after_sha256": hashlib.sha256(after.encode()).hexdigest()})
    (OUT / f"{name}.diff").write_text("".join(result))
    return records


rm, files = "apps/desktop/src-tauri/src/run_manager.rs", "apps/desktop/src-tauri/src/run_manager/files.rs"
pure = {rm: (source(rm), append(source(rm), (F / "pure-ranges.rs").read_text())),
        files: (source(files), append(source(files), (F / "pure-files.rs").read_text()))}
pure_manifest = patch("pure-memory", pure)

tests = "apps/desktop/src-tauri/src/run_manager/tests.rs"
before = source(tests)
after = replace_once(before, "    let supervisors = SupervisorHub::start(\n", "    let mut supervisors = SupervisorHub::start(\n")
after = replace_once(after, "    supervisors.self_check().await;", """    // measurement-only：阴性对照指向自建空对象，不访问实际用户home或凭证目录。
    let synthetic_account_home = data.path().join("measurement-account-home");
    std::fs::create_dir_all(synthetic_account_home.join("Library/Keychains")).unwrap();
    supervisors.measurement_home(synthetic_account_home.clone());
    supervisors.self_check().await;""")
after = replace_once(after, "    let home = durio_platform::Platform::user_home(&durio_platform::current()).unwrap();", "    let home = synthetic_account_home;")
functions = [fn for fn in project_functions(after, W / tests, W) if fn.name == "drop" and "kill_fakes" in "".join(after.splitlines(keepends=True)[fn.start_line - 1:fn.end_line])]
assert len(functions) == 1
old_drop = """impl Drop for Fx {
    /// 用例在服务实例收束之前失败时，执行监督器随运行时被强制结束，实例的进程来不及收束：按记录的组长收回（票 65）。
    fn drop(&mut self) {
        crate::test_support::kill_fakes(&self.data);
        let store = self.store.lock().unwrap_or_else(|e| e.into_inner());
        crate::test_support::kill_unended_terminals(&store);
    }
}"""
after = replace_once(after, old_drop, "// measurement-only：本队列只运行已列出的普通Turn pilot；不做裸PID／组／枚举清理。")
after = append(after, "mod measurement_no_tools;")
pilot = {tests: (before, after)}

supervisor = "apps/desktop/src-tauri/src/supervisor.rs"
before = source(supervisor)
setter = """// measurement-only：仅替换测试对象的home参数；原start/probe/launch及Child策略不变。
#[cfg(test)]
impl SupervisorHub {
    pub(crate) fn measurement_home(&mut self, home: PathBuf) { self.home = home; }
}
"""
after = append(before, setter)
assert before.count(".kill_on_drop(true)") == after.count(".kill_on_drop(true)")
pilot[supervisor] = (before, after)

turns = "apps/desktop/src-tauri/src/run_manager/tests/turns.rs"
before = source(turns)
found = [fn for fn in project_functions(before, W / turns, W) if fn.name == "the_same_key_replays_only_the_same_turn_with_the_same_attachments"]
assert len(found) == 1
fn = found[0]
lines = before.splitlines(keepends=True)
start = fn.start_line - 1
while start > 0 and lines[start - 1].strip().startswith("#["):
    start -= 1
after = "".join(lines[:start]) + (F / "minimal-replay-turn.rs").read_text() + "\n" + "".join(lines[fn.end_line:])
pilot[turns] = (before, after)
pilot["apps/desktop/src-tauri/src/run_manager/tests/measurement_no_tools.rs"] = ("", (F / "minimal-no-tools.rs").read_text())
pilot_manifest = patch("ordinary-turn-pilot", pilot)

manifest = {"planning_pin": PIN, "final_pin": None, "product_or_worker_patch_applied": False,
            "rust_compiles": 0, "runtime_tests": 0, "mutants": 0, "pure_memory": pure_manifest, "ordinary_turn_pilot": pilot_manifest,
            "production_function_bodies_edited": False, "supervisor_child_policy_unchanged": True, "fake_upstream_file_unchanged": True,
            "requires_root_review_and_runtime_baseline": True,
            "retracted": "fixture13-plan-90a9提议已撤销，所有原材料保留；不应用cfg(test)改false或60sNode租约。"}
(OUT / "manifest.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"planning_pin": PIN, "pure_changed_files": len(pure_manifest), "pilot_changed_files": len(pilot_manifest), "product_writes": 0, "rust_compiles": 0, "runtime_tests": 0}))
