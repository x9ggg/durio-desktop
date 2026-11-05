import hashlib, importlib.util, json, os, tempfile, unittest
from pathlib import Path
spec = importlib.util.spec_from_file_location("native72", Path(__file__).with_name("fail_closed_launcher.py"))
launcher = importlib.util.module_from_spec(spec)
spec.loader.exec_module(launcher)

class LauncherBoundary(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name).resolve()
        self.base = self.root / "base"; self.base.mkdir()
        self.short = self.root / "short"; self.short.symlink_to(self.base, target_is_directory=True)
        self.home = self.base / "home"; self.home.mkdir()
        self.app = self.base / "Durio72.app/Contents/MacOS/durio-desktop"
        self.app.parent.mkdir(parents=True); self.app.write_text("stub never executed")
        self.supervisor = self.app.with_name("durio-supervisor"); self.supervisor.write_text("stub never executed")
        self.marker = self.base / "native72-marker.json"
        self.marker.write_text(json.dumps({"testMarker":launcher.MARKER,"enabled":True,"appSha256":hashlib.sha256(self.app.read_bytes()).hexdigest(),"supervisorSha256":hashlib.sha256(self.supervisor.read_bytes()).hexdigest()}))
        (self.base / "upstream.json").write_text('{"port":12345}')
    def tearDown(self):
        self.temp.cleanup()
    def test_absent_or_disabled_marker_is_refused(self):
        self.marker.unlink()
        with self.assertRaises(FileNotFoundError): launcher.prepare(self.base,self.short)
        self.marker.write_text('{"enabled":false}')
        with self.assertRaisesRegex(ValueError,"required test marker"): launcher.prepare(self.base,self.short)
    def test_an_alias_or_home_escaping_the_fixed_base_is_refused(self):
        other = self.root / "other"; other.mkdir()
        self.short.unlink(); self.short.symlink_to(other,target_is_directory=True)
        with self.assertRaisesRegex(ValueError,"short HOME alias"): launcher.prepare(self.base,self.short)
        self.short.unlink(); self.short.symlink_to(self.base,target_is_directory=True)
        self.home.rmdir(); self.home.symlink_to(other,target_is_directory=True)
        with self.assertRaisesRegex(ValueError,"symlink refused"): launcher.prepare(self.base,self.short)
    def test_replaced_binary_is_refused_before_exec(self):
        self.app.write_text("different binary")
        with self.assertRaisesRegex(ValueError,"binary mismatch"): launcher.prepare(self.base,self.short)
    def test_inherited_home_and_provider_variables_are_ignored(self):
        before = dict(os.environ)
        try:
            os.environ.update(HOME="/would-escape",DURIO_MODEL_BASE_URL="https://must-never-be-used.test",REAL_CREDENTIAL="must-not-be-inherited")
            binary, env, paths = launcher.prepare(self.base,self.short)
            self.assertEqual(binary,self.app)
            self.assertEqual(env["HOME"],str(self.short / "home"))
            self.assertEqual(env["DURIO_MODEL_BASE_URL"],"http://127.0.0.1:12345/v1")
            self.assertNotIn("REAL_CREDENTIAL",env)
            self.assertEqual(Path(paths["data"]),self.base / "home/Library/Application Support/app.durio.desktop.dev.native72")
        finally:
            os.environ.clear(); os.environ.update(before)

if __name__ == "__main__": unittest.main(verbosity=2)
