# Manual mutants for review-fix sites the mutator cannot express. Run with the clone root as cwd; restores bytes after each.
import subprocess, sys, pathlib
M = [
  ("N1", "scripts/tier-a/files.ts", "stat.isSymbolicLink() && relative(root, path) === link", "stat.isSymbolicLink()"),
  ("N2", "scripts/tier-a/stage.ts", "    else verifyLink(path, file.link, label);\n", ""),
  ("N3", "scripts/tier-a/stage.ts", "assertArm64Executable(path, 'Helpers code');", "{}"),
  ("N4", "scripts/tier-a/stage.ts", "filesIn(join(output, 'Contents/Helpers'), relative('Contents/Helpers', codexManifestLink))", "filesIn(join(output, 'Contents/Helpers'))"),
  ("N5", "scripts/tier-a/stage.ts", "files: inventory(work, codexManifestLink),", "files: inventory(work),"),
  ("N6", "scripts/tier-a/stage.ts", "  throw new Error(`invalid ${manifest} entry: ${JSON.stringify(entry)}`);\n", "  return entry as Identity;\n"),
  ("N7", "scripts/tier-a/stage.ts", "  if (!stat) throw new Error(`${label}: missing asset ${path}`);\n", ""),
  ("N8", "scripts/tier-a/stage.ts", "  verifyLink(join(output, codexManifestLink), codexManifestTarget, 'Codex package manifest link');\n", ""),
  ("N9", "scripts/tier-a/stage.ts", "throw new Error(`${label} is not an arm64 Mach-O executable: ${path}`);", "throw new Error(`supervisor is not an arm64 Mach-O executable: ${path}`);"),
  ("N10", "scripts/tier-a/files.ts", "relative(root, path) === link", "name === link"),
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
