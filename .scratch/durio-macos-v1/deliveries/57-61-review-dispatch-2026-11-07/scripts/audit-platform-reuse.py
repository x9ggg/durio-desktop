"""Prove byte-equivalent external platform/supervisor inputs for a retained run."""

import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys


root, origin_checks, receipt, target, destination = map(Path, sys.argv[1:])
root = root.resolve(strict=True)
origin_checks = origin_checks.resolve(strict=True)
origin_root = origin_checks.parents[4]
origin_log = origin_checks / "red-rustc.jsonl"
origin_receipt = origin_checks / "02-03-host-red/receipt.json"
origin = json.loads(origin_receipt.read_bytes())
current = json.loads(receipt.read_bytes())
assert current["git"]["head"] == origin["git"]["head"]
assert current["plan"]["argv"][:6] == origin["plan"]["argv"][:6]


def sha(bytes_):
    return hashlib.sha256(bytes_).hexdigest()


def same(name):
    expected = current["inputs"][name]
    assert origin["inputs"][name] == expected, name
    assert origin["inputsAfter"][name] == current["inputsAfter"][name] == expected, name
    assert sha((root / name).read_bytes()) == expected, name
    return expected


matched = {
    name: same(name)
    for name in ("Cargo.toml", "Cargo.lock", "crates/platform/Cargo.toml", "crates/supervisor/Cargo.toml")
}
for crate in ("platform", "supervisor"):
    assert not (root / f"crates/{crate}/build.rs").exists()
    assert not (origin_root / f"crates/{crate}/build.rs").exists()
assert not (root / ".cargo/config").exists() and not (root / ".cargo/config.toml").exists()
assert not (origin_root / ".cargo/config").exists() and not (origin_root / ".cargo/config.toml").exists()

path_behaviors = re.compile(rb"\b(?:env|option_env|include|include_str|include_bytes|file)!|CARGO_MANIFEST_DIR")
selected = []
for line in origin_log.read_bytes().splitlines(keepends=True):
    row = json.loads(line)
    if row["crate"] not in ("durio_platform", "durio_supervisor") or row["exitCode"] != 0:
        continue
    assert row["mode"] == "coverage"
    assert Path(row["source"]).is_relative_to(origin_root)
    for name, digest in row["sources"].items():
        assert same(name) == digest
        assert not path_behaviors.search((root / name).read_bytes()), name
        matched[name] = digest
    selected.append(line)
assert len(selected) >= 3
destination.write_bytes(b"".join(selected))

fingerprints = {}
for stem, filename in (
    ("durio-platform-401ad1083133fbb5", "lib-durio_platform.json"),
    ("durio-platform-b6bddf439b077e2d", "lib-durio_platform.json"),
    ("durio-supervisor-2d47de66d4db7c2b", "bin-durio-supervisor.json"),
):
    path = target / "debug/.fingerprint" / stem / filename
    encoded = path.read_bytes()
    features = json.loads(encoded)
    assert features["features"] == "[]" and features["rustflags"] == []
    fingerprints[stem] = {"sha256": sha(encoded), "cargo": features}

print(json.dumps({
    "head": current["git"]["head"],
    "originRoot": str(origin_root),
    "originLog": {"path": str(origin_log), "sha256": sha(origin_log.read_bytes())},
    "originReceipt": {"path": str(origin_receipt), "sha256": sha(origin_receipt.read_bytes())},
    "selectedOriginRows": {"path": str(destination), "sha256": sha(destination.read_bytes())},
    "byteEquivalentInputs": matched,
    "targetFingerprints": fingerprints,
    "rustcVersion": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
    "scope": "path differences in debug metadata; no source macros bind runtime behavior to checkout paths",
}, indent=2))
