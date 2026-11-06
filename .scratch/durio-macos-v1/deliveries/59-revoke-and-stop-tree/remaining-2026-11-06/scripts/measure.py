"""串行手工变异：只选责任票归属点，不运行 mutator 的旧 cap／清理程序。"""

import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[6]
BASE = Path(__file__).resolve().parents[1]
CHECKS = BASE / "checks"
SCOPES = json.loads((BASE / "scripts/scopes.json").read_text())
SITES = json.loads((BASE / "scripts/manifest.json").read_text())
TEMPLATE = json.loads((BASE / "scripts/baseline.json").read_text())
ROUND = (sys.argv[1] if len(sys.argv) > 1 else "r2") + "-"
if len(sys.argv) > 2:
    selected = set(sys.argv[2].split(","))
    SITES = [site for site in SITES if site["id"] in selected]
SCOPES = {scope: tests for scope, tests in SCOPES.items() if any(site["scope"] == scope for site in SITES)}


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def evidence(plan, name):
    plan_path = BASE / "scripts" / (name + ".json")
    write_json(plan_path, plan)
    result = subprocess.run(
        ["pnpm", "check:evidence", "run", str(plan_path), str(CHECKS / name)],
        cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    (CHECKS / (name + ".runner.txt")).write_bytes(result.stdout + result.stderr)
    receipt = CHECKS / name / "receipt.json"
    if not receipt.exists():
        raise RuntimeError(f"no receipt for {name}; runner exit {result.returncode}")
    return json.loads(receipt.read_text())


def baseline(scope):
    plan = dict(TEMPLATE)
    plan.update(
        argv=["cargo", "test", "-p", "durio-desktop", "--", *SCOPES[scope], "--test-threads=4", "--color", "never"],
        expectedTests=SCOPES[scope], phase="green", timeoutMs=900000,
    )
    name = ROUND + "baseline-" + scope
    receipt = evidence(plan, name)
    print(name, receipt["verdict"], flush=True)
    if receipt["verdict"] != "PASS":
        raise RuntimeError("baseline failed; no mutant may start")
    return plan


def mutate_line(source, mutation, nth):
    if mutation == "delete !":
        old, new = "!", ""
        pattern = r"!(?!=)"
    else:
        old, new = mutation.split(" -> ")
        pattern = re.escape(old)
    matches = list(re.finditer(pattern, source))
    selected = matches[nth - 1]
    return source[:selected.start()] + new + source[selected.end():]


def diagnostic(stdout):
    # 只从失败用例自己的 panic 段取诊断。compare 仍会再次核对同一目标及其归属。
    match = re.search(r"---- ([^\n]+) stdout ----\n(.*?)(?=\n---- |\n\nfailures:|\Z)", stdout, re.S)
    if not match:
        return ["no captured target panic"]
    lines = match[2].splitlines()
    for index, line in enumerate(lines):
        if " panicked at " in line:
            message = next((item for item in lines[index + 1:] if item.strip()), "no panic message")
            return [message]
    return ["no captured target panic"]


def main():
    os.environ["CARGO_TARGET_DIR"] = str(ROOT / "target")
    os.environ["RUST_TEST_THREADS"] = "4"
    originals = {site["file"]: (ROOT / site["file"]).read_bytes() for site in SITES}
    write_json(CHECKS / (ROUND + "source-before.json"), {p: sha(data) for p, data in originals.items()})
    plans = {scope: baseline(scope) for scope in SCOPES}
    results = []
    try:
        for site in SITES:
            relative = site["file"]
            path = ROOT / relative
            original = originals[relative]
            if path.read_bytes() != original:
                raise RuntimeError("source not restored before mutant: " + relative)
            source = original.decode()
            lines = source.splitlines(True)
            index = site["current_line"] - 1
            if lines[index].rstrip("\n") != site["source"]:
                raise RuntimeError("source coordinate changed: " + site["id"])
            changed_line = mutate_line(site["source"], site["mutation"], site["nth"])
            lines[index] = changed_line + "\n"
            mutated = "".join(lines)
            name = ROUND + "mutant-" + site["id"]
            (CHECKS / (name + ".patch")).write_text("".join(difflib.unified_diff(source.splitlines(True), mutated.splitlines(True), fromfile=relative, tofile=relative)))
            plan = dict(plans[site["scope"]], phase="mutant")
            try:
                path.write_text(mutated)
                receipt = evidence(plan, name)
            finally:
                path.write_bytes(original)
                os.utime(path, None)
            comparison = {
                "baseline": str(CHECKS / (ROUND + "baseline-" + site["scope"]) / "receipt.json"),
                "mutant": str(CHECKS / name / "receipt.json"),
                "changedInputs": [relative],
                "failureContains": diagnostic((CHECKS / name / "stdout.txt").read_text()),
            }
            comparison_path = BASE / "scripts" / (name + "-compare.json")
            write_json(comparison_path, comparison)
            report_path = CHECKS / (name + ".report.json")
            compared = subprocess.run(["pnpm", "check:evidence", "compare", str(comparison_path), str(report_path)], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            (CHECKS / (name + ".compare.txt")).write_bytes(compared.stdout + compared.stderr)
            report = json.loads(report_path.read_text())
            row = dict(site, receiptVerdict=receipt["verdict"], verdict=report["verdict"], killedBy=report.get("killedBy", []), diagnostic=comparison["failureContains"], restoredSha256=sha(path.read_bytes()))
            results.append(row)
            write_json(CHECKS / (ROUND + "measurement.json"), results)
            print(site["id"], receipt["verdict"], report["verdict"], flush=True)
    finally:
        for relative, original in originals.items():
            path = ROOT / relative
            path.write_bytes(original)
            os.utime(path, None)
        write_json(CHECKS / (ROUND + "source-restored.json"), {p: sha((ROOT / p).read_bytes()) for p in originals})


if __name__ == "__main__":
    main()
