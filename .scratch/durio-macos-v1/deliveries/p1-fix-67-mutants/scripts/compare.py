# 用法：python3 compare.py RUN_DIR id=failureText ...  为每个变异写 <id>.compare.json 并运行 check:evidence compare
import json, subprocess, sys, pathlib
ROOT = pathlib.Path('/Users/nineofour/.codex/worktrees/durio-p1-fix-67-mutants/Durio-desktop')
run_dir = ROOT / sys.argv[1]
for arg in sys.argv[2:]:
  mid, text = arg.split('=', 1)
  cfg = {
    'baseline': str((run_dir / 'baseline' / 'receipt.json').relative_to(ROOT)),
    'mutant': str((run_dir / mid / 'receipt.json').relative_to(ROOT)),
    'changedInputs': ['apps/desktop/src-tauri/src/verification.rs'],
    'failureContains': [text],
  }
  cf = run_dir / f'{mid}.compare.json'
  cf.write_text(json.dumps(cfg, ensure_ascii=False, indent=2) + '\n')
  r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'compare', str(cf), str(run_dir / f'{mid}.report.json')], cwd=ROOT, capture_output=True, text=True)
  rep = json.loads((run_dir / f'{mid}.report.json').read_text())
  print(mid, rep['verdict'], rep['reason'], rep['killedBy'], r.stderr.strip())
