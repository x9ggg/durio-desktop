"""Run the real public-seam tests in mutator's private Rust overlay.

Cargo and rustc must see actual manifest/module files in the worker, not resolve
symlinked manifests back to the original package. APFS copies give the worker its
own build cache; no target directory is shared with the ticket worktree.
"""
from pathlib import Path
import subprocess

ticket = next(parent for parent in Path(__file__).resolve().parents if (parent / "Cargo.toml").is_file())
working = Path.cwd()
if working != ticket:
    target = working / "target"
    target.mkdir(exist_ok=True)
    if not (target / "debug").exists():
        subprocess.run(["cp", "-cR", str(ticket / "target/debug"), str(target / "debug")], check=True)
    for name in [
        "apps/desktop/src-tauri/Cargo.toml",
        "apps/desktop/src-tauri/build.rs",
        "apps/desktop/src-tauri/src/main.rs",
        "apps/desktop/src-tauri/src/supervisor.rs",
    ]:
        path = working / name
        if path.is_symlink():
            source = path.read_bytes()
            path.unlink()
            path.write_bytes(source)
# Force a real baseline compile so the threefold timeout also covers a worker compile.
(working / "apps/desktop/src-tauri/src/main.rs").touch()
result = subprocess.run([
    "cargo", "test", "-p", "durio-desktop", "git_", "--", "--color", "never"
], cwd=working)
raise SystemExit(result.returncode)
