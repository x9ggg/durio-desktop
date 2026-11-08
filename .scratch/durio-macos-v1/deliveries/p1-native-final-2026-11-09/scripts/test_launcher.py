#!/usr/bin/env python3
"""launcher／marker 的失败关闭检查。只用 /bin/sh 假二进制，不构建、不启动 App。

python3 -B test_launcher.py   （在临时 /private/tmp/nft<随机> 下自建并自删）
"""
import json
import os
import secrets
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import guard
import nf_common as c

HERE = Path(__file__).resolve().parent


class LauncherRefusals(unittest.TestCase):
    def setUp(self):
        os.umask(0o022)
        self.base = Path(f"/private/tmp/nft{secrets.token_hex(3)}")
        self.addCleanup(shutil.rmtree, self.base, True)
        self.outside = Path(tempfile.mkdtemp(prefix="nft-params-", dir="/private/tmp"))
        self.addCleanup(shutil.rmtree, self.outside, True)
        params = {
            "intRepo": "/nonexistent/int", "candidateCommit": "a" * 40, "candidateTree": "b" * 40,
            "hookCommit": "a" * 40, "hookTree": "b" * 40, "hookBinding": "/nonexistent/binding.json",
            "hookBindingSha256": "c" * 64, "supervisor": {"path": "/nonexistent/s", "sha256": "d" * 64},
            "desktopTestBinary": {"path": "/nonexistent/t", "sha256": "e" * 64},
            "base": str(self.base), "targetDir": str(self.outside / "target"), "nIdentifier": "app.durio.tnftest",
            "markerTtlSeconds": 120, "heavyLock": str(self.outside / "heavy.lock"),
            "evidenceRoot": str(self.outside / "evidence"), "sidecars": str(self.outside / "sidecars"),
        }
        self.params = self.outside / "params.json"
        self.params.write_text(json.dumps(params))
        self.base.mkdir(mode=0o700)
        c.bind(self.base / "params.lock.json", {"paramsSha256": c.sha(self.params), "params": params})
        self.lay = c.layout(c.load_params(self.params))
        for prof in self.lay["profiles"].values():
            for key in ("home", "keychains", "data", "config", "localData", "cache", "log", "tmp", "profraw"):
                prof[key].mkdir(mode=0o700, parents=True, exist_ok=True)
        self.env_out = self.base / "env.json"
        self.lay["binaryN"].parent.mkdir(parents=True)
        self.lay["binaryN"].write_text(
            f"#!/bin/sh\nexec /usr/bin/env > '{self.env_out}'\n")
        self.lay["binaryN"].chmod(0o755)
        self.lay["supervisorN"].write_text("#!/bin/sh\nexit 0\n")
        self.lay["supervisorN"].chmod(0o755)
        c.bind(self.base / "built-binding.json", {"n": {"appSha256": c.sha(self.lay["binaryN"]),
                                                        "supervisorSha256": c.sha(self.lay["supervisorN"])}})

    def launch(self, *extra):
        return subprocess.run([sys.executable, "-B", HERE / "launcher.py", self.params, *extra], env={},
                              capture_output=True, timeout=30)

    def marker(self, **change):
        marker = json.loads(self.lay["marker"].read_text()) | change
        guard.write_marker(self.lay, marker)

    def test_enabled_marker_execs_with_exactly_the_whitelisted_environment(self):
        guard.marker(self.params, "enable", "normal")
        self.assertEqual(self.launch().returncode, 0)
        env = dict(line.split("=", 1) for line in self.env_out.read_text().splitlines())
        for added_by_sh in ("PWD", "SHLVL", "_", "OLDPWD"):
            env.pop(added_by_sh, None)
        self.assertEqual(set(env), {"HOME", "DURIO_NF_ACCOUNT_HOME", "DURIO_NF_NONCE", "TMPDIR", "PATH", "LLVM_PROFILE_FILE"})
        self.assertEqual(env["HOME"], str(self.lay["profiles"]["normal"]["home"]))

    def test_disabled_missing_expired_and_foreign_markers_refuse(self):
        self.assertEqual(self.launch().returncode, 64, "no marker")
        guard.marker(self.params, "disable")
        self.assertEqual(self.launch().returncode, 64, "disabled")
        guard.marker(self.params, "enable", "blocked")
        self.marker(notAfter=1)
        self.assertEqual(self.launch().returncode, 64, "expired")
        guard.marker(self.params, "enable", "blocked")
        self.marker(identifier="app.durio.desktop.dev")
        self.assertEqual(self.launch().returncode, 64, "default identifier")
        guard.marker(self.params, "enable", "blocked")
        marker = json.loads(self.lay["marker"].read_text())
        marker["paths"]["data"] = "/Users/x/Library/Application Support/app.durio.desktop.dev"
        guard.write_marker(self.lay, marker)
        self.assertEqual(self.launch().returncode, 64, "redirected data path")
        self.assertFalse(self.env_out.exists())

    def test_hash_mismatch_symlink_extra_argument_and_changed_params_refuse(self):
        guard.marker(self.params, "enable", "normal")
        self.assertEqual(self.launch("--anything").returncode, 64, "extra argument")
        data = self.lay["profiles"]["normal"]["data"]
        data.rmdir()
        data.symlink_to(self.base)
        self.assertEqual(self.launch().returncode, 64, "symlinked data dir")
        data.unlink()
        data.mkdir(mode=0o700)
        with self.lay["binaryN"].open("a") as f:
            f.write("# changed\n")
        self.assertEqual(self.launch().returncode, 64, "binary hash mismatch")
        self.params.write_text(self.params.read_text().replace("tnftest", "tnfother"))
        self.assertEqual(self.launch().returncode, 64, "params changed after bind")
        self.assertFalse(self.env_out.exists())


if __name__ == "__main__":
    unittest.main()
