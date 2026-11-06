import hashlib
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("native72a_launcher", Path(__file__).with_name("fail_closed_launcher.py"))
launcher = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(launcher)

class LauncherTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir="/private/tmp", prefix="")
        self.parent = Path(self.temp.name).resolve()
        self.base = self.parent / "new-base"
        self.base.mkdir()
        self.short = self.parent / "short"
        self.short.symlink_to(self.base)
        self.data = self.base / "home/Library/Application Support" / launcher.IDENTIFIER
        self.cache = self.base / "home/Library/Caches" / launcher.IDENTIFIER
        self.data.mkdir(parents=True)
        self.cache.mkdir(parents=True)
        self.account = self.base / "account-home"
        (self.account / "Library/Keychains").mkdir(parents=True)
        self.app = self.base / "Durio72A.app/Contents/MacOS"
        self.app.mkdir(parents=True)
        self.binary = self.app / "durio-desktop"
        self.supervisor = self.app / "durio-supervisor"
        self.binary.write_bytes(b"dummy test binary, never executed")
        self.supervisor.write_bytes(b"dummy supervisor, never executed")
        self.marker = {"testMarker": launcher.MARKER, "enabled": True, "accountHome": str(self.account), "appData": str(self.data), "appCache": str(self.cache), "appSha256": hashlib.sha256(self.binary.read_bytes()).hexdigest(), "supervisorSha256": hashlib.sha256(self.supervisor.read_bytes()).hexdigest()}
        self.write_marker()

    def tearDown(self):
        self.temp.cleanup()

    def write_marker(self):
        (self.base / "native72a-marker.json").write_text(json.dumps(self.marker))

    def test_the_only_native_bindings_are_the_new_authorized_paths_and_marker(self):
        self.assertEqual(launcher.BASE, Path("/private/tmp/durio-t72-user-release-20261106-1"))
        self.assertEqual(launcher.SHORT, Path("/private/tmp/t72a1"))
        self.assertEqual(launcher.IDENTIFIER, "app.durio.t72a1106")
        self.assertEqual(launcher.MARKER, "durio-t72a-native-20261106-1-v3-short-id")

    def test_an_empty_or_polluted_caller_environment_cannot_change_the_prepared_paths_or_add_model_configuration(self):
        for caller in [{}, {"HOME": "/unrelated/home", "DURIO_MODEL_BASE_URL": "https://example.invalid", "DURIO_MODEL_CREDENTIAL_ENV": "UNRELATED"}]:
            with patch.dict(os.environ, caller, clear=True):
                binary, environment, paths = launcher.prepare(self.base, self.short)
            self.assertEqual(binary, self.binary)
            self.assertEqual(set(environment), {"HOME", "PATH"})
            self.assertEqual(environment["HOME"], str(self.short / "home"))
            self.assertEqual(paths["data"], str(self.data))
            self.assertEqual(paths["cache"], str(self.cache))

    def test_missing_wrong_or_disabled_markers_refuse_before_exec(self):
        for marker in [{}, {**self.marker, "testMarker": "old-or-wrong"}, {**self.marker, "enabled": False}]:
            self.marker = marker
            self.write_marker()
            with self.assertRaises((ValueError, KeyError)):
                launcher.prepare(self.base, self.short)
        (self.base / "native72a-marker.json").unlink()
        with self.assertRaises(OSError):
            launcher.prepare(self.base, self.short)

    def test_both_marker_paths_and_binary_hashes_are_required(self):
        valid = self.marker.copy()
        for key in ["appData", "appCache", "accountHome", "appSha256", "supervisorSha256"]:
            self.marker = {**valid, key: "mismatch"}
            self.write_marker()
            with self.assertRaises(ValueError):
                launcher.prepare(self.base, self.short)

    def test_data_cache_marker_and_binary_symlinks_cannot_escape(self):
        for path in [self.data, self.cache, self.account, self.account / "Library/Keychains", self.base / "native72a-marker.json", self.binary]:
            saved = path.with_name(path.name + ".saved")
            path.rename(saved)
            path.symlink_to(self.parent)
            with self.assertRaises(ValueError):
                launcher.prepare(self.base, self.short)
            path.unlink()
            saved.rename(path)

    def test_argument_overrides_never_read_paths_or_execute_the_app(self):
        with patch.object(sys, "argv", ["launcher", "override"]), patch.object(launcher, "prepare") as prepare, patch.object(launcher.os, "execve") as execute:
            with self.assertRaises(ValueError):
                launcher.main()
            prepare.assert_not_called()
            execute.assert_not_called()

    def test_the_control_socket_length_check_counts_utf8_bytes_before_exec(self):
        long_short = self.parent / ("字" * 30)
        long_short.symlink_to(self.base)
        with self.assertRaisesRegex(ValueError, "control socket path too long"):
            launcher.prepare(self.base, long_short)

    def test_a_simulated_automatic_relaunch_with_no_environment_is_refused_when_disabled(self):
        self.marker["enabled"] = False
        self.write_marker()
        with patch.dict(os.environ, {}, clear=True), patch.object(launcher, "BASE", self.base), patch.object(launcher, "SHORT", self.short), patch.object(sys, "argv", ["launcher"]), patch.object(launcher.os, "execve") as execute:
            with self.assertRaises(ValueError):
                launcher.main()
            execute.assert_not_called()

if __name__ == "__main__":
    unittest.main()
