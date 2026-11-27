# 票 131 变异：逐个施加、运行同一计划、比较、用 git checkout 还原。用法：python3 -I mutate.py host|ui
import json, subprocess, sys, pathlib
root = pathlib.Path(__file__).resolve().parents[3]
C = root / '.scratch/checks/131'
H = 'apps/desktop/src-tauri/src/'
host = [
 ('h1-scan-skipped', H+'trace_export.rs', 'if redactor.redact_bytes(&bytes) != bytes {', 'if false && redactor.redact_bytes(&bytes) != bytes {', ['unwrap_err']),
 ('h2-cleared-not-stripped', H+'trace_export.rs', '    if content_cleared {', '    if false && content_cleared {', ['left == right']),
 ('h3-no-read-transaction', H+'store/export.rs', 'conn.execute_batch("BEGIN")?;', '', ['the request begun later is not included']),
 ('h4-first-version-not-backfilling', H+'trace_export.rs', 'return true; // 首版可填补历史缺口。', 'return false;', ['≠']),
 ('h5-partial-usage-priced', H+'trace_export.rs', 'Some(_) => ["", "", "", "不计价"].map(str::to_owned),', 'Some(_) => cost_columns(cost),', ['left == right']),
 ('h6-staging-left-behind', H+'trace_export.rs', 'let _ = std::fs::remove_dir_all(&staging);', '', ['no partial directory is left']),
 ('h7-data-area-not-denied', H+'supervisor.rs', '[self.area.root(), credentials.as_path()]', '[credentials.as_path(), credentials.as_path()]', ['REFUSED missing']),
]
ui = [
 ('u1-gaps-not-shown', 'apps/desktop/src/traceExportView.ts', "gaps === 0 ? ''", "true ? ''", ['strictly equal']),
 ('u2-cancel-reported-as-done', 'apps/desktop/src/traceExportView.ts', "result === null ? { kind: 'cancelled' }", "false ? { kind: 'cancelled' }", ['']),
]
kind = sys.argv[1]
for name, file, old, new, needles in (host if kind == 'host' else ui):
    path = root / file
    text = path.read_text()
    assert text.count(old) == 1, (name, old)
    path.write_text(text.replace(old, new))
    try:
        out = C / f'mutant-{name}'
        cmd = ['pnpm', '--silent', 'check:evidence', 'run', str(C / f'mutant-{kind}-plan.json'), str(out)]
        if kind == 'host':
            cmd = ['scripts/agent-checks/heavy.sh'] + cmd
        subprocess.run(cmd, cwd=root)
    finally:
        subprocess.run(['git', 'checkout', '--', file], cwd=root, check=True)
    comp = {'baseline': f'.scratch/checks/131/baseline-{kind}/receipt.json', 'mutant': f'.scratch/checks/131/mutant-{name}/receipt.json',
            'changedInputs': [file], 'failureContains': [n for n in needles if n]}
    (C / f'compare-{name}.json').write_text(json.dumps(comp, ensure_ascii=False, indent=2))
    r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'compare', str(C / f'compare-{name}.json'), str(C / f'report-{name}.json')], cwd=root, capture_output=True, text=True)
    print(name, r.stdout.strip()[-200:], flush=True)
