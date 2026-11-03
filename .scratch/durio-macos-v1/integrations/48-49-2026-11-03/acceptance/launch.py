#!/usr/bin/python3
"""Launch the pinned development acceptance build with a synthetic data area."""
import hashlib
import json
import os
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

folder = Path(__file__).resolve().parent
manifest = json.loads((folder / "build-manifest.json").read_text())
repo = Path(manifest["repository"])
for name, expected in manifest["sourceHashes"].items():
    path = repo / name
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit("候选源码已变化，请重新准备验收：" + name)
for name, expected in manifest["artifactHashes"].items():
    path = Path(name)
    if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit("验收构建已变化或缺失，请重新准备：" + name)
root = Path(manifest["smokeRoot"] if "--smoke" in sys.argv else manifest["humanRoot"])
marker = root / "owned-by-durio-integration"
if not marker.is_file() or marker.read_text() != "495c27f0\n":
    raise SystemExit("本轮隔离数据区已丢失或不匹配，请重新准备。")
print("候选：" + manifest["codeCandidate"], flush=True)
print("空项目：" + str(root / "empty-project"), flush=True)
print("普通项目：" + str(root / "existing-project"), flush=True)
print("模型未配置；本次使用隔离数据区。退出应用用 Command-Q。", flush=True)
if "--check" in sys.argv:
    raise SystemExit(0)
env = {"HOME": str(root / "h"), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
       "TMPDIR": str(root / "tmp") + "/", "LANG": "en_US.UTF-8"}
stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S.%fZ")
log = root / ("launch-" + stamp + ".log")
print("启动日志：" + str(log), flush=True)
with log.open("xb") as output:
    result = subprocess.run([manifest["executable"]], cwd=repo, env=env,
                            stdout=output, stderr=subprocess.STDOUT)
raise SystemExit(result.returncode)
