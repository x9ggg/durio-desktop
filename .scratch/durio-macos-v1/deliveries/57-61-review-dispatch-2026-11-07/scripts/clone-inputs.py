"""APFS clone pinned dependencies to this worktree. No regular-copy fallback."""

import ctypes
import hashlib
import json
import os
from pathlib import Path
import stat
import sys


def sha(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


source, dest = (Path(path).resolve(strict=True) for path in sys.argv[1:])
assert source != dest
paths = (
    "node_modules",
    "apps/desktop/node_modules",
    "packages/gateway/node_modules",
    "apps/desktop/sidecars",
)
pins = {
    "pnpm-lock.yaml": "d36bcb57ae189d113ba6265ea2d4e255d3a32c2ac42c6250bbc3494303f9d5c6",
    "node_modules/.pnpm/lock.yaml": "ef439a9c55959df73b7d6091054fac99cb220013ab8d241bd9221d16ba4022ec",
    "apps/desktop/sidecars/node/bin/node": "533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4",
    "apps/desktop/sidecars/codex/vendor/aarch64-apple-darwin/bin/codex":
        "39acf979729dd290f9a24ee38b2914e036c91b65952872e28ae2a6b88a7db7c1",
    "packages/gateway/node_modules/@earendil-works/pi-coding-agent/package.json":
        "df6883685382d6a914e5797232744c26579fe7db5576ea0e9c859d018ca2d54e",
    "packages/gateway/node_modules/@earendil-works/pi-ai/package.json":
        "36df91142c18a5912eafab0f2783bb4d88cdd101c5c5e7fd9173d4387cc5cced",
}
for path, digest in pins.items():
    assert sha(source / path) == digest, path
assert sha(dest / "pnpm-lock.yaml") == pins["pnpm-lock.yaml"]
for path in paths:
    existing = source / path
    incoming = dest / path
    assert existing.is_dir() and not existing.is_symlink(), existing
    assert not os.path.lexists(incoming) and incoming.parent.resolve() == incoming.parent, incoming

clonefile = ctypes.CDLL(None, use_errno=True).clonefile
clonefile.argtypes = (ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int)
clonefile.restype = ctypes.c_int
links = []
cloned = 0


def clone(left, right):
    global cloned
    info = left.lstat()
    if stat.S_ISDIR(info.st_mode):
        right.mkdir(mode=0o700)
        for child in sorted(left.iterdir()):
            clone(child, right / child.name)
        right.chmod(stat.S_IMODE(info.st_mode))
    elif stat.S_ISLNK(info.st_mode):
        target = os.readlink(left)
        assert not Path(target).is_absolute() and left.resolve(strict=True).is_relative_to(source), left
        right.symlink_to(target)
        links.append(right)
    elif stat.S_ISREG(info.st_mode):
        if clonefile(os.fsencode(left), os.fsencode(right), 0):
            error = ctypes.get_errno()
            raise OSError(error, os.strerror(error), str(left))
        clone_info = right.lstat()
        assert clone_info.st_ino != info.st_ino and clone_info.st_nlink == 1, right
        assert clone_info.st_mode == info.st_mode and clone_info.st_size == info.st_size, right
        cloned += 1
    else:
        raise SystemExit(f"unsupported input: {left}")


for path in paths:
    clone(source / path, dest / path)
for link in links:
    assert link.resolve(strict=True).is_relative_to(dest), link
for path, digest in pins.items():
    assert sha(dest / path) == digest, path

print(json.dumps({
    "source": str(source),
    "destination": str(dest),
    "clonedRegularFiles": cloned,
    "localSymlinks": len(links),
    "verifiedPins": pins,
}, indent=2))
