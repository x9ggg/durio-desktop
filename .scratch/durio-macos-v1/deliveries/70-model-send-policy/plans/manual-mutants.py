# 票 70 手工变异复核：基线（green）后逐个施加变异、运行同一检查（mutant）、比较，再按备份恢复并 touch。
import json, os, shutil, subprocess, sys, time
W = '/Users/nineofour/.codex/worktrees/durio-p1-t70/Durio-desktop'
C = W + '/.scratch/durio-macos-v1/deliveries/70-model-send-policy/checks/manual-mutants'
S = 'apps/desktop/src-tauri/src/'
tests = [
    'relay::tests::the_wait_before_a_retry_keeps_to_the_jitter_the_count_and_the_deadline',
    'store::runs::tests::a_retry_is_the_next_attempt_of_the_same_model_request',
    'store::model_settings::tests::service_changes_are_kept_in_order_and_the_latest_is_the_state',
    'run_manager::tests::model_policy::disabling_the_service_refuses_the_next_send_of_a_running_run_and_any_new_run',
    'relay::tests::a_rotated_credential_is_used_by_the_next_send_of_the_same_run',
]
MUTANTS = [
    ('relay-106-minus-plus', S + 'relay.rs', 'self.backoff.len() - 1)]', 'self.backoff.len() + 1)]', ['index out of bounds']),
    ('relay-106-one-zero', S + 'relay.rs', 'self.backoff.len() - 1)]', 'self.backoff.len() - 0)]', ['index out of bounds']),
    ('runs-764-get0', S + 'store/runs.rs', 'i64, String, String, String)> {\n    Ok((r.get(0)?, r.get(1)?,', 'i64, String, String, String)> {\n    Ok((r.get(1)?, r.get(1)?,', ['assertion']),
    ('settings-73-ne-eq', S + 'store/model_settings.rs', '        if next != state {', '        if next == state {', ['assertion']),
    ('run-manager-757-eq-ne', S + 'run_manager.rs', '.filter(|(_, run)| run.service_id == Some(changed.service_id))', '.filter(|(_, run)| run.service_id != Some(changed.service_id))', ['assertion']),
    ('redact-84-eq-ne', S + 'redact.rs', 'if !known.secrets.iter().any(|s| s == secret) {', 'if !known.secrets.iter().any(|s| s != secret) {', ['rotated']),
]
plan = {
    'argv': ['cargo', 'test', '-p', 'durio-desktop', '--', '--color', 'never', '--exact'] + tests,
    'parser': 'cargo', 'phase': 'green',
    'inputs': ['apps/desktop/src-tauri/src', 'crates', 'packages/gateway/src', 'scripts/fake-upstream', 'Cargo.toml', 'Cargo.lock'],
    'expectedTests': tests, 'timeoutMs': 900000,
    'environment': 'macOS arm64；本机 Rust stable、钉住的 Node/Pi；假上游与凭证库替身（合成凭证）',
}
def run(plan_obj, out):
    p = C + '/plan-' + os.path.basename(out) + '.json'
    json.dump(plan_obj, open(p, 'w'), ensure_ascii=False, indent=2)
    with open(out + '.uptime.txt', 'w') as f:
        f.write(subprocess.run(['uptime'], capture_output=True, text=True).stdout)
    r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'run', p, out], cwd=W, capture_output=True, text=True)
    print(os.path.basename(out), r.stdout.strip(), flush=True)
# 第二段（续跑）：基线与前两个变异已在第一段完成；首段在第三个变异的唯一性断言处停止（未施加）。
for name, path, old, new, contains in MUTANTS[2:]:
    full = W + '/' + path
    src = open(full).read()
    assert src.count(old) == 1, name
    shutil.copy(full, C + '/' + name + '.orig')
    open(full, 'w').write(src.replace(old, new))
    try:
        run(dict(plan, phase='mutant'), C + '/' + name)
    finally:
        shutil.copy(C + '/' + name + '.orig', full)
        os.utime(full, None)
        os.remove(C + '/' + name + '.orig')
    cmp = {'baseline': C + '/baseline/receipt.json', 'mutant': C + '/' + name + '/receipt.json', 'changedInputs': [path], 'failureContains': contains}
    cp = C + '/compare-' + name + '.json'
    json.dump(cmp, open(cp, 'w'), ensure_ascii=False, indent=2)
    r = subprocess.run(['pnpm', '--silent', 'check:evidence', 'compare', cp, C + '/compare-' + name + '.report.json'], cwd=W, capture_output=True, text=True)
    print(name, r.stdout.strip()[-300:], flush=True)
