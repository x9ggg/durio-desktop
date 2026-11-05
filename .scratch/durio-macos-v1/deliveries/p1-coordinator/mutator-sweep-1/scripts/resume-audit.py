"""续跑 1：只读原始批次，为每票写独立汇总；不改写旧汇总或原始证据。"""
import collections
import difflib
import hashlib
import json
import pathlib
import subprocess

O = pathlib.Path(__file__).resolve().parent.parent
W = O.parents[4]
PIN = "1d17fb81b577c2037f75a1b58d2f0882b292b362"
OUT = O / "summary/resume-1"
OUT.mkdir(exist_ok=True)
data = json.loads((O / "checks/resume-1-tally-original.json").read_text())
cache = {}


def source(head, path):
    key = (head, path)
    if key not in cache:
        cache[key] = subprocess.run(
            ["git", "show", f"{head}:{path}"], cwd=W, capture_output=True, check=True
        ).stdout
    return cache[key]


def line_map(head, path):
    key = ("map", head, path)
    if key not in cache:
        old = source(head, path).decode().splitlines()
        new = source(PIN, path).decode().splitlines()
        cache[key] = {
            a + i + 1: b + i + 1
            for a, b, n in difflib.SequenceMatcher(None, old, new, autojunk=False).get_matching_blocks()
            for i in range(n)
        }
    return cache[key]


def md(value):
    return str(value).replace("|", "\\|").replace("\n", " ")


for b in data["batches"]:
    if not b["file"]:
        continue
    before = source(b["head"], b["file"])
    now = source(PIN, b["file"])
    mapping = line_map(b["head"], b["file"])
    b["source_drift"] = before != now
    b["source_sha256"] = hashlib.sha256(before).hexdigest()
    b["pinned_sha256"] = hashlib.sha256(now).hexdigest()
    b["selected_lines_changed"] = [n for n in b["lines"] if n not in mapping]
    b["raw_sha256"] = hashlib.sha256((O / b["path"]).read_bytes()).hexdigest()

for r in data["rows"]:
    mapping = line_map(r["head"], r["file"])
    r["pinned_line"] = mapping.get(r["line"])
    r["source_line"] = source(r["head"], r["file"]).decode().splitlines()[r["line"] - 1].strip()
    if r["status"] != "KILLED":
        r["evidence_class"] = "工具记录存活（待独立判定）"
    elif r["cause"].startswith("超时"):
        r["evidence_class"] = "无效杀死：超时"
    elif r["cause"].startswith("编译失败"):
        r["evidence_class"] = "无效杀死：编译失败"
    elif r["cause"].startswith("用例失败"):
        r["evidence_class"] = "有失败用例（待诊断／抽样）"
    else:
        r["evidence_class"] = "工具 KILLED（缺逐次成因）"

(OUT / "audit.json").write_text(json.dumps({"pin": PIN, **data}, ensure_ascii=False, indent=2) + "\n")

rows_all = data["rows"]
index = [
    "# Rust mutator sweep：续跑 1 的历史批次盘点",
    "",
    f"固定候选：`{PIN}`。只使用本 worktree；旧输出、旧汇总和旧脚本原样保留。",
    "",
    "历史原始数据覆盖 50–69 中已实施部分；72／75 尚未纳入本 sweep 归属。"
    "67／69 历史存活已由对应修复交付处理，本盘点保留旧事实，不据此再次重开。",
    "",
    "计数口径：只有带 `# 耗时` 且无 ENOSPC／基线失败的完整批次计入历史工具结果；"
    "工具 KILLED 不等于有效杀死。超时和编译失败单列，"
    "源码不变也不能把缺失逐次诊断的标签升级成有效杀死。",
    "",
    "| 票 | 历史完整批次中的位点 | KILLED 标签 | 存活标签 | 超时／编译失败 | 待跑／无效批次 |",
    "| --- | --- | --- | --- | --- | --- |",
]
missing = {
    "53": "baseline、write_lease 与 run_manager 对应行尚无完整有效结果。",
    "54": "三个现有批次均 ENOSPC，需重跑。",
    "55": "supervisor 现有批次 ENOSPC，run_manager 中断，需重跑。",
    "56": "store/events 现有批次 ENOSPC，run_manager 中断，需重跑。",
    "61": "run_manager 及其 files／pause／file_tools／store/tool_steps／store/tools 尚未跑。",
    "62": "review 中断，store/review 尚未跑；store/checkpoints 只有 1 个工具 KILLED。",
    "63": "尚未跑。",
    "64": "into_event 已有独立修复证据；其余改动行尚未跑。",
    "68": "既有 b2 记录只涵盖部分文件；剩余改动行尚未跑。",
}

for ticket in map(str, range(50, 70)):
    rs = [r for r in rows_all if r["ticket"] == ticket]
    bs = [b for b in data["batches"] if ticket in b["tickets"] or any(r["batch"] == b["path"] for r in rs)]
    counts = collections.Counter(r["status"] for r in rs)
    kinds = collections.Counter(r["evidence_class"] for r in rs)
    bad = [b for b in bs if b["status"] != "ok"]
    unsupported = [r for r in rs if r["evidence_class"].startswith("无效杀死")]
    index.append(
        f"| [{ticket}]({ticket}.md) | {len(rs)} | {counts['KILLED']} | "
        f"{counts['SURVIVED'] + counts['UNCOVERED']} | {len(unsupported)} | {len(bad)} |"
    )
    out = [
        f"# 票 {ticket}：Rust 变异复核续跑 1（阶段盘点）",
        "",
        f"候选固定在 `{PIN}`；这是历史结果与漂移盘点，续跑结论另附。",
        "",
        "## 结果边界",
        "",
        f"- 完整历史批次中 {len(rs)} 个位点：工具 KILLED {counts['KILLED']}、"
        f"SURVIVED {counts['SURVIVED']}、UNCOVERED {counts['UNCOVERED']}。",
        "- KILLED 标签的证据类别：" + "；".join(f"{k} {v}" for k, v in kinds.items()) + "。",
        f"- 不完整／无效批次 {len(bad)} 个，不计作有效通过或杀死。",
        "- 使用原修正口径：共享 `target/mutator-target`、`--timeout-factor 60`、"
        "`--max-workers 1`。旧 cap/cap2 存在向组 SIGKILL 的逻辑，续跑不复用。",
    ]
    if ticket in missing:
        out.append("- 缺口：" + missing[ticket])
    if ticket in {"67", "69"}:
        out.append("- 此处旧存活已有单独修复交付；须读对应票最新 Closeout，不能按旧标签再次重开。")
    if ticket == "52":
        out.append("- 十个存活由协调者指定独立 52 implementer 复核；本树不重复施加。")
    out += [
        "", "## 逐批记录与源码适用性", "",
        "| 批次 | 原基线 | 状态 | 源文件整体是否变动 | 所选行中已变动的旧行 | 耗时 |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for b in bs:
        out.append(
            f"| `{b['path']}` | `{b['head']}` | {b['status']} | "
            f"{'是' if b.get('source_drift') else '否'} | "
            f"{b.get('selected_lines_changed') or '无'} | {b['secs'] if b['secs'] is not None else '—'} s |"
        )
    out += ["", "选中行逐字相同及对应新行号见 `audit.json`；行号匹配不表示其他依赖与测试环境已经重新运行。", ""]
    noteworthy = [r for r in rs if r["status"] != "KILLED" or r["evidence_class"].startswith("无效杀死")]
    out += [
        "## 存活、超时与编译失败", "",
        "| 原位置 | 当前行号 | 变异 | 原标签 | 证据类别 | 原源码行 |",
        "| --- | --- | --- | --- | --- | --- |",
    ]
    for r in noteworthy:
        out.append(
            f"| `{r['file']}:{r['line']}` | {r['pinned_line'] or '已变动'} | "
            f"`{md(r['desc'])}`（同描述第 {r['nth']} 个） | {r['status']} | "
            f"{md(r['evidence_class'])} | `{md(r['source_line'])}` |"
        )
    if not noteworthy:
        out.append("| — | — | — | — | 无此类记录；不代表缺失范围已经完成 | — |")
    out += ["", "完整命令、原始文件哈希、诊断类别与行映射在 `audit.json`。", ""]
    (OUT / f"{ticket}.md").write_text("\n".join(out))

index += [
    "", "- 50／51：正在固定候选上先复核纯 editor／buffers／file_watch 范围。",
    "- 52：已交独立 52 implementer；52 复核与修复不在此树重复实施。",
    "- 57–60：先复核可复用行，再抽样有实际失败诊断的 KILLED；超时不能充当测试杀死。",
    "- 中断／ENOSPC 保留原输出；续跑写新目录。", "",
]
(OUT / "README.md").write_text("\n".join(index))
print("wrote", OUT, "with", len(data["batches"]), "batches and", len(rows_all), "historical rows")
