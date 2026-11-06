"""只读Git/静态Rust扫描：准备余62点，不编译、不执行或写入任何mutant。"""
import collections
import datetime
import hashlib
import json
from pathlib import Path
import subprocess

from mutator.functions import project_functions, sites_in_file

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
FROM = "1122a57c2a84b2b304b2d9baa2090496240826bb"
TO = "fb985336d31d1d58c5407a45da19062d03667212"
CHECKS = O / "checks/prep13-fb985336"
SUMMARY = O / "summary/resume-13-prep"
assert not CHECKS.exists() and not SUMMARY.exists(), "preserve existing preparation"
CHECKS.mkdir(parents=True)
SUMMARY.mkdir(parents=True)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=W)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def dump(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def text_of(source, function):
    return "".join(source.splitlines(keepends=True)[function.start_line - 1:function.end_line])


def bucket(row):
    if row["status"] == "LEGACY_INVALID":
        return "STATIC_COMPILE_INVALID_REUSE" if row["file"].endswith(("store/runs.rs", "store/turns.rs")) else "PURE_TEMP_BLOB_TIMEOUT_INVALID"
    if row["file"].endswith("supervisor.rs"):
        return "SUPERVISOR_PROBE_BLOCKED"
    if row["form"] == "seq_range" or (row["file"].endswith("run_manager/files.rs") and row["form"] in ["take_step", "drop"]):
        return "PURE_DIRECT_FIXTURE_NEEDED"
    return "RUNMANAGER_FX_TEARDOWN_GATE"


checkpoint = json.loads((O / "summary/resume-12/remaining-site-checkpoint.json").read_text())
rows = [row for row in checkpoint["rows"] if row["ticket"] in ["55", "56", "57", "60", "61"]]
assert len(rows) == 62
all_rows, files, forms = [], [], []
for file in sorted({row["file"] for row in rows}):
    before, after = git("show", f"{FROM}:{file}"), git("show", f"{TO}:{file}")
    a, b = before.decode(), after.decode()
    old_forms, new_forms = project_functions(a, W / file, W), project_functions(b, W / file, W)
    old_sites, new_sites = sites_in_file(a, W / file, W, file), sites_in_file(b, W / file, W, file)
    for pin, content in [("1122a57c", before), ("fb985336", after)]:
        snapshot = CHECKS / "sources" / pin / file
        snapshot.parent.mkdir(parents=True, exist_ok=True)
        snapshot.write_bytes(content)
    files.append({"file": file, "from_sha256": sha(before), "to_sha256": sha(after), "whole_source_unchanged": before == after})
    seen, recorded = collections.Counter(), set()
    for row in [r for r in rows if r["file"] == file]:
        old_line = row["candidate_line"]
        owners = [fn for fn in old_forms if fn.name == row["form"] and fn.start_line <= old_line <= fn.end_line]
        assert len(owners) == 1, row
        owner = owners[0]
        candidates = [fn for fn in new_forms if fn.name == owner.name and fn.namespace == owner.namespace]
        assert len(candidates) == 1, (row, candidates)
        current = candidates[0]
        old_body, new_body = text_of(a, owner), text_of(b, current)
        assert old_body == new_body, (file, owner.name, "changed body requires manual remap")
        line = current.start_line + old_line - owner.start_line
        key = (old_line, row["mutation"], row["form"])
        nth = seen[key]
        seen[key] += 1
        old_options = [site for site in old_sites if site.line == old_line and site.description == row["mutation"] and site.name == row["form"]]
        new_options = [site for site in new_sites if site.line == line and site.description == row["mutation"] and site.name == row["form"]]
        assert len(old_options) > nth and len(new_options) > nth, row
        old_site, new_site = old_options[nth], new_options[nth]
        assert (old_site.original, old_site.mutant) == (new_site.original, new_site.mutant)
        form_sha = sha(old_body.encode())
        if (owner.namespace, owner.name) not in recorded:
            forms.append({"file": file, "namespace": owner.namespace, "form": owner.name, "from_span": [owner.start_line, owner.end_line],
                          "to_span": [current.start_line, current.end_line], "body_sha256": form_sha, "body_unchanged": True})
            recorded.add((owner.namespace, owner.name))
        all_rows.append({"ticket": row["ticket"], "file": file, "form": row["form"], "namespace": owner.namespace,
                         "old_attribution_line_1d17": row["old_line"], "line_1122": old_line, "line_fb985": line,
                         "old_attribution_site_ordinal": row["old_attribution_site_ordinal"], "same_description_occurrence": nth + 1,
                         "mutation": row["mutation"], "original_token": old_site.original, "replacement_token": old_site.mutant,
                         "function_body_sha256": form_sha, "function_body_unchanged": True, "static_site_confirmed": True,
                         "previous_status": row["status"], "legacy_invalid": row["legacy_invalid"], "safety_bucket": bucket(row),
                         "runtime_baseline_run": False, "mutant_run": False})

support_paths = [
    "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml", "apps/desktop/src-tauri/Cargo.toml",
    "apps/desktop/src-tauri/src/gateway.rs", "apps/desktop/src-tauri/src/test_support.rs",
    "apps/desktop/src-tauri/src/run_manager/tests.rs", "apps/desktop/src-tauri/src/run_manager/tests/approvals.rs",
    "apps/desktop/src-tauri/src/run_manager/tests/files.rs", "apps/desktop/src-tauri/src/run_manager/tests/pause.rs",
    "apps/desktop/src-tauri/src/run_manager/tests/replay.rs", "apps/desktop/src-tauri/src/run_manager/tests/turns.rs",
    "apps/desktop/src-tauri/src/turn_context/tests.rs", "apps/desktop/src-tauri/src/model_service.rs",
    "crates/protocol/src/control.rs", "crates/protocol/src/app.rs", "crates/protocol/src/supervisor.rs",
]
supports = []
for file in support_paths:
    before, after = git("show", f"{FROM}:{file}"), git("show", f"{TO}:{file}")
    supports.append({"file": file, "from_sha256": sha(before), "to_sha256": sha(after), "whole_source_unchanged": before == after})
    if not file.endswith(("Cargo.lock", "pnpm-lock.yaml")):
        snapshot = CHECKS / "support-fb985336" / file
        snapshot.parent.mkdir(parents=True, exist_ok=True)
        snapshot.write_bytes(after)

(CHECKS / "selected-product.diff").write_bytes(git("diff", FROM, TO, "--", *sorted({r["file"] for r in rows})))
(CHECKS / "dependency-changes.name-status.txt").write_bytes(git("diff", "--name-status", FROM, TO, "--", "apps/desktop/src-tauri/src", "crates", "packages/gateway/src", "scripts/fake-upstream", "Cargo.toml", "Cargo.lock", "pnpm-lock.yaml"))
counts = dict(collections.Counter(row["ticket"] for row in all_rows))
buckets = dict(collections.Counter(row["safety_bucket"] for row in all_rows))
assert counts == {"55": 3, "56": 5, "57": 11, "60": 10, "61": 33}, counts
assert buckets == {"PURE_DIRECT_FIXTURE_NEEDED": 10, "RUNMANAGER_FX_TEARDOWN_GATE": 46, "STATIC_COMPILE_INVALID_REUSE": 4, "SUPERVISOR_PROBE_BLOCKED": 1, "PURE_TEMP_BLOB_TIMEOUT_INVALID": 1}, buckets
record = {"prepared_at": datetime.datetime.now(datetime.timezone.utc).isoformat(), "from_product": FROM, "read_only_candidate": TO,
          "execution_head": git("rev-parse", "HEAD").decode().strip(), "final_product_pin": None, "ff_performed": False,
          "rust_compiles": 0, "baselines": 0, "mutants": 0, "signals_sent": 0, "target_touched": False,
          "ticket_counts": counts, "rows": all_rows, "files": files, "forms": forms, "support_files": supports, "safety_buckets": buckets,
          "candidate_limits": "fb985336仅为静态准备输入；59就绪补修与最终freeze尚未收到，75价格修复按具体函数/依赖评估，不自动让无关证据失效。不得以函数体未变推断Gateway/Fx依赖未变。",
          "future_runtime_policy": {"cargo_target_dir": str(W / "target/mutator-target"), "CARGO_INCREMENTAL": "0", "CARGO_BUILD_JOBS": "2", "RUST_TEST_THREADS": "4",
                                    "max_workers": 1, "rust_timeout": "min(max(60×baseline,180s),900s)", "same_baseline_mutant_environment": True,
                                    "baseline_must_pass_before_mutants": True, "stock_group_timeout_cleanup": "forbidden", "disk_start_floor_GiB": 5},
          "excluded": ["50", "51", "52", "53", "54", "58", "59", "62", "63", "64", "65", "66", "67", "68", "69"]}
dump(SUMMARY / "remaining62-static-map.json", record)
table = ["# 余62点：1122到fb985静态映射", "", "只读准备，没有Rust编译、baseline、mutant或信号；没有FF。28个目标函数体字节相同，62个静态变异位置与token均匹配。最终候选和Rust窗口待协调者给出。", "", "| 票 | 文件 | 1122行→fb985行 | 变异 | form | 安全分组 |", "| --- | --- | --- | --- | --- | --- |"]
for row in all_rows:
    mutation = row["mutation"].replace("|", "\\|")
    table.append(f"| {row['ticket']} | `{row['file']}` | {row['line_1122']}→{row['line_fb985']} | `{mutation}` | `{row['form']}` | {row['safety_bucket']} |")
table += ["", record["candidate_limits"], ""]
(SUMMARY / "remaining62-sites.md").write_text("\n".join(table))
print(json.dumps({"rows": len(all_rows), "forms": len(forms), "unchanged_function_bodies": len(forms), "whole_source_unchanged": sum(f["whole_source_unchanged"] for f in files), "files": len(files), "safety_buckets": buckets, "rust_compiles": 0, "mutants": 0}))
