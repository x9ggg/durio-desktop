"""生成阶段checkpoint的精确待办归属表；只扫描源码，不执行任何mutant。"""
import collections
import difflib
import hashlib
import json
from pathlib import Path
import subprocess

from mutator.functions import sites_in_file

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
OLD = "1d17fb81b577c2037f75a1b58d2f0882b292b362"
PIN = "1122a57c2a84b2b304b2d9baa2090496240826bb"
SUMMARY = O / "summary/resume-12"
attrib = json.loads((O / "checks/attrib-1d17fb81.json").read_text())
audit = json.loads((O / "summary/resume-1/audit.json").read_text())
invalid60 = {(row["file"], row["pinned_line"], row["desc"]): row for row in audit["rows"]
             if row["ticket"] == "60" and row["evidence_class"].startswith("无效杀死")}


def pending(file, site):
    ticket, form = site["ticket"], site["form"]
    if ticket == "55":
        return file.endswith("run_manager.rs") or form == "probe"
    if ticket == "56":
        return file.endswith("run_manager.rs") and site["line"] in [151, 812, 926, 1561, 1563]
    if ticket == "57":
        return file.endswith("run_manager.rs")
    if ticket == "60":
        return file.endswith("run_manager.rs") or (file, site["line"], site["mutation"]) in invalid60
    if ticket == "61":
        return file.endswith(("run_manager.rs", "run_manager/files.rs", "run_manager/pause.rs"))
    if ticket == "64":
        if file.endswith("macos.rs"):
            return form not in ["open_terminal", "syscall", "window_size"]
        return file.endswith(("terminal.rs", "interactive.rs", "main.rs"))
    return False


def gate(file, site):
    if site["ticket"] != "64":
        if site["ticket"] == "60" and not file.endswith("run_manager.rs"):
            return "旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K"
        if file.endswith("supervisor.rs"):
            return "probe的true→false取消nonblocking，accept可能阻塞；不得启动真实默认宿主/默认数据自检；需独立合成边界与监督"
        return "等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope"
    if site["form"] in ["session_members", "list_pids"]:
        return "未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理"
    if site["form"] == "signal_process":
        return "仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号"
    if site["form"] in ["take_terminal", "pass_fd"]:
        return "操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界"
    return "未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界"


rows, source_checks = [], []
for file, value in attrib.items():
    if file == "_meta":
        continue
    selected = [(i + 1, site) for i, site in enumerate(value["sites"]) if pending(file, site)]
    if not selected:
        continue
    before = subprocess.check_output(["git", "show", f"{OLD}:{file}"]).decode()
    current = subprocess.check_output(["git", "show", f"{PIN}:{file}"]).decode()
    assert (W / file).read_text() == current, file
    old_lines, new_lines = before.splitlines(), current.splitlines()
    mapping = {}
    for tag, a, b, c, d in difflib.SequenceMatcher(None, old_lines, new_lines, autojunk=False).get_opcodes():
        if tag == "equal":
            mapping.update({a + i + 1: c + i + 1 for i in range(b - a)})
    scanned = sites_in_file(current, (W / file).resolve(), W, file)
    available = collections.Counter((site.line, site.description, site.name) for site in scanned)
    source_checks.append({"file": file, "old_sha256": hashlib.sha256(before.encode()).hexdigest(),
                          "candidate_sha256": hashlib.sha256(current.encode()).hexdigest(), "whole_source_unchanged": before == current})
    seen = collections.Counter()
    for ordinal, site in selected:
        line = mapping.get(site["line"])
        key = (line, site["mutation"], site["form"])
        seen[key] += 1
        valid = line is not None and seen[key] <= available[key]
        legacy = invalid60.get((file, site["line"], site["mutation"]))
        rows.append({"ticket": site["ticket"], "file": file, "old_attribution_site_ordinal": ordinal,
                     "old_line": site["line"], "candidate_line": line, "mutation": site["mutation"], "form": site["form"],
                     "old_source_line": old_lines[site["line"] - 1], "candidate_source_line": new_lines[line - 1] if line else None,
                     "candidate_static_site_found": valid, "owner_commit": site["commit"],
                     "status": "LEGACY_INVALID" if legacy else "NOT_VALIDLY_MEASURED",
                     "legacy_invalid": legacy if legacy else None, "next_owner": "fresh64" if site["ticket"] == "64" else "sweep_after_72",
                     "gate": gate(file, site)})
counts = dict(collections.Counter(row["ticket"] for row in rows))
assert counts == {"55": 3, "56": 5, "57": 11, "60": 10, "61": 33, "64": 49}, counts
result = {"attribution_pin": OLD, "candidate_pin": PIN, "mutants_started_by_this_script": 0,
          "mapping_limits": "仅相等源码行+当前静态mutator位点核对，规划用；不证明函数/依赖/测试未漂移。票72后重新核对候选与对应scope基线。原归属和序号不丢弃。",
          "remaining_counts": counts, "total_remaining_rows": len(rows), "source_checks": source_checks, "rows": rows,
          "historical_failure_rows_for_selective_reuse": {"57": 23, "60": 43},
          "historical_reuse_limits": "57审批23、60其余43已有旧逐次失败例和resume1字节盘点；未当作新canonical。按实际输入/依赖漂移精确复用或适度代表性抽样，不全量重复。",
          "other_ticket_ownership": {
              "50/51/52/58/59/62/63": "已由协调者交专属修复者；本表不重复分派，具体旧S/INVALID见resume1–6与协调消息",
              "53": "resume6完整46归属；保留write_lease73编译INVALID，104旧timeout保持INVALID而4个独立now_or_never单测K分开；旧12K标签不追认新canonical",
              "54": "resume3–5完成44归属：39具体失败/4S/1原生SIGSEGV INVALID；不得将signal认K或冒险复跑account623 delete!",
              "65/66": "独立执行者接管，非本表完成声明",
              "67/68/69": "已有修复/独立归档；诊断列号等价、bool-pattern编译INVALID与真实行为覆盖分开，未重复",
          }}
(SUMMARY / "remaining-site-checkpoint.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
lines = ["# 第12批后的剩余归属checkpoint", "", f"产品候选 `{PIN}`；原归属 `{OLD}`。这里只扫描源码，没有执行mutant。共{len(rows)}行：55=3、56=5、57=11、60=10、61=33、64=49。64交fresh64，其余等待票72/Gateway修复后的候选。", "", result["mapping_limits"], "", "| 票 | 文件 | 原行→1122行 | 变异 | form | 状态／边界 |", "| --- | --- | --- | --- | --- | --- |"]
for row in rows:
    location = f"{row['old_line']}→{row['candidate_line'] if row['candidate_line'] else '需重新映射'}"
    mutation = row["mutation"].replace("|", "\\|")
    lines.append(f"| {row['ticket']} | `{row['file']}` | {location} | `{mutation}` | `{row['form']}` | {row['status']}；{row['gate']} |")
lines += ["", "57审批23点和60其余43点保留旧具体失败依据；新candidate下先做精确复用审计，只因实际漂移补测。已完成1–12批不整体重跑。60表中4点为旧编译INVALID、1点为旧timeout，不能称为剩余5个行为存活。", "", "危险边界：原platform/session.rs包含KILL清理，不执行；toolchain hung shell、platform/process_group ignoreTerminate、gateway两条ignoreTerminate夹具会产生失控fork，不执行。禁止全platform/full desktop。所有返回PID列表仅用于断言；teardown只等已知Child正常退出，必要回收仅对已证明归属的正PID逐个TERM。遗留durio-probe.sh不动，TERM不足保留现场报协调者。", "", "原始材料、target和工作树全部保留。本阶段冻结后让出slot，等协调者唤回；没有修改tracker、产品或其他worktree。", ""]
(SUMMARY / "remaining-sites.md").write_text("\n".join(lines))
print(json.dumps({"remaining": counts, "rows": len(rows), "current_static_sites_found": sum(row["candidate_static_site_found"] for row in rows), "mutants_executed": 0}))
