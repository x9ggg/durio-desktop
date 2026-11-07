import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("native73_launcher", HERE / "fail_closed_launcher.py")
launcher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(launcher)

class LauncherCheck(unittest.TestCase):
    def fixture(self, long=False):
        temp = tempfile.TemporaryDirectory(dir="/private/tmp")
        self.addCleanup(temp.cleanup)
        base = Path(temp.name).resolve()
        if long:
            base = base / ("字" * 40)
            base.mkdir()
        data = base / f"home/Library/Application Support/{launcher.ID}"
        cache = base / f"home/Library/Caches/{launcher.ID}"
        account = base / "account-home"
        for path in [data, cache, account / "Library/Keychains"]:
            path.mkdir(parents=True)
        binary = base / "Durio73Coverage.app/Contents/MacOS/durio-desktop-native73-cov"
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b"synthetic unexecutable app bytes")
        supervisor = binary.with_name("durio-supervisor")
        supervisor.write_bytes(b"synthetic unexecutable supervisor bytes")
        marker = {"testMarker": launcher.MARKER, "enabled": True, "appData": str(data),
                  "appCache": str(cache), "accountHome": str(account),
                  "appSha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
                  "supervisorSha256": hashlib.sha256(supervisor.read_bytes()).hexdigest()}
        (base / "native73-marker.json").write_text(json.dumps(marker))
        return base, data, cache, account, binary, marker

    def write(self, base, marker):
        (base / "native73-marker.json").write_text(json.dumps(marker))

    def test_valid_binding_returns_only_the_pinned_binary_and_clean_environment(self):
        base, _, _, _, binary, _ = self.fixture()
        actual, env = launcher.prepare(base)
        self.assertEqual(actual, binary)
        self.assertEqual(env, {"HOME": str(base / "home"), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "LLVM_PROFILE_FILE": str(base / "native-%p.profraw")})

    def test_disabled_wrong_and_absent_marker_never_reach_exec(self):
        for change in [{"enabled": False}, {"testMarker": "wrong"}]:
            with self.subTest(change=change):
                base, _, _, _, _, marker = self.fixture()
                self.write(base, marker | change)
                with self.assertRaisesRegex(ValueError, "marker"):
                    launcher.prepare(base)
        base, *_ = self.fixture()
        (base / "native73-marker.json").unlink()
        with self.assertRaises(OSError):
            launcher.prepare(base)

    def test_each_data_cache_and_account_binding_is_required(self):
        for key in ["appData", "appCache", "accountHome"]:
            with self.subTest(key=key):
                base, _, _, _, _, marker = self.fixture()
                self.write(base, marker | {key: "/forbidden/unrelated"})
                with self.assertRaisesRegex(ValueError, "binding"):
                    launcher.prepare(base)

    def test_symlinked_data_cache_and_account_paths_are_refused(self):
        for index in [1, 2, 3]:
            with self.subTest(index=index):
                items = self.fixture()
                base, path = items[0], items[index]
                saved = path.with_name(path.name + ".saved")
                path.rename(saved)
                path.symlink_to(saved, target_is_directory=True)
                with self.assertRaises(ValueError):
                    launcher.prepare(base)

    def test_pinned_app_and_supervisor_bytes_cannot_change(self):
        for name in ["durio-desktop-native73-cov", "durio-supervisor"]:
            with self.subTest(name=name):
                base, _, _, _, binary, _ = self.fixture()
                binary.with_name(name).write_bytes(b"changed bytes")
                with self.assertRaisesRegex(ValueError, "hash mismatch"):
                    launcher.prepare(base)

    def test_a_missing_synthetic_keychain_directory_is_refused(self):
        base, _, _, account, _, _ = self.fixture()
        (account / "Library/Keychains").rmdir()
        with self.assertRaises(OSError):
            launcher.prepare(base)

    def test_overlong_multibyte_socket_paths_are_refused(self):
        base, *_ = self.fixture(long=True)
        with self.assertRaisesRegex(ValueError, "UTF-8 budget"):
            launcher.prepare(base)

    def test_the_real_entry_refuses_overrides_before_it_can_touch_the_fixed_base(self):
        result = subprocess.run([sys.executable, str(HERE / "fail_closed_launcher.py"), "/forbidden"],
                                capture_output=True, check=False)
        self.assertEqual(result.returncode, 64)
        self.assertIn(b"accepts no overrides", result.stderr)

if __name__ == "__main__":
    unittest.main()
