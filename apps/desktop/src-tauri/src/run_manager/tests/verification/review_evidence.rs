//! 通过真实 Pi bash、用户调整与报告入口核对证据的适用范围。

use std::ffi::CString;
use std::os::unix::fs::{PermissionsExt, symlink};

use durio_protocol::app::{RegisterToolchain, ToolCheck, ToolKind, ToolProblem};
use durio_protocol::verification::{ConfirmRequirement, DecisionOutcome, TaskOutcome};

use super::*;

const ONE_SPACE: &str = r#"echo checked; test -f "a b""#;
const TWO_SPACES: &str = r#"echo checked; test -f "a  b""#;

async fn project() -> Fx {
    let mut fx = fx().await;
    fx.extra_cleanup = false;
    fx.put("package.json", NPM_PROJECT);
    fx.put("package-lock.json", "{}");
    fx
}

async fn close(mut fx: Fx) {
    fx.manager.close_supervisors();
    let gateway = fx.gateway.take().unwrap().shutdown().await;
    let supervisors = fx.manager.supervisor_completion().await;
    let upstream = fx.upstream.shutdown().await;
    assert!(gateway.problems().is_empty(), "{gateway:?}");
    assert!(supervisors.problems().is_empty(), "{supervisors:?}");
    upstream.expect("the owned fake upstream shut down normally");
}

fn adjust_test(
    fx: &Fx,
    run: &RunSummary,
    based_on: u32,
    necessity: Necessity,
    command: Option<&str>,
) {
    let outcome = fx
        .verification()
        .adjust(&AdjustPlan {
            task_id: run.task_id.clone(),
            based_on,
            item_key: "script:test".into(),
            necessity,
            command: command.map(str::to_owned),
            reason: "the user changed this test's acceptance condition".into(),
        })
        .unwrap();
    assert!(
        matches!(outcome, AdjustOutcome::Adjusted { .. }),
        "{outcome:?}"
    );
}

async fn quoted_check(fx: &Fx, method: &str) -> RunSummary {
    fx.put("a b", "only the one-space argument exists");
    let run = fx.start("durio-fake:verify-shell-spaces");
    adjust_test(fx, &run, 1, Necessity::Required, Some(method));
    fx.release_held().await;
    let detail = fx.finished(&run.id).await;
    let [call] = detail.tool_calls.as_slice() else {
        panic!("expected one actual bash call: {:?}", detail.tool_calls);
    };
    assert_eq!(call.command, ONE_SPACE);
    assert_eq!(
        call.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        },
        "{call:?}"
    );
    run
}

#[tokio::test]
async fn a_successful_pi_bash_call_with_different_quoted_spaces_is_not_required_evidence() {
    let fx = project().await;
    let run = quoted_check(&fx, TWO_SPACES).await;
    let checks = fx.checks(&run.task_id);
    let judged = fx.judged("script:test");
    close(fx).await;

    assert!(
        checks.is_empty() && judged.conclusion == Conclusion::Unverified,
        "the successful one-space command cannot satisfy the two-space method: {checks:?}; {judged:?}"
    );
}

#[tokio::test]
async fn changing_a_quoted_shell_argument_invalidates_the_previous_actual_check() {
    let fx = project().await;
    let run = quoted_check(&fx, ONE_SPACE).await;
    let historical = fx.checks(&run.task_id);
    let matched = fx.judged("script:test");
    adjust_test(&fx, &run, 2, Necessity::Required, Some(TWO_SPACES));
    let changed = fx.judged("script:test");
    let retained = fx.checks(&run.task_id);
    close(fx).await;

    assert_eq!(historical.len(), 1);
    assert_eq!(matched.conclusion, Conclusion::Passed, "{matched:?}");
    assert_eq!(
        matched.evidence.as_deref(),
        Some(historical[0].tool_call_id.as_str())
    );
    assert_eq!(
        changed.conclusion,
        Conclusion::Unverified,
        "changing the quoted shell argument must invalidate the prior result: {changed:?}"
    );
    assert!(
        changed
            .stale
            .iter()
            .any(|reason| reason.contains("检查方法已变")),
        "{changed:?}"
    );
    assert_eq!(retained, historical);
}

#[tokio::test]
async fn the_adjusted_method_preserves_a_shell_arguments_escaped_trailing_space() {
    let fx = project().await;
    fx.put("file ", "only the escaped trailing space exists");
    let command = r"echo checked; test -f file\ ";
    let run = fx.start("durio-fake:verify-escaped-trailing-space");
    adjust_test(&fx, &run, 1, Necessity::Required, Some(command));
    fx.release_held().await;
    let detail = fx.finished(&run.id).await;
    let view = fx.verification().view(&fx.workspace_id).unwrap().unwrap();
    close(fx).await;

    let [call] = detail.tool_calls.as_slice() else {
        panic!("{:?}", detail.tool_calls)
    };
    assert_eq!(call.command, command);
    assert_eq!(
        call.state,
        ToolCallState::Exited {
            exit_code: 0,
            signal: None
        }
    );
    let test = view
        .plan
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.key == "script:test")
        .unwrap();
    assert_eq!(
        test.command.as_deref(),
        Some(command),
        "the adjusted method must preserve the executed shell argument"
    );
    assert_eq!(view.latest[0].result.conclusion, Conclusion::Passed);
}

#[tokio::test]
async fn a_supplementary_skip_stays_historical_when_the_same_check_becomes_required() {
    let fx = project().await;
    fx.put(
        "durio-check.sh",
        "printf '%s\\n' 'TAP version 13' 'ok 1 - runs' 'ok 2 - optional # SKIP' '1..2' '# tests 2' '# pass 1' '# skipped 1'\n",
    );
    let run = fx.start("durio-fake:verify-held");
    adjust_test(
        &fx,
        &run,
        1,
        Necessity::Supplementary,
        Some("sh durio-check.sh"),
    );
    fx.release_held().await;
    fx.finished(&run.id).await;
    let historical = fx.checks(&run.task_id);
    let supplementary = fx.judged("script:test");
    adjust_test(&fx, &run, 2, Necessity::Required, None);
    let required = fx.judged("script:test");
    let retained = fx.checks(&run.task_id);
    close(fx).await;

    let [check] = historical.as_slice() else {
        panic!("{historical:?}")
    };
    assert_eq!(check.necessity, Necessity::Supplementary);
    assert!(
        matches!(&check.result.outcome, CheckOutcome::Passed { counts: Some(counts) } if counts.skipped == 1),
        "{check:?}"
    );
    assert_eq!(supplementary.conclusion, Conclusion::Passed);
    assert_eq!(required.necessity, Necessity::Required);
    assert_eq!(
        required.conclusion,
        Conclusion::Unverified,
        "a skip counted in a supplementary result cannot pass the newly required check: {required:?}"
    );
    assert!(
        required.basis.contains("跳过") || required.stale.iter().any(|r| r.contains("跳过")),
        "{required:?}"
    );
    assert_eq!(retained, historical);
}

fn confirm(fx: &Fx, run: &RunSummary) {
    let result = fx
        .verification()
        .confirm_requirement(&ConfirmRequirement {
            task_id: run.task_id.clone(),
            based_on: fx.report().plan_version,
            item_key: "requirement".into(),
            note: "verified the synthetic task's requirement".into(),
        })
        .unwrap();
    assert_eq!(result, DecisionOutcome::Recorded);
}

fn task_result(fx: &Fx) -> TaskOutcome {
    let results = fx.verification().task_results(&fx.workspace_id).unwrap();
    let [task] = results.tasks.as_slice() else {
        panic!("{results:?}")
    };
    task.outcome
}

#[tokio::test]
async fn replaced_and_reregistered_tools_cannot_keep_a_historical_pass_in_reports_or_results() {
    let fx = project().await;
    let run = fx.start("durio-fake:verify-npm");
    fx.finished(&run.id).await;
    confirm(&fx, &run);
    let historical = fx.checks(&run.task_id);
    let matching = (fx.report(), task_result(&fx));
    let toolchain = &fx.manager.toolchain;
    let mut selection: Vec<_> = toolchain
        .view()
        .unwrap()
        .tools
        .into_iter()
        .map(|t| t.registered)
        .collect();
    let npm = selection
        .iter_mut()
        .find(|tool| tool.kind == ToolKind::Npm)
        .unwrap();
    let npm_command = npm.command.clone();
    let path = std::path::Path::new(&npm.real_path);
    let replacement = path.with_extension("replacement");
    let marker = fx.tools.path().join("replacement-ran");
    std::fs::write(
        &replacement,
        format!("#!/bin/sh\nprintf ran > '{}'\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&replacement, path).unwrap();

    let unavailable = toolchain.view().unwrap();
    let replaced = (fx.report(), task_result(&fx));
    *npm = toolchain
        .candidate_for_test(ToolKind::Npm, std::path::Path::new(&npm_command))
        .unwrap();
    let registered = toolchain.register(&selection);
    let reregistered = (fx.report(), task_result(&fx));
    let retained = fx.checks(&run.task_id);
    let ran_replacement = marker.exists();
    close(fx).await;

    assert!(
        !ran_replacement,
        "reading reports must never execute a replacement tool"
    );
    assert_eq!(historical.len(), 1);
    assert_eq!(historical[0].result.conclusion, Conclusion::Passed);
    assert_eq!(matching.0.conclusion, Conclusion::Passed, "{matching:?}");
    assert_eq!(matching.1, TaskOutcome::Passed);
    assert!(unavailable.execution.is_none());
    assert!(unavailable.tools.iter().any(|tool| tool.check
        == (ToolCheck::Problem {
            problem: ToolProblem::Replaced
        })));
    assert!(
        matches!(registered, RegisterToolchain::Registered { .. }),
        "{registered:?}"
    );
    for (report, result) in [replaced, reregistered] {
        assert_eq!(
            (report.conclusion, result),
            (Conclusion::Unverified, TaskOutcome::Unverified),
            "the original command's toolchain changed: {report:?}"
        );
        let check = report
            .items
            .iter()
            .find(|item| item.item_key == "script:test")
            .unwrap();
        assert!(
            check.stale.iter().any(|reason| reason.contains("工具链")),
            "{check:?}"
        );
    }
    assert_eq!(retained, historical);
}

#[tokio::test]
async fn verification_manifests_never_take_versions_or_ignore_rules_from_external_links() {
    let fx = project().await;
    let outside = tempfile::tempdir().unwrap();
    let external = outside.path().join("payload");
    std::fs::write(&external, "external-ignores-must-not-hide.js\n").unwrap();
    std::fs::create_dir(outside.path().join("info")).unwrap();
    std::fs::write(
        outside.path().join("info/exclude"),
        "external-git-must-not-hide.js\n",
    )
    .unwrap();
    symlink(&external, fx.workspace.join("linked.js")).unwrap();
    symlink(&external, fx.workspace.join(".gitignore")).unwrap();
    symlink(outside.path(), fx.workspace.join(".git")).unwrap();
    fx.put(
        "external-ignores-must-not-hide.js",
        "export const ignored = false;",
    );
    fx.put(
        "external-git-must-not-hide.js",
        "export const excluded = false;",
    );
    fx.put("durio-check.sh", PASSING_TAP);

    let run = fx.checked_run("durio-fake:verify-held").await;
    let [evidence] = fx.checks(&run.task_id).try_into().unwrap();
    let readable = [
        fx.tested(&evidence, "external-ignores-must-not-hide.js"),
        fx.tested(&evidence, "external-git-must-not-hide.js"),
    ];
    let external_versions = [
        fx.tested(&evidence, "linked.js"),
        fx.tested(&evidence, ".gitignore"),
    ];
    let judged = fx.judged("script:test");
    close(fx).await;

    assert_eq!(
        evidence.execution,
        CheckExecution::Exited {
            exit_code: 0,
            signal: None
        }
    );
    assert!(
        external_versions.iter().all(Option::is_none) && readable.iter().all(Option::is_some),
        "external link bytes became versions or ignore rules: {external_versions:?}; {readable:?}"
    );
    for path in ["linked.js", ".gitignore"] {
        assert!(
            evidence.inputs.unreadable.iter().any(|p| p.contains(path)),
            "{evidence:?}"
        );
    }
    assert_eq!(judged.conclusion, Conclusion::Unverified, "{judged:?}");
}

#[tokio::test]
async fn confirmation_cannot_establish_coverage_over_an_oversize_file_or_fifo() {
    let fx = project().await;
    let run = fx.start("durio-fake:reply-only");
    fx.finished(&run.id).await;
    // A finite sparse regular file and a private unopened FIFO. Neither is passed to a shell tool.
    let big = std::fs::File::create(fx.workspace.join("large.bin")).unwrap();
    big.set_len(crate::baseline::MAX_FILE_BYTES + 1).unwrap();
    let fifo = fx.workspace.join("fixture.fifo");
    let fifo = CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    confirm(&fx, &run);
    let requirement = fx.judged("requirement");
    close(fx).await;

    assert_eq!(
        requirement.conclusion,
        Conclusion::Unverified,
        "a confirmation cannot cover unreadable inputs: {requirement:?}"
    );
    for path in ["fixture.fifo", "large.bin"] {
        assert!(
            requirement.stale.iter().any(|r| r.contains(path)),
            "{requirement:?}"
        );
    }
}
