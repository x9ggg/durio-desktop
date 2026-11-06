import collections
import hashlib
import json
from pathlib import Path
import subprocess


ROOT = Path.cwd()
OUT = Path(__file__).resolve().parent
BASE = ROOT / '.scratch/durio-macos-v1/deliveries/59-revoke-and-stop-tree'
REMAINING = BASE / 'remaining-2026-11-06'
INITIAL = json.loads((OUT / 'initial-audit.json').read_text())


def sha(data):
    return hashlib.sha256(data).hexdigest()


def repository_path(path):
    path = str(path)
    return ROOT / ('.scratch/' + path.split('/.scratch/', 1)[1]) if '/.scratch/' in path else ROOT / path


def receipt(path):
    data = json.loads(path.read_text())
    artifacts = {name: sha((path.parent / name).read_bytes()) == expected for name, expected in data['artifacts'].items()}
    return data, {'path': str(path.relative_to(ROOT)), 'sha256': sha(path.read_bytes()), 'verdict': data['verdict'], 'artifacts': artifacts}


def comparison(path):
    report = json.loads(path.read_text())
    records = {}
    inputs = {}
    for kind in ['baseline', 'mutant']:
        reference = report[kind]
        records[kind], inputs[kind] = receipt(repository_path(reference['file']))
        inputs[kind]['referenceHashMatches'] = inputs[kind]['sha256'] == reference['sha256']
    tests = report.get('killedBy', [])
    stdout = repository_path(report['mutant']['file']).with_name('stdout.txt').read_text()
    return {
        'path': str(path.relative_to(ROOT)),
        'sha256': sha(path.read_bytes()),
        'verdict': report['verdict'],
        'actualChanges': report.get('actualChanges'),
        'killedBy': tests,
        'testStatusMatches': all(records['baseline']['tests'].get(test) == 'passed' and records['mutant']['tests'].get(test) == 'failed' for test in tests),
        'diagnosticsInRawStdout': all(text in stdout for text in report.get('failureContains', [])),
        'receipts': inputs,
    }


classified = json.loads((REMAINING / 'checks/classified-points.json').read_text())
attributed = json.loads((ROOT / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/checks/attrib-65f557c6.json').read_text())
historical = json.loads((ROOT / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1/summary/resume-1/audit.json').read_text())['rows']
original59 = collections.Counter((file, site['line'], site['mutation']) for file, value in attributed.items() for site in value['sites'] if site['ticket'] == '59')
remaining59 = collections.Counter((site['file'], site['old_line'], site['mutation']) for site in classified if site['ticket'] == '59')
historical59 = collections.Counter((site['file'], site['line'], site['desc']) for site in historical if site['ticket'] == '59')
attribution_complete = original59 == remaining59 + historical59

reports = [comparison(REMAINING / row['report']) for row in classified]
repair_names = ['manual-grace-boundary-r2', 'manual-kill-boundary', 'manual-old-group-or', 'manual-old-group-and', 'manual-eintr', 'manual-relay-final-check', 'manual-kill-fact', 'manual-owned-group-proof', 'manual-supervisor-wait', 'manual-supervisor-recheck']
repair = [comparison(BASE / 'repair-2026-11-06/checks' / (name + '.report.json')) for name in repair_names]
gateway = [comparison(BASE / 'gateway-exit-fix-2026-11-06/checks' / row['report']) for row in json.loads((BASE / 'gateway-exit-fix-2026-11-06/checks/mutation-review-final.json').read_text())]
guard = comparison(REMAINING / 'checks/manual-missing-exit-guard.report.json')
indexed = []
for row in json.loads((REMAINING / 'checks/run-index.json').read_text()):
    data, checked = receipt(REMAINING / row['path'])
    checked['indexHashMatches'] = checked['sha256'] == row['sha256']
    indexed.append(checked)

preservation = {'count': len(INITIAL['original59Files']), 'changed': [row['path'] for row in INITIAL['original59Files'] if sha((ROOT / row['path']).read_bytes()) != row['sha256']]}


def git_bytes(ref, path):
    return subprocess.check_output(['git', 'show', f'{ref}:{path}'])


ticket_files = ['apps/desktop/src-tauri/src/supervisor.rs', 'apps/desktop/src-tauri/src/run_manager/tests/stop.rs', 'apps/desktop/src-tauri/src/run_manager/tests/stop/bounded.rs']
integration_files = ['apps/desktop/src-tauri/src/run_manager.rs', 'apps/desktop/src-tauri/src/gateway.rs', 'apps/desktop/src-tauri/src/review.rs', 'apps/desktop/src-tauri/src/restore.rs', 'apps/desktop/src-tauri/src/restore/tests.rs', 'apps/desktop/src-tauri/src/store.rs', 'apps/desktop/src-tauri/src/run_manager/tests/recovery.rs', '.scratch/durio-macos-v1/README.md', '.scratch/durio-macos-v1/SYNC.md']
source_bindings = {
    'ticket': {path: (ROOT / path).read_bytes() == git_bytes(INITIAL['ticket'], path) for path in ticket_files},
    'integration': {path: (ROOT / path).read_bytes() == git_bytes(INITIAL['integration'], path) for path in integration_files},
    'repairFinal': {path: (ROOT / path).read_bytes() == git_bytes('8187b0ac', path) for path in ['crates/platform/src/group.rs', 'crates/platform/src/lib.rs', 'crates/platform/src/macos.rs', 'crates/supervisor/src/main.rs', 'apps/desktop/src-tauri/src/relay.rs']},
}
source = (ROOT / 'apps/desktop/src-tauri/src/store.rs').read_text()
migrations = source.split('const MIGRATIONS: &[&str] = &[', 1)[1].split('];', 1)[0].split('\", \"')
migration_binding = {'count': len(migrations), 'ticket75': next(i + 1 for i, sql in enumerate(migrations) if '票 75' in sql), 'ticket72': next(i + 1 for i, sql in enumerate(migrations) if '票 72' in sql)}
source = (ROOT / 'apps/desktop/src-tauri/src/run_manager.rs').read_text()
source_key = source.split('fn source_key(', 1)[1].split('\n}', 1)[0]
rule_equivalence = 'AccessSource::Rule { rule_id, .. } => format!("规则 {rule_id}")' in source_key
timer_stdout = (REMAINING / 'checks/r2-mutant-59-rm-1781-14/stdout.txt').read_text()
timer = {'backgroundUnderflow': 'overflow when subtracting durations' in timer_stdout, 'mainObservableAssertion': 'the safety net must close a supervisor that never answers the stop' in timer_stdout, 'extraComparisonVerdict': json.loads((REMAINING / 'checks/r2-timer-visible.report.json').read_text())['verdict']}

result = {
    'preservation': preservation,
    'attribution': {'original59': sum(original59.values()), 'historicalMeasured39': sum(historical59.values()), 'remaining59': sum(remaining59.values()), 'exactMultisetComplete': attribution_complete, 'classification': dict(collections.Counter(row['ticket'] + ':' + row['verdict'] for row in classified))},
    'remainingReports': reports, 'repair10': repair, 'gateway9': gateway, 'missingExitGuard': guard, 'indexedReceipts': indexed,
    'sourceBindings': source_bindings, 'migrations': migration_binding, 'ruleVersionEquivalence': rule_equivalence, 'timerComparison': timer,
    'applicability': '当前三份票源码与原候选逐字节相同；集成只增加63 Restore测试接缝与边界覆盖。RM生产逻辑、59全部被测行、72持久Pending gate、Gateway WNOWAIT和平台收束均保留。旧r2的bounded测试后来只提取sleep配置并新增无批次通知用例；r3/r4补杀对应独立失效方式。历史32个原始失败标签不扩称为32份canonical，旧4S/timeout/两个编译INVALID按后续真实证据单独处置；10+9手工比较与本轮25点相互补充。实际OS/Seatbelt入口由本次定向与正常hook验证，有限协议夹具不能单独替代。',
}
all_reports = reports + repair + gateway + [guard]
ok = attribution_complete and not preservation['changed'] and all(all(rows.values()) for rows in source_bindings.values())
ok &= result['attribution']['classification'] == {'59:KILLED': 22, '59:INVALID': 2, '59:SURVIVED': 1, '58:KILLED': 2}
ok &= migration_binding == {'count': 34, 'ticket75': 33, 'ticket72': 34} and rule_equivalence
ok &= all(row['referenceHashMatches'] and all(row['artifacts'].values()) for report in all_reports for row in report['receipts'].values())
ok &= all(row['indexHashMatches'] and all(row['artifacts'].values()) for row in indexed)
ok &= all(report['testStatusMatches'] and (report['verdict'] != 'KILLED' or report['diagnosticsInRawStdout']) for report in all_reports)
ok &= all(report['receipts']['mutant']['verdict'] == ('COMPILE_ERROR' if report['verdict'] == 'INVALID' else 'PASS') for report in reports if report['verdict'] != 'KILLED')
ok &= all(report['verdict'] == row['verdict'] for report, row in zip(reports, classified))
ok &= all(report['verdict'] == 'KILLED' for report in repair + gateway + [guard])
ok &= timer == {'backgroundUnderflow': True, 'mainObservableAssertion': True, 'extraComparisonVerdict': 'INVALID'}
result['pass'] = bool(ok)
(OUT / 'reuse-audit.json').write_text(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'pass': bool(ok), 'preserved': preservation, 'attribution': result['attribution'], 'reports': len(all_reports), 'indexedReceipts': len(indexed), 'migrations': migration_binding}, ensure_ascii=False))
raise SystemExit(0 if ok else 1)
