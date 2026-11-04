# 手工变异：逐个施加于 worktree、用 check:evidence 记录，之后按原字节还原并 touch。
# 用法：python3 manual.py OUT_SUBDIR TESTS_FILE [baseline] [mutant-id ...]
import json, os, subprocess, sys, time, pathlib
ROOT = pathlib.Path('/Users/nineofour/.codex/worktrees/durio-p1-fix-67-mutants/Durio-desktop')
SRC = ROOT / 'apps/desktop/src-tauri/src/verification.rs'
out_dir = ROOT / sys.argv[1]
tests = [t for t in open(sys.argv[2]).read().split('\n') if t]
MUTANTS = {
  'm076-draft-plus1': (76, 'i + 1', 'i + 0'),
  'm593-problems-kind-eq': (593, 'i.key == evidence.item_key', 'i.key != evidence.item_key'),
  'm607-problems-version-eq': (607, 'Some(crate::editor::version(&bytes)) == version', 'Some(crate::editor::version(&bytes)) != version'),
  'm633-adjust-based-on-ne': (633, 'plan.version != request.based_on', 'plan.version == request.based_on'),
  'm639-adjust-plus-to-minus': (639, 'plan.version + 1', 'plan.version - 1'),
  'm639-adjust-1-to-0': (639, 'plan.version + 1', 'plan.version + 0'),
  'm680-latest-delete-not': (680, 'if !latest.iter()', 'if latest.iter()'),
  'm680-latest-eq': (680, 'e.item_key == evidence.item_key', 'e.item_key != evidence.item_key'),
  'm695-impact-run-eq': (695, 'b.run_id == run_id', 'b.run_id != run_id'),
}
def plan(phase):
  return {
    'argv': ['cargo', 'test', '-p', 'durio-desktop', 'verification', '--', '--test-threads=4', '--color', 'never'],
    'parser': 'cargo', 'phase': phase,
    'inputs': ['apps/desktop/src-tauri/src', 'crates', 'packages/gateway/src', 'scripts/fake-upstream', 'Cargo.toml', 'Cargo.lock', 'pnpm-lock.yaml'],
    'expectedTests': tests, 'timeoutMs': 900000,
    'environment': 'macOS arm64；本机固定 Node/Pi；真实 Gateway、执行监督器与 Seatbelt；假上游与合成凭证；低负载手工变异（每次运行前记录 uptime）',
  }
def run(name, phase):
  d = out_dir / name
  pf = out_dir / f'{name}.plan.json'
  pf.write_text(json.dumps(plan(phase), ensure_ascii=False, indent=2) + '\n')
  load = subprocess.run(['uptime'], capture_output=True, text=True).stdout.strip()
  (out_dir / f'{name}.uptime.txt').write_text(load + '\n')
  r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'run', str(pf), str(d)], cwd=ROOT, capture_output=True, text=True)
  print(name, load, r.stdout.strip(), r.stderr.strip()[-300:], flush=True)
out_dir.mkdir(parents=True, exist_ok=True)
for arg in sys.argv[3:]:
  if arg == 'baseline':
    run('baseline', 'green'); continue
  line, old, new = MUTANTS[arg]
  original = SRC.read_bytes()
  lines = original.decode().split('\n')
  assert lines[line - 1].count(old) == 1, (arg, lines[line - 1])
  lines[line - 1] = lines[line - 1].replace(old, new)
  try:
    SRC.write_bytes('\n'.join(lines).encode())
    (out_dir / f'{arg}.diff.txt').write_text(subprocess.run(['git', 'diff', '--', str(SRC)], cwd=ROOT, capture_output=True, text=True).stdout)
    run(arg, 'mutant')
  finally:
    SRC.write_bytes(original)
    os.utime(SRC, None)
  assert SRC.read_bytes() == original
