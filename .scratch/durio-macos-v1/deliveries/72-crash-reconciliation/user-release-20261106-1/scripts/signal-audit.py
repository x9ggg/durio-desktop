#!/usr/bin/env python3
"""只运行本树热测试 harness；全新合成 marker/log 控制信号观测窗口，无 GUI/真实数据。"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = next(p for p in Path(__file__).resolve().parents if (p / "AGENTS.md").is_file() and (p / "Cargo.toml").is_file())
binary = (ROOT / sys.argv[1]).resolve(strict=True)
out = (ROOT / sys.argv[2]).resolve()
assert binary.is_relative_to(ROOT / "target") and not out.exists()
out.mkdir()
source = Path(__file__).with_name("signal-spy.c")
library = out / "signal-spy.dylib"
compile = ["/Library/Developer/CommandLineTools/usr/bin/clang", "-dynamiclib", "-Wall", "-Wextra", "-Werror", str(source), "-o", str(library)]
subprocess.run(compile, check=True)
name = "run_manager::tests::recovery::user_release::a_user_release_emits_no_signals_even_when_an_unrelated_pid_is_recorded_without_identity"
with tempfile.TemporaryDirectory(prefix="durio-72-signal-") as temporary:
    root = Path(temporary).resolve()
    env = dict(os.environ, DYLD_INSERT_LIBRARIES=str(library), DURIO_TEST_SIGNAL_MARKER=str(root / "active"), DURIO_TEST_SIGNAL_LOG=str(root / "signals.log"), RUST_TEST_THREADS="1")
    argv = [str(binary), name, "--ignored", "--exact", "--color", "never"]
    result = subprocess.run(argv, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    (out / "stdout.txt").write_bytes(result.stdout)
    (out / "stderr.txt").write_bytes(result.stderr)
    signals = (root / "signals.log").read_bytes() if (root / "signals.log").exists() else None
    (out / "confirmation-signals.txt").write_bytes(signals or b"")
    for source_name, destination in [("signals.positive.log", "positive-control-signals.txt"), ("signals.window.json", "confirmation-window.json")]:
        if (root / source_name).exists():
            (out / destination).write_bytes((root / source_name).read_bytes())
    metadata = {"argv": argv, "binarySha256": hashlib.sha256(binary.read_bytes()).hexdigest(), "sourceSha256": hashlib.sha256(source.read_bytes()).hexdigest(), "librarySha256": hashlib.sha256(library.read_bytes()).hexdigest(), "compile": compile, "returncode": result.returncode, "positiveControl": "the same Rust harness must observe its own kill(pid,0) before clearing the log", "confirmationSignalsBytes": None if signals is None else len(signals), "scope": "explicit confirmation window only; positive-control probe/shutdown are outside it"}
    (out / "metadata.json").write_text(json.dumps(metadata, ensure_ascii=False, indent=2) + "\n")
    sys.stdout.buffer.write(result.stdout)
    sys.stderr.buffer.write(result.stderr)
    sys.exit(result.returncode)
