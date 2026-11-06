"""固定 85de 候选：只建立测量副本、精确映射、diff 和计划，不运行 Rust。"""
import ast
from collections import Counter
import datetime
import difflib
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from mutator.functions import project_functions, sites_in_file

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
OUT = O / "checks/fixture14-memory-85de"
PIN = "85defb3ad6492353170bc7bbddfbba4379a80fb9"
FROM = "1122a57c2a84b2b304b2d9baa2090496240826bb"
OLD_SWEEP = "dd662c9541a33cbc38ebfccc6699b9ef68894c78"
WORKER = W / "target/mutation-workers/resume14-memory-85de"
PREV = O / "checks/fixture13-minimal-plan-90a9"


def git(*args):
    return subprocess.check_output(["git", *args], cwd=W)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def diff(file, before, after):
    return "".join(difflib.unified_diff(before.decode().splitlines(True), after.decode().splitlines(True), fromfile="a/" + file, tofile="b/" + file))


def body(source, function):
    return "".join(source.splitlines(True)[function.start_line - 1:function.end_line])


def once(text, before, after):
    assert text.count(before) == 1, before
    return text.replace(before, after, 1)


assert git("rev-parse", "HEAD").decode().strip() == PIN
subprocess.run(["git", "merge-base", "--is-ancestor", OLD_SWEEP, PIN], cwd=W, check=True)
assert git("diff", OLD_SWEEP, PIN, "--", str(O.relative_to(W))) == b""
assert not git("diff", "--name-only") and not git("diff", "--cached", "--name-only")
assert not (OUT / "manifest.json").exists(), "preserve completed preparation"
resuming_owned_preparation = WORKER.exists()
if resuming_owned_preparation:
    assert (OUT / "prepare-attempt-1.json").is_file(), "existing worker needs explicit ownership evidence"
tracked = [p.decode() for p in git("ls-files", "-z").split(b"\0") if p and not p.startswith(b".scratch/")]
initial = {file: sha((W / file).read_bytes()) for file in tracked}
if not resuming_owned_preparation:
    WORKER.mkdir(parents=True)
    for file in tracked:
        source, target = W / file, WORKER / file
        assert not source.is_symlink(), file
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    assert {file: sha((WORKER / file).read_bytes()) for file in tracked} == initial

rm = "apps/desktop/src-tauri/src/run_manager.rs"
files = "apps/desktop/src-tauri/src/run_manager/files.rs"
tc = "apps/desktop/src-tauri/src/turn_context.rs"
ranges_fixture = (O / "fixtures/measurement13/pure-ranges.rs").read_text()
ranges_fixture = once(ranges_fixture, 'assert_eq!(super::seq_range(7, 7), "7");', 'assert_eq!(super::seq_range(7, 7), "7", "single sequence keeps its number");')
ranges_fixture = once(ranges_fixture, 'assert_eq!(super::seq_range(7, 11), "7–11");', 'assert_eq!(super::seq_range(7, 11), "7–11", "range keeps both ends");')
files_fixture = (O / "fixtures/measurement13/pure-files.rs").read_text()
files_fixture = once(files_fixture, "assert!(life.take_step(&read(2)));", 'assert!(life.take_step(&read(2)), "finished file call accepts its next read step");')
files_fixture = once(files_fixture, "(2, true, true, true));", '(2, true, true, true), "accepted read keeps its number kind and in-step state");')
files_fixture = once(files_fixture, "assert!(life.take_step(&write));", 'assert!(life.take_step(&write), "finished file call accepts its next write step");')
files_fixture = once(files_fixture, '(busy_in(&busy, "workspace").paths, ["other.md", "same.md"]);', '(busy_in(&busy, "workspace").paths, ["other.md", "same.md"], "finishing one writer keeps both active paths");')
fixture_diff = ""
fixture_records = []
for file, fixture in [(rm, ranges_fixture), (files, files_fixture)]:
    before = (W / file).read_bytes()
    after = before + b"\n" + fixture.rstrip().encode() + b"\n"
    assert after.startswith(before)
    assert (WORKER / file).read_bytes() in [before, after], "retain unknown worker changes"
    fixture_diff += diff(file, before, after)
    (WORKER / file).write_bytes(after)
    for label, data in [("candidate", before), ("fixture", after)]:
        target = OUT / "sources" / label / file
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    prior_functions = project_functions(before.decode(), W / file, W)
    current_functions = project_functions(after.decode(), W / file, W)
    for fn in prior_functions:
        matching = [f for f in current_functions if (f.namespace, f.name, f.start_line, f.end_line) == (fn.namespace, fn.name, fn.start_line, fn.end_line)]
        assert len(matching) == 1 and body(before.decode(), fn) == body(after.decode(), matching[0]), fn
    fixture_records.append({"file": file, "candidate_sha256": sha(before), "fixture_sha256": sha(after), "existing_function_count": len(prior_functions), "existing_function_bytes_unchanged": True})
assert all(sha((WORKER / file).read_bytes()) == initial[file] for file in tracked if file not in {rm, files}), "retain unknown worker changes"
(OUT / "pure-memory.diff").write_text(fixture_diff)
command = (OUT / "command.py").read_bytes()
(WORKER / ".measurement14").mkdir(exist_ok=True)
(WORKER / ".measurement14/command.py").write_bytes(command)
for script in [OUT / "command.py", OUT / "prepare.py"]:
    ast.parse(script.read_text())

names = {
    "ranges": "run_manager::sweep_memory_ranges::one_sequence_is_a_number_and_a_range_keeps_both_ends",
    "refused": "run_manager::files::sweep_memory_files::only_a_file_call_with_a_finished_previous_step_accepts_the_next_number",
    "accepted": "run_manager::files::sweep_memory_files::accepted_steps_keep_their_number_kind_and_completion_boundary",
    "busy": "run_manager::files::sweep_memory_files::finishing_one_writer_keeps_the_other_writers_busy_and_announces_the_remaining_paths",
    "blob": "turn_context::tests::an_instruction_file_over_the_limit_is_cut_at_a_character_boundary_and_marked_truncated",
}
ENV = {
    "CARGO_TARGET_DIR": str(W / "target/mutator-target"),
    "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "2", "RUST_TEST_THREADS": "1",
    "LC_ALL": "C", "TZ": "UTC", "RUST_BACKTRACE": "0",
}
environment = "macOS arm64；固定产品85defb3ad6492353170bc7bbddfbba4379a80fb9；fixture14只附加纯内存测试，Blob复用原临时测试；无Fx/Gateway/Supervisor/项目进程/真实模型/真实Keychain/实际用户home文件；共享target/mutator-target，CARGO_INCREMENTAL=0、CARGO_BUILD_JOBS=2、RUST_TEST_THREADS=1、LC_ALL=C、TZ=UTC、RUST_BACKTRACE=0；RLIMIT_CORE=0；正PID+start+cwd核实后才TERM，900s上限，超时/信号/残留均INVALID"
inputs = ["apps/desktop/src-tauri/src", "apps/desktop/src-tauri/Cargo.toml", "apps/desktop/src-tauri/build.rs", "apps/desktop/src-tauri/tauri.conf.json", "apps/desktop/src-tauri/capabilities", "apps/desktop/src-tauri/icons", "crates", "packages/gateway/src", "scripts/fake-upstream", "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml", ".measurement14/command.py"]
for scope, test in names.items():
    argv = [sys.executable, str(WORKER / ".measurement14/command.py"), "cargo", "test", "-p", "durio-desktop", "--bin", "durio-desktop", test, "--", "--exact", "--color", "never", "--test-threads=1"]
    for phase in ["green", "mutant"]:
        dump(OUT / "plans" / f"{scope}.{phase}.json", {"argv": argv, "parser": "cargo", "phase": phase, "inputs": inputs, "expectedTests": [test], "timeoutMs": 2147483647, "environment": environment})

previous = json.loads((O / "summary/resume-13-prep/remaining62-static-map.json").read_text())
selected = [r for r in previous["rows"] if r["safety_bucket"] in {"PURE_DIRECT_FIXTURE_NEEDED", "PURE_TEMP_BLOB_TIMEOUT_INVALID"}]
assert len(selected) == 11
rows = []
for row in selected:
    file = row["file"]
    old = git("show", FROM + ":" + file).decode()
    candidate = (W / file).read_text()
    fixture = (WORKER / file).read_text()
    def owner(text):
        found = [f for f in project_functions(text, W / file, W) if f.name == row["form"] and f.namespace == row["namespace"]]
        assert len(found) == 1, (file, row, found)
        return found[0]
    a, b, c = owner(old), owner(candidate), owner(fixture)
    assert body(old, a) == body(candidate, b) == body(fixture, c)
    line = b.start_line + row["line_1122"] - a.start_line
    prior_sites = [s for s in sites_in_file(old, W / file, W, file) if s.line == row["line_1122"] and s.description == row["mutation"]]
    target_sites = [s for s in sites_in_file(fixture, WORKER / file, WORKER, file) if s.line == line and s.description == row["mutation"]]
    nth = row["same_description_occurrence"] - 1
    x, y = prior_sites[nth], target_sites[nth]
    assert (x.original, x.mutant) == (y.original, y.mutant) == (row["original_token"], row["replacement_token"])
    data = fixture.encode()
    assert data[y.start:y.end].decode() == y.original
    mutant = data[:y.start] + y.mutant.encode() + data[y.end:]
    number = len(rows) + 1
    slug = f"m{number:02d}-{Path(file).stem}-{line}"
    mutant_diff = diff(file, data, mutant)
    (OUT / "mutants").mkdir(exist_ok=True)
    (OUT / "mutants" / f"{slug}.diff").write_text(mutant_diff)
    if row["form"] == "seq_range":
        scope, diagnostic = "ranges", "single sequence keeps its number"
    elif row["form"] == "drop":
        scope, diagnostic = "busy", "finishing one writer keeps both active paths"
    elif row["form"] == "truncated":
        scope, diagnostic = "blob", "assertion failed: injected.len() > INJECTION_LIMIT - 3"
    elif row["line_1122"] == 54:
        scope, diagnostic = "refused", "shell call has no file steps"
    elif row["line_1122"] == 57 or row["mutation"] in {"|| -> &&", "!= -> =="}:
        scope, diagnostic = "refused", "busy or out-of-order step is refused"
    elif row["line_1122"] == 62:
        scope, diagnostic = "accepted", "accepted read keeps its number kind and in-step state"
    else:
        scope, diagnostic = "accepted", "finished file call accepts its next read step"
    rows.append({**row, "id": slug, "candidate_line": line, "worker_line": line, "candidate_function_lines": [b.start_line, b.end_line], "function_body_sha256": sha(body(candidate, b).encode()), "candidate_file_sha256": sha(candidate.encode()), "fixture_file_sha256": sha(data), "source_token_byte_range": [x.start, x.end], "worker_token_byte_range": [y.start, y.end], "scope": scope, "test": names[scope], "failureContains": [diagnostic], "mutant_diff_sha256": sha(mutant_diff.encode()), "candidate_and_fixture_function_bytes_unchanged": True, "baseline_run": False, "mutant_run": False})
    comparison = {"baseline": str(OUT / "runs" / f"baseline-{scope}/receipt.json"), "mutant": str(OUT / "runs" / slug / "receipt.json"), "changedInputs": [file], "failureContains": [diagnostic]}
    dump(OUT / "plans" / f"{slug}.compare.json", comparison)

# 普通 Turn pilot 只重映射/检查旧最小 diff，不应用到本测量副本，也不进入运行队列。
pilot_diff = PREV / "ordinary-turn-pilot.diff"
pilot_check = subprocess.run(["git", "apply", "--check", str(pilot_diff)], cwd=W, capture_output=True, text=True)
(OUT / "ordinary-turn-pilot.apply-check.txt").write_text(pilot_check.stdout + pilot_check.stderr)
pilot_rows = []
for row in previous["rows"]:
    if row["form"] not in {"start_run", "receipted", "accept_new"} or row["file"] != rm:
        continue
    before, after = git("show", FROM + ":" + rm).decode(), (W / rm).read_text()
    a = [f for f in project_functions(before, W / rm, W) if f.name == row["form"] and f.namespace == row["namespace"]]
    b = [f for f in project_functions(after, W / rm, W) if f.name == row["form"] and f.namespace == row["namespace"]]
    assert len(a) == len(b) == 1
    old_choices = [s for s in sites_in_file(before, W / rm, W, rm) if a[0].start_line <= s.line <= a[0].end_line]
    new_choices = [s for s in sites_in_file(after, W / rm, W, rm) if b[0].start_line <= s.line <= b[0].end_line]
    assert [(s.description, s.original, s.mutant) for s in old_choices] == [(s.description, s.original, s.mutant) for s in new_choices]
    candidates = [s for s in old_choices if s.line == row["line_1122"] and s.description == row["mutation"]]
    old_site = candidates[row["same_description_occurrence"] - 1]
    site = new_choices[old_choices.index(old_site)]
    line = site.line
    assert (site.original, site.mutant) == (row["original_token"], row["replacement_token"])
    pilot_rows.append({"ticket": row["ticket"], "form": row["form"], "file": rm, "line_1122": row["line_1122"], "candidate_line": line, "mutation": row["mutation"], "original_token": site.original, "replacement_token": site.mutant, "function_body_sha256": sha(body(after, b[0]).encode()), "function_body_unchanged_since_1122": body(before, a[0]) == body(after, b[0]), "runtime_authorized": False})
    if body(before, a[0]) != body(after, b[0]):
        (OUT / ("pilot-" + row["form"] + "-source-change.diff")).write_text(diff(rm, body(before, a[0]).encode(), body(after, b[0]).encode()))
assert len(pilot_rows) == 4
dump(OUT / "ordinary-turn-pilot-prep.json", {"diff": str(pilot_diff.relative_to(W)), "diff_sha256": sha(pilot_diff.read_bytes()), "git_apply_check_exit_code": pilot_check.returncode, "worker_patch_applied": False, "runtime_authorized": False, "rows": pilot_rows})
assert initial == {file: sha((W / file).read_bytes()) for file in tracked}, "owning product tree changed"
dump(OUT / "source-manifest.json", {"candidate": PIN, "worker": str(WORKER), "tracked_product_files": initial, "worker_fixture_files": {f: sha((WORKER / f).read_bytes()) for f in tracked}, "command_sha256": sha(command)})
dump(OUT / "sites.json", {"from_product": FROM, "candidate": PIN, "worker": str(WORKER), "rows": rows})
dump(OUT / "environment.json", ENV)
dump(OUT / "manifest.json", {"prepared_at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "candidate": PIN, "previous_sweep": OLD_SWEEP, "ff_completed": True, "previous_archive_byte_changes": 0, "worker": str(WORKER), "worker_files": len(tracked), "worker_original_bytes": sum((W / f).stat().st_size for f in tracked), "pure_memory_fixture": fixture_records, "pure_memory_diff_sha256": sha(fixture_diff.encode()), "pure_memory_sites": 10, "temporary_blob_sites": 1, "baseline_scopes": names, "environment": ENV, "command_sha256": sha(command), "command_budget_seconds": 900, "runtime_window_granted": False, "rust_compiles": 0, "baseline_runs": 0, "mutant_runs": 0, "signals_sent": 0, "ordinary_turn_pilot_run": False, "old_compile_invalid_preserved": 4, "other_46_sites_authorized_as_batch": False, "rust_type_or_runtime_claim": False, "owning_product_files_unchanged": True, "target_mutator_target_deleted_or_modified_by_preparation": False})
print(json.dumps({"candidate": PIN, "worker": str(WORKER), "rows": len(rows), "ticket_counts": dict(Counter(r["ticket"] for r in rows)), "pilot_prepared_sites": len(pilot_rows), "pilot_apply_check": pilot_check.returncode, "rust_compiles": 0, "runtime_runs": 0, "pure_memory_diff_sha256": sha(fixture_diff.encode())}, ensure_ascii=False))
