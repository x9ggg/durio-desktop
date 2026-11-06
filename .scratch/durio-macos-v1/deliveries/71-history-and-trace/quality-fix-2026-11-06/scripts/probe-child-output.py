"""用同一实际 child 二进制／参数对照 libtest 输出；child stdout 始终接 pipe。"""

from datetime import datetime, timezone
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys


def digest_file(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def line_prefixes(data, limit=8, width=180):
    result = []
    start = 0
    for number in range(1, limit + 1):
        if start >= len(data):
            break
        end = data.find(b"\n", start)
        if end == -1:
            end = len(data)
        result.append(
            {
                "line": number,
                "byteLength": end - start,
                "prefix": data[start : min(end, start + width)].decode("utf-8", "replace"),
            }
        )
        start = end + 1
    return result


root = Path.cwd().resolve()
delivery = root / ".scratch/durio-macos-v1/deliveries/71-history-and-trace/quality-fix-2026-11-06"
log = (delivery / "checks/pre-commit-code-serial/output.txt").read_text()
match = re.search(r"Running unittests src/main.rs \((target/debug/deps/[^)]+)\)", log)
assert match, "第三轮实际测试二进制未出现在正常 hook 日志中"
binary = root / match.group(1)
binary_sha = digest_file(binary)
argv = [
    str(binary),
    "--exact",
    "editor::tests::save_cut_short_child_process",
    "--ignored",
    "--nocapture",
]
out = Path(sys.argv[1])
out.mkdir(exist_ok=False)
environment = dict(os.environ)
records = []
for threads in ["1", "4"]:
    case = out / f"threads-{threads}"
    case.mkdir(exist_ok=False)
    started = datetime.now(timezone.utc).isoformat()
    child = subprocess.run(
        argv,
        cwd=root,
        env={**environment, "RUST_TEST_THREADS": threads},
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )
    stdout = child.stdout
    compressed = gzip.compress(stdout, compresslevel=6, mtime=0)
    (case / "stdout.txt.gz").write_bytes(compressed)
    (case / "stderr.txt").write_bytes(child.stderr)
    marker = b"OUTCOME "
    position = stdout.find(marker)
    line_start = stdout.rfind(b"\n", 0, position) + 1 if position >= 0 else None
    counts = re.findall(
        rb"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out",
        stdout,
    )
    record = {
        "startedAt": started,
        "finishedAt": datetime.now(timezone.utc).isoformat(),
        "argv": argv,
        "cwd": str(root),
        "binarySha256": binary_sha,
        "explicitEnvironment": {"RUST_TEST_THREADS": threads},
        "stdoutTransport": "subprocess.PIPE；child 退出后才由父进程 gzip 写盘，未将 child stdout 接 regular file",
        "exitCode": child.returncode,
        "stdoutBytes": len(stdout),
        "stdoutSha256": hashlib.sha256(stdout).hexdigest(),
        "stdoutGzipBytes": len(compressed),
        "stdoutGzipSha256": hashlib.sha256(compressed).hexdigest(),
        "stderrSha256": hashlib.sha256(child.stderr).hexdigest(),
        "testResultCounts": [[part.decode() for part in count] for count in counts],
        "outcomeCount": stdout.count(marker),
        "outcomeByteOffset": position,
        "outcomeAtLineStart": position >= 0 and position == line_start,
        "sameLineBeforeOutcome": stdout[line_start:position].decode("utf-8", "replace") if position >= 0 else None,
        "firstLinePrefixes": line_prefixes(stdout),
    }
    (case / "receipt.json").write_text(json.dumps(record, ensure_ascii=False, indent=2) + "\n")
    records.append(record)
    print(json.dumps({key: record[key] for key in ["explicitEnvironment", "exitCode", "testResultCounts", "stdoutBytes", "outcomeCount", "outcomeAtLineStart", "sameLineBeforeOutcome"]}, ensure_ascii=False))

assert digest_file(binary) == binary_sha, "对照期间实际测试二进制改变"
(out / "summary.json").write_text(
    json.dumps(
        {
            "binarySha256BeforeAndAfter": binary_sha,
            "onlyEnvironmentDifference": "RUST_TEST_THREADS: 1 vs 4；其余环境继承同一份父环境，未记录环境值",
            "records": records,
        },
        ensure_ascii=False,
        indent=2,
    )
    + "\n"
)
