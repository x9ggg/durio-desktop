"""Audit raw mutation receipts against the delivered source bytes."""
from pathlib import Path
import difflib
import hashlib
import json
import subprocess

root = Path.cwd()
out = Path("/Users/nineofour/Durio-artifacts/p2-git-86/91")
delivery = root / ".scratch/durio-macos-v1/deliveries/86-p2-git/91"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


current = {}
historical = []
for kind in ["rust", "ts"]:
    wrappers = sorted((out / f"mutation-{kind}-runs").glob("*/wrapper.json"))
    baselines = []
    for path in wrappers:
        wrapper = json.loads(path.read_text())
        directory = path.parent
        receipt = json.loads((directory / "receipt.json").read_text())
        if Path(wrapper["candidateRoot"]) == root:
            if receipt["verdict"] == "PASS":
                baselines.append((path, wrapper, receipt))
            continue
        candidate = directory.with_name(directory.name + "-candidate.txt")
        assert sha(candidate) == wrapper["candidateSha256"]
        comparison_path = directory / "comparison-result.json"
        if receipt["verdict"] == "PASS" and not comparison_path.exists():
            baseline, _, _ = next((p, w, r) for p, w, r in reversed(baselines)
                if w["source"] == wrapper["source"]
                and w["originalSha256"] == wrapper["originalSha256"]
                and r["plan"]["inputs"] == receipt["plan"]["inputs"])
            config = directory / "comparison.json"
            config.write_text(json.dumps({"baseline": str(baseline.parent / "receipt.json"),
                "mutant": str(directory / "receipt.json"), "changedInputs": [wrapper["source"]],
                "failureContains": ["Expected values to be strictly equal"]}, indent=2) + "\n")
            subprocess.run([str(root / "apps/desktop/sidecars/node/bin/node"),
                str(root / "scripts/agent-checks/evidence.mjs"), "compare", str(config), str(comparison_path)], check=False)
        comparison = json.loads(comparison_path.read_text())
        for side in ["baseline", "mutant"]:
            assert sha(Path(comparison[side]["file"])) == comparison[side]["sha256"]
        entry = {"source": wrapper["source"], "method": "supplemental" if "manual-91" in wrapper["candidateRoot"] else "mutator",
            "receipt": str(directory / "receipt.json"), "comparison": str(comparison_path),
            "verdict": comparison["verdict"], "killedBy": comparison.get("killedBy", []),
            "diagnostics": comparison.get("failureContains", []),
            "sourceSha256": wrapper["originalSha256"], "candidateSha256": wrapper["candidateSha256"]}
        source = root / wrapper["source"]
        if sha(source) == wrapper["originalSha256"]:
            assert comparison["verdict"] == "KILLED", entry
            entry["diff"] = "\n".join(difflib.unified_diff(source.read_text().splitlines(), candidate.read_text().splitlines(), n=2))
            current[(wrapper["source"], wrapper["candidateSha256"])] = entry
        else:
            entry["disposition"] = "superseded by the final source and its new measurements"
            if comparison["verdict"] == "SURVIVED":
                entry["disposition"] = (
                    "retired equivalent expression: ??/|| agree on null or valid nonempty Git branch names; "
                    "a counter seed has no meaning beyond relative cancellation identity. Final code uses "
                    "explicit null handling and unique Symbol tokens; both original sites are absent."
                )
            historical.append(entry)
entries = list(current.values())
counts = {kind: sum(e["method"] == kind for e in entries) for kind in ["mutator", "supplemental"]}
assert counts == {"mutator": 10, "supplemental": 7}, counts
invalid = sorted(str(p) for p in out.glob("mutation-*-runs/*-wrapper-failure.txt"))
assert len(invalid) == 10, len(invalid)
report = {"counts": counts, "currentKilled": len(entries), "currentSurvivors": 0,
    "reuse": "Capture and storage source bytes are unchanged after branch-only presentation work. Their existing 1 tool + 4 supplemental K records remain applicable: GitCapture fields, SQL migration and capture fallback are unchanged; final combined coverage and commit hook check the new integration. Changed precheck/view files use fresh measurements.",
    "runs": entries, "historical": historical, "invalidFirstRound": invalid}
(delivery / "mutation-results.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
print(json.dumps({"currentKilled": len(entries), "counts": counts, "historical": len(historical), "invalid": len(invalid)}))
