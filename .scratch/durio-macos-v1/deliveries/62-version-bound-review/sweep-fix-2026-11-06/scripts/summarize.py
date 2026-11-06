"""核对逐次日志和原始输出，区分断言杀死、存活、编译失败与超时。"""
import hashlib
import json
from pathlib import Path
import re

W = Path.cwd()
D = W / ".scratch/durio-macos-v1/deliveries/62-version-bound-review/sweep-fix-2026-11-06"
rows = []
for log in sorted((D / "checks").glob("mutator-*.jsonl")):
    events = [json.loads(l) for l in log.read_text().splitlines()]
    starts = {e["id"]: e for e in events if e["event"] == "start"}
    ends = {e["id"]: e for e in events if e["event"] == "end"}
    assert starts.keys() == ends.keys(), "incomplete run"
    assert not any(e["event"] in {"TERM", "BLOCKED", "term-candidates"} for e in events)
    for ident, start in starts.items():
        end = ends[ident]
        file = Path(str(log) + ".d") / f"{ident}.out"
        raw = file.read_bytes()
        assert hashlib.sha256(raw).hexdigest() == end["output_sha256"]
        text = raw.decode(errors="replace")
        failed = re.findall(r"^test (.+) \.\.\. FAILED$", text, re.M)
        results = re.findall(r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored", text)
        compile_error = bool(re.search(r"^error\[E|could not compile", text, re.M))
        baseline = not start["diff"]
        if end["timed_out"] or compile_error or not results:
            verdict = "INVALID"
        elif end["rc"] == 0 and all(r[0] == "ok" for r in results):
            verdict = "PASS" if baseline else "SURVIVED"
        elif failed and not baseline:
            verdict = "KILLED"
        else:
            verdict = "INVALID"
        rows.append({"log": str(log.relative_to(W)), "id": ident, "baseline": baseline, "verdict": verdict,
                     "failedTests": failed, "compileError": compile_error, "results": results,
                     "output": str(file.relative_to(W)), "sha256": end["output_sha256"],
                     "end": end, "diff": start["diff"]})
print(json.dumps(rows, ensure_ascii=False, indent=2))
