"""Verify the normal hook used the staged product and capture coverage inputs."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args])


def identity(path):
    return {"path": str(path), "sha256": digest(path)}


out = Path(sys.argv[1])
assert (out / "normal-hook.exit").read_text().strip() == "0"
log_files = [out / "normal-hook.stdout.txt", out / "normal-hook.stderr.txt"]
log = "\n".join(file.read_text() for file in log_files)
assert '"status":"PASS"' in log and '"checks":"pnpm check","exitCode":0' in log
frozen = dict(line.split("=", 1) for line in (out / "combined-freeze.txt").read_text().splitlines())
head, tree = git("rev-parse", "HEAD", "HEAD^{tree}").decode().splitlines()
assert tree == frozen["stagedTree"]
assert git("rev-parse", "HEAD^").decode().strip() == frozen["base"]
assert not git("status", "--porcelain=v1")
root = Path(git("rev-parse", "--show-toplevel").decode().strip())
[test_name] = json.loads((out / "green-plan.json").read_text())["expectedTests"]
assert f"test {test_name} ... ok" in log
compiler = out / "normal-hook-rustc.jsonl"
rows = [json.loads(line) for line in compiler.read_text().splitlines()]

def check_sources(row):
    for path, value in row["sources"].items():
        assert hashlib.sha256(git("show", f"{head}:{path}")).hexdigest() == value, path

def linked_crates(row):
    linked = {}
    for field, kind in (("externPlatform", "durio_platform"), ("externProtocol", "durio_protocol")):
        link = row[field]
        compiled = next(candidate for candidate in reversed(rows) if candidate["crate"] == kind
                        and candidate.get("libraryArtifacts", {}).get(link["path"]) == link["sha256"])
        check_sources(compiled)
        assert digest(link["path"]) == link["sha256"]
        linked[kind] = link | {"source": compiled["source"]}
    return linked

binary = Path(re.findall(r"Running unittests .*?\((/[^\n]*?/deps/durio_desktop-[a-f0-9]+)\)", log)[-1])
test_binary = out / "normal-hook-test.bin"
subprocess.run(["cp", "-c", str(binary), str(test_binary)], check=True)
test_hash = digest(test_binary)
desktop = next(row for row in reversed(rows) if row["crate"] == "durio_desktop"
               and row.get("binaries", {}).get(str(binary)) == test_hash)
assert desktop["instrumentationFlags"] == ["-C", "instrument-coverage"]
assert Path(desktop["source"]) == root / "apps/desktop/src-tauri/src/main.rs"
check_sources(desktop)

supervisor = binary.parent.parent / "durio-supervisor"
supervisor_hash = digest(supervisor)
supervisor_row = next(row for row in reversed(rows) if row["crate"] == "durio_supervisor"
                      and row["source"].endswith("/main.rs") and supervisor_hash in row.get("binaries", {}).values())
assert Path(supervisor_row["source"]) == root / "crates/supervisor/src/main.rs"
check_sources(supervisor_row)
supervisor_copy = out / "normal-hook-supervisor.bin"
subprocess.run(["cp", "-c", str(supervisor), str(supervisor_copy)], check=True)
assert digest(supervisor_copy) == supervisor_hash

rust = [tuple(map(int, row)) for row in re.findall(r"^test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored;", log, re.M)]
assert rust and all(row[1] == 0 for row in rust)
node = {}
for key, pattern in (("desktop", r"apps/desktop test: ℹ pass (\d+)"),
                     ("gateway", r"packages/gateway test: ℹ pass (\d+)"),
                     ("scripts", r"^ℹ pass (\d+)")):
    node[key] = int(re.findall(pattern, log, re.M)[-1])
profiles = [identity(path) for path in sorted((out / "hook-llvm").glob("*.profraw"))]
assert profiles
result = {
    "head": head, "tree": tree, "base": frozen["base"], "testName": test_name,
    "desktop": identity(binary) | {"source": desktop["source"], **linked_crates(desktop)},
    "desktopCopy": identity(test_binary),
    "supervisor": identity(supervisor) | {"source": supervisor_row["source"], **linked_crates(supervisor_row)},
    "supervisorCopy": identity(supervisor_copy),
    "compiler": identity(compiler), "hook": [identity(path) for path in log_files], "profiles": profiles,
    "rust": dict(passed=sum(row[0] for row in rust), failed=0, ignored=sum(row[2] for row in rust)),
    "node": node,
}
print(json.dumps(result, indent=2))
