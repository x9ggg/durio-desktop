"""Static ledger projection and source-name/socket-hash verification; no test process."""
from pathlib import Path
import hashlib
import json

W = Path.cwd()
A = W / '.scratch/durio-macos-v1/deliveries/p1-coordinator/mutator-sweep-1'
O = A / 'checks/context-turn3-a4e'
P = A / 'checks/ordinary-turn-pilot-65935'
WORKER = W / 'target/mutation-workers/context-turn-a4e'
rows = json.loads((O / 'remaining43-ledger.json').read_text())['rows']
groups = [
    {
        'id': '60-context', 'tickets': ['60'], 'functions': ['prior_turn', 'context_content'],
        'candidate_existing_tests': ['run_manager::tests::turns::follow_up_turns_keep_the_task_and_carry_instructions_history_and_frozen_attachments'],
        'existing_evidence': 'Current source contains two finite ordinary turns, prior reply and snapshot read/missing/corrupt observations. Ordinary4 proved the shared runtime/home/no-tools shutdown design at its own FQN.',
        'missing_evidence': 'context3 fixture is prepared/applied; no typecheck, fresh baseline or mutant evidence.',
        'reusable_inputs_and_limits': 'Reuse ordinary synthetic text/workspace files, byte-identical no-tools helper, exact private root and Node/Pi. New body/argv needs its own baseline.',
        'state': 'SELECTED_PREPARED_3',
    },
    {
        'id': '56-event-fault', 'tickets': ['56'], 'functions': ['event_fault'],
        'candidate_existing_tests': [
            'run_manager::tests::replay::when_an_event_cannot_be_recorded_no_command_or_model_request_depends_on_it',
            'run_manager::tests::replay::after_an_event_cannot_be_recorded_the_running_command_still_ends_and_the_run_winds_down',
        ],
        'existing_evidence': 'Source tests inject a real core-store event-recording fault. Old delivery/checkpoint preserved; no valid current measurements for these2.',
        'missing_evidence': 'Need a point-specific finite real fault source, live/ended branch observations and ToolCall-aware shutdown proof. Second source test includes command/gate lifetime.',
        'reusable_inputs_and_limits': 'Only fixed runtime, synthetic areas and owned Child policy reuse. Ordinary text does not reach tool event fault. No whole-module baseline reuse.',
        'state': 'READ_ONLY_2',
    },
    {
        'id': '55-57-auth', 'tickets': ['55', '57'],
        'functions': ['answer_approval', 'authorize_tool', 'approve_access', 'ask_user', 'await_decision', 'decision', 'execution_basis'],
        'candidate_existing_tests': [
            'run_manager::tests::approvals::an_out_of_scope_command_waits_for_an_approval_showing_what_it_needs_and_runs_once_approved',
            'run_manager::tests::approvals::a_denied_request_never_runs_and_a_late_approval_does_not_apply',
            'run_manager::tests::approvals::an_approval_not_answered_in_time_expires_and_its_command_never_runs',
            'run_manager::tests::a_toolchain_that_stops_matching_after_the_run_began_keeps_its_command_from_running',
        ],
        'existing_evidence': 'Approval/toolchain source tests and earlier delivery RED/GREEN/manual mutations exist at their recorded identities; checkpoint retains these13 as unmeasured.',
        'missing_evidence': 'Need each finite approval/timer/toolchain scope, reached branch/diagnostic, settled approvals/ToolCalls and owned shutdown. Explicit-kill stale-run test excluded.',
        'reusable_inputs_and_limits': 'Runtime/synthetic areas/production Child ownership reuse. Approval responses, resource identities, gates and ToolCall-aware proof need independent review.',
        'state': 'READ_ONLY_13',
    },
    {
        'id': '61-tool-output', 'tickets': ['61'], 'functions': ['receive_tool', 'owns_output'],
        'candidate_existing_tests': [
            'run_manager::tests::files::pi_builds_and_changes_a_small_project_through_the_host_and_goes_on_from_each_real_result',
            'run_manager::tests::the_read_seam_hands_out_only_a_recorded_output_of_that_call_while_the_run_may_read',
        ],
        'existing_evidence': 'Current real Pi tool cycle/output-reference test sources; no valid measurement for remaining8.',
        'missing_evidence': 'Need duplicate/overlap, file-vs-command flags and wrong/missing/unrecorded output through finite real ToolCalls. No-tools gate cannot be reused unchanged.',
        'reusable_inputs_and_limits': 'Runtime/home reuse; tool scenario, grants, output IDs and synthetic resources must freeze separately. Consumer event injection cannot substitute for real producer path.',
        'state': 'READ_ONLY_8',
    },
    {
        'id': '61-file-pause', 'tickets': ['61'],
        'functions': ['track_file_call', 'buffer_gate', 'remember_read', 'hand_back', 'end_waiting_file_calls', 'until_result_may_go'],
        'candidate_existing_tests': [
            'run_manager::tests::files::pi_builds_and_changes_a_small_project_through_the_host_and_goes_on_from_each_real_result',
            'run_manager::tests::files::an_edit_whose_file_changed_after_its_read_is_not_written_and_pi_hears_of_the_conflict',
            'run_manager::tests::files::a_write_over_an_unsaved_buffer_waits_for_the_users_choice_and_the_file_shows_busy_meanwhile',
            'run_manager::tests::files::a_pause_during_a_read_keeps_its_recorded_result_back_until_resumed',
        ],
        'existing_evidence': 'Real file/dirty-buffer/approval/pause/result-recording source tests exist. Completed memory take_step/Busy10 is valid evidence for different functions/scopes.',
        'missing_evidence': 'Need finite FIFO/held-response release per point, late-write/retry invariants, settled ToolCalls and post-shutdown registry proof. Whole files/pause and explicit-child-kill rebuild test excluded.',
        'reusable_inputs_and_limits': 'Only fixed runtime/home reuse. File/FIFO/gate/pause stimuli need a separate fixture audit and exact baseline; ordinary4/memory10 do not cover them.',
        'state': 'READ_ONLY_16',
    },
    {
        'id': '55-home', 'tickets': ['55'], 'functions': ['probe'],
        'candidate_existing_tests': ['supervisor::tests::the_self_check_passes_through_the_real_boundary_and_leaves_nothing_behind'],
        'existing_evidence': 'Probe body/token unchanged. Synthetic home setter and normal finite self_check startup were audited; set_nonblocking(false) can block listener.accept.',
        'missing_evidence': 'No runnable plan selected. Synthetic home solves the privacy boundary, not blocking accept. Any future run needs independent bounded-process design; no native/default-area test now.',
        'reusable_inputs_and_limits': 'Only getpwuid string query and synthetic account root permitted. No real home canonicalize/list/credentials. Ordinary startup proof does not cover probe mutant.',
        'state': 'READ_ONLY_HOME_1',
    },
]
for group in groups:
    chosen = [r for r in rows if r['form'] in group['functions'] and r['ticket'] in group['tickets']]
    group['point_count'] = len(chosen)
    group['ticket_counts'] = {t: sum(r['ticket'] == t for r in chosen) for t in group['tickets']}
    group['ledger_ids'] = [r['ledger_id'] for r in chosen]
    group['runtime_authorized'] = False
    for test in group['candidate_existing_tests']:
        name = test.rsplit('::', 1)[-1]
        assert any('fn ' + name + '(' in p.read_text() for p in (W / 'apps/desktop/src-tauri/src').rglob('*.rs')), test
    group['test_names_validated_in_current_source'] = True
assert sum(g['point_count'] for g in groups) == 43
(O / 'group-plan.json').write_text(json.dumps({
    'source_pin': 'a4e346d4a4062e3635d6c511b0fdb0d4bd70158e', 'remaining_fx': 42, 'home': 1, 'groups': groups,
    'candidate_test_limit': 'Exact current source candidates, not an executable queue or proof of per-point killing. Only context3 has an applied isolated fixture and exact execution plan.',
}, ensure_ascii=False, indent=2) + '\n')
proof = json.loads((O / 'socket-lengths.json').read_text())
applicability = []
for old, expected in proof['sources_sha256'].items():
    prefix = str(W / 'target/mutation-workers/ordinary-turn-65935') + '/'
    path = WORKER / old[len(prefix):] if old.startswith(prefix) else Path(old)
    actual = hashlib.sha256(path.read_bytes()).hexdigest()
    assert actual == expected, str(path)
    applicability.append({'previous_proof_source': old, 'prepared_source': str(path), 'sha256': actual, 'identical': True})
(O / 'socket-source-applicability.json').write_text(json.dumps({
    'method': 'Unchanged socket/tempfile source proof reused through exact byte hashes; no socket bind or test process',
    'private_root': '/private/tmp/d15-key84e7j', 'sources': applicability,
    'worst_utf8_bytes': {'supervisor.sock': 74, 'gateway.sock': 71}, 'strict_limit': 104,
}, ensure_ascii=False, indent=2) + '\n')
print(json.dumps({'groups': [(g['id'], g['point_count']) for g in groups], 'candidate_test_names_confirmed': sum(len(g['candidate_existing_tests']) for g in groups), 'socket_source_hashes': len(applicability), 'rust_tests_started': 0}, ensure_ascii=False))
