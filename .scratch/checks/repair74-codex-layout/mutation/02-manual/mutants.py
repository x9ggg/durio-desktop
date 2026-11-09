# Manual mutants for changed sites the mutator cannot express. Run with the clone root as cwd; restores bytes after each.
import subprocess, sys, pathlib
M = [
  ("M1", "scripts/tier-a/files.ts", "  if (isAbsolute(target)) throw new Error(`link is not relative: ${path} -> ${target}`);\n", ""),
  ("M2", "scripts/tier-a/files.ts", "if (stat.isSymbolicLink()) assertPackageLink(root, path);", "if (stat.isSymbolicLink()) {}"),
  ("M3", "scripts/tier-a/files.ts", "    lstatSync(path).isSymbolicLink()\n", "    false\n"),
  ("M4", "scripts/tier-a/stage.ts", "`Contents/${executable ? 'Helpers' : 'Resources/durio'}/codex/${path}`", "`Contents/Helpers/codex/${path}`"),
  ("M5", "scripts/tier-a/stage.ts", "else if (readlinkSync(path) !== file.link)", "else if (false)"),
  ("M6", "scripts/tier-a/stage.ts", "    symlinkSync(codexManifestTarget, join(work, codexManifestLink));\n", ""),
  ("M7", "scripts/tier-a/files.ts", "assertPackageLink(root, path)", "assertPackageLink(directory, path)"),
  ("M8", "scripts/tier-a/stage.ts", "  codexManifestLink,\n  `Contents/Resources/durio/${gatewayEntrypoint}`", "  `Contents/Resources/durio/${gatewayEntrypoint}`"),
]
for name, file, old, new in M:
    p = pathlib.Path(file); orig = p.read_bytes(); text = orig.decode()
    assert text.count(old) == 1, (name, old)
    p.write_text(text.replace(old, new))
    try:
        r = subprocess.run(["apps/desktop/sidecars/node/bin/node", "--test", "scripts/tier-a/stage.test.ts"], capture_output=True, text=True, timeout=600)
    finally:
        p.write_bytes(orig)
    out = r.stdout + r.stderr
    fails = [l for l in out.splitlines() if l.startswith("✖") and "failing tests" not in l]
    print(f"{name} {'KILLED' if r.returncode else 'SURVIVED'} exit={r.returncode} {file}: {old.strip()[:70]!r} -> {new.strip()[:40]!r}")
    for l in sorted(set(fails))[:3]: print("   ", l[:150])
    sys.stdout.flush()
