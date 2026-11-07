"""Only synthetic dummy binaries; the launcher itself is not executed here."""
import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest

from fail_closed_launcher import ID, MARKER, prepare

class LauncherTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(dir="/private/tmp")
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.data = self.base / f"home/Library/Application Support/{ID}"
        self.cache = self.base / f"home/Library/Caches/{ID}"
        self.account = self.base / "account-home"
        self.bin = self.base / "Durio51ReviewQ2.app/Contents/MacOS"
        self.marker = self.base / "native51-marker.json"
        for path in (self.data, self.cache, self.account / "Library/Keychains", self.bin):
            path.mkdir(parents=True)
        app, supervisor = b"dummy app", b"dummy worker"
        self.app = self.bin / "durio-desktop-native51q2"
        self.app.write_bytes(app)
        (self.bin / "durio-supervisor").write_bytes(supervisor)
        self.proof = {
            "enabled": True, "testMarker": MARKER,
            "appData": str(self.data), "appCache": str(self.cache), "accountHome": str(self.account),
            "appSha256": hashlib.sha256(app).hexdigest(), "supervisorSha256": hashlib.sha256(supervisor).hexdigest(),
        }
        self.set_marker()

    def set_marker(self, **changes):
        self.marker.write_text(json.dumps(self.proof | changes))

    def test_matching_fixture_returns_only_its_own_image_and_environment(self):
        app, env = prepare(self.base)
        self.assertEqual(app, self.app)
        self.assertEqual(env, {"HOME": str(self.base / "home"), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin"})

    def test_unbound_disabled_or_wrong_hash_refuse(self):
        for changes in ({"enabled": False}, {"testMarker": "bad"}, {"appData": "/not-a-fixture"}, {"appSha256": "bad"}):
            self.set_marker(**changes)
            with self.assertRaises(ValueError):
                prepare(self.base)

    def test_symlinked_ancestor_or_group_write_refuses(self):
        self.cache.chmod(0o777)
        with self.assertRaises(ValueError):
            prepare(self.base)
        self.cache.rmdir()
        os.symlink(self.data, self.cache)
        with self.assertRaises(ValueError):
            prepare(self.base)

if __name__ == "__main__":
    unittest.main(verbosity=2)
