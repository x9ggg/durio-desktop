"""Launch exactly one prebound project evidence command; no automatic stage queue.

The unchanged v2 controller owns Cargo's finite poll and signal boundaries. This
outer launcher preserves raw project stdout/stderr and preflight, and never signals.
"""
import hashlib
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import time


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    bound, case, stage, group = Path(sys.argv[1]).resolve(), sys.argv[2], sys.argv[3], Path(sys.argv[4]).resolve()
    row = next(item for item in json.loads((bound / "commands.json").read_text())["checks"]
        if item["case"] == case and item["stage"] == stage)
    worker = Path(row["cwd"])
    meta = worker / ".measurement55"
    binding = json.loads((meta / "binding.json").read_text())
    seal = json.loads((group / "authorization-seal.json").read_text())
    assert binding["bound"] == str(bound) and not Path(row["output"]).exists()
    assert sha(meta / "binding.json") == seal["binding_sha256"]
    assert sha(meta / "runtime-authorization.json") == seal["authorization_sha256"]
    assert shutil.disk_usage(worker).free >= 4 * 1024**3
    spec = importlib.util.spec_from_file_location("measurement55_v2", meta / "command.py")
    controller = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(controller)
    assert controller.verify_static(binding)[0] == row["variant"]
    ps = subprocess.run(["/bin/ps", "-axo", "pid=,ppid=,lstart=,comm="], capture_output=True, text=True)
    assert ps.returncode == 0
    active = [line for line in ps.stdout.splitlines() if Path(line.split()[-1]).name in ["cargo", "rustc", "rustdoc"]]
    assert not active, "another Rust process is active"
    lsof = subprocess.run(["/usr/sbin/lsof", "-n", "-P", "-F", "pcn"], capture_output=True, text=True)
    records, current = [], []
    def keep(record):
        if any(str(worker) in line or binding["target_dir"] in line for line in record):
            records.extend(record)
    for line in lsof.stdout.splitlines():
        if line.startswith("p"):
            keep(current)
            current = [line]
        else:
            current.append(line)
    keep(current)
    assert not records, "target or worker is still open by an earlier command"
    prefix = group / (case + "-" + stage)
    started, free = time.time(), shutil.disk_usage(worker).free
    with Path(str(prefix) + ".outer.stdout").open("xb") as stdout, Path(str(prefix) + ".outer.stderr").open("xb") as stderr:
        result = subprocess.run(row["command"], cwd=worker, stdout=stdout, stderr=stderr)
    report = {"case": case, "stage": stage, "variant": row["variant"], "argv": row["command"],
        "cwd": str(worker), "exit": result.returncode, "started": started, "finished": time.time(),
        "free_before": free, "free_after": shutil.disk_usage(worker).free, "output": row["output"],
        "fresh_variant_source_runtime_tool_verification": True, "active_rust_before": active,
        "target_worker_open_before": records, "lsof_exit": lsof.returncode,
        "binding_sha256": seal["binding_sha256"], "authorization_sha256": seal["authorization_sha256"]}
    with Path(str(prefix) + ".launch.json").open("x") as stream:
        stream.write(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    print(json.dumps(report, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
