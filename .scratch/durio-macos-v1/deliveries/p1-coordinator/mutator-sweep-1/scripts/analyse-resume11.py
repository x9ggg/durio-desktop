"""按实际逐次测试记录分类；不把 mutator 的 KILLED 标签直接当作测试杀死。"""
import collections
import difflib
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

from mutator.functions import sites_in_file

W = Path.cwd()
O = W / ".scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1"
raw, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
text = raw.read_text()
match = re.search(r"^# 票 (\S+)；(\S+)；HEAD (\S+)；", text, re.M)
assert match, raw
tickets, file, head = match.group(1).split(","), match.group(2), match.group(3)
attrib = json.loads((O / "checks/attrib-1122a57c-pure-followups.json").read_text())
selected = [s for s in attrib[file]["sites"] if s["ticket"] in tickets]
owner = {s["line"]: s["ticket"] for s in selected}
original = subprocess.run(["git", "show", f"1122a57c:{file}"], capture_output=True, check=True).stdout


def normal(diff):
    return "".join(line for line in diff.splitlines(True) if not line.startswith(("--- ", "+++ ")))


possible = collections.defaultdict(list)
seen = collections.Counter()
for site in sites_in_file(original.decode(), W / file, W, file):
    if site.line not in owner:
        continue
    seen[(site.line, site.description)] += 1
    changed = original[:site.start] + site.mutant.encode() + original[site.end:]
    diff = "".join(difflib.unified_diff(original.decode().splitlines(True), changed.decode().splitlines(True), n=0))
    possible[normal(diff)].append({"ticket": owner[site.line], "line": site.line, "desc": site.description,
                                   "nth": seen[(site.line, site.description)], "function": site.name})

log = raw.with_suffix(".jsonl")
events = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
starts = {e["id"]: e for e in events if e["event"] == "start"}
ends = {e["id"]: e for e in events if e["event"] == "end"}
runs = []
baseline = None
for ident, start in starts.items():
    end = ends.get(ident)
    output = Path(str(log) + ".d") / f"{ident}.out"
    content = output.read_text(errors="replace") if output.exists() else ""
    counts = re.findall(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored", content)
    passed = sum(int(x[0]) for x in counts)
    failed = sum(int(x[1]) for x in counts)
    names = re.findall(r"^(\S+) --- FAILED$", content, re.M)
    if not end:
        verdict = "RUNNING" if "# 耗时" not in text else "INCOMPLETE"
    elif end["timed_out"]:
        verdict = "INVALID_TIMEOUT"
    elif re.search(r"^error(?:\[E\d+\]:|: could not compile)", content, re.M):
        verdict = "INVALID_COMPILE"
    elif end["rc"] == 0 and passed:
        verdict = "SURVIVED"
    elif end["rc"] == 0:
        verdict = "INVALID_ZERO_TESTS"
    elif failed and names:
        verdict = "TEST_FAILED"
    else:
        verdict = "INVALID_RUNNER"
    common = {"id": ident, "verdict": verdict, "passed": passed, "failed": failed,
              "failedTests": names, "output": str(output.relative_to(W)), "end": end}
    if not start["diff"]:
        common["verdict"] = "PASS" if verdict == "SURVIVED" else verdict
        assert baseline is None, "more than one baseline in one batch"
        baseline = common
        continue
    candidates = possible[normal(start["diff"])]
    assert len(candidates) == 1, (ident, len(candidates), start["diff"])
    runs.append({**common, **candidates[0], "diff": start["diff"]})

observed = {(r["line"], r["desc"], r["nth"]) for r in runs}
missing = [candidate for values in possible.values() for candidate in values
           if (candidate["line"], candidate["desc"], candidate["nth"]) not in observed]
answer = {"raw": str(raw.relative_to(W)), "raw_sha256": hashlib.sha256(raw.read_bytes()).hexdigest(),
          "head": head, "product_candidate": "1122a57c", "file": file, "tickets": tickets,
          "selected_count": len(selected), "baseline": baseline, "batch_finished": "# 耗时" in text,
          "blocked": any(e["event"] == "BLOCKED" for e in events), "runs": runs, "not_started": missing}
dest.parent.mkdir(parents=True, exist_ok=True)
assert not dest.exists(), dest
dest.write_text(json.dumps(answer, ensure_ascii=False, indent=2) + "\n")
print(file, "baseline", baseline["verdict"] if baseline else "absent", "counts",
      dict(collections.Counter(r["verdict"] for r in runs)), "not started", len(missing))
for r in runs:
    if r["verdict"] != "TEST_FAILED":
        print(r["ticket"], f"{file}:{r['line']}", r["desc"], f"#{r['nth']}", r["verdict"], "tests", r["passed"], r["failed"])
