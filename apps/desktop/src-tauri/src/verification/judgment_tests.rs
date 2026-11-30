//! 票 68：证据适用性、完成判断与修复停点的纯函数（合成证据与清单，不运行任何命令）。

use std::collections::BTreeMap;

use durio_protocol::app::FileVersion;
use durio_protocol::verification::{
    CheckEnvironment, CheckEvidence, CheckExecution, CheckKind, CheckOutcome, CheckResult,
    Conclusion, InputManifest, LocatedProblem, Necessity, PlanItem, PlanOrigin, PlanSource,
    RepairBudget, RepairGrant, RepairStopKind, ReportFormat, TestCounts, VerificationPlan,
};

use super::judge::confirmation_stale;
use super::repair::DEFAULT as REPAIR_DEFAULT;
use super::*;

const TOOLS: [&str; 1] = ["Node /tools/bin/node → /tools/node/bin/node"];
const MINUTE: i64 = 60_000;

fn version(text: &str) -> FileVersion {
    crate::editor::version(text.as_bytes())
}

fn files(entries: &[(&str, &str)]) -> Manifest {
    Manifest {
        files: entries
            .iter()
            .map(|(path, text)| ((*path).to_owned(), version(text)))
            .collect::<BTreeMap<_, _>>(),
        unreadable: Vec::new(),
    }
}

const PROJECT: [(&str, &str); 5] = [
    ("package.json", "{\"scripts\":{\"test\":\"node --test\"}}"),
    ("pnpm-lock.yaml", "lockfileVersion: '9.0'"),
    ("src/a.js", "export const a = 1;"),
    ("test/a.test.js", "test('a')"),
    ("README.md", "# todo"),
];

fn project() -> Manifest {
    files(&PROJECT)
}

/// `project()` 中 `path` 改为 `text`（`text` 为 None 时删除）。
fn with(path: &str, text: Option<&str>) -> Manifest {
    let mut m = project();
    match text {
        Some(text) => m.files.insert(path.to_owned(), version(text)),
        None => m.files.remove(path),
    };
    m
}

fn test_item(command: &str) -> PlanItem {
    PlanItem {
        key: "script:test".into(),
        kind: CheckKind::Test,
        command: Some(command.into()),
        necessity: Necessity::Required,
        reason: "package.json 的 test 脚本：默认必需".into(),
        sources: vec![],
        adjustment: None,
    }
}

fn requirement(inputs: &[&str]) -> PlanItem {
    PlanItem {
        key: "requirement".into(),
        kind: CheckKind::Requirement,
        command: None,
        necessity: Necessity::Required,
        reason: "原始需求符合度".into(),
        sources: inputs
            .iter()
            .enumerate()
            .map(|(i, text)| PlanSource {
                label: format!("Turn {} 输入", i + 1),
                path: None,
                line: None,
                version: None,
                excerpt: (*text).into(),
            })
            .collect(),
        adjustment: None,
    }
}

fn passed() -> CheckOutcome {
    CheckOutcome::Passed {
        counts: Some(TestCounts {
            format: ReportFormat::Tap,
            passed: 2,
            failed: 0,
            skipped: 0,
            total: 2,
        }),
    }
}

fn failed() -> CheckOutcome {
    CheckOutcome::AssertionFailed {
        detail: "1 个用例失败".into(),
    }
}

/// 一份证据：条目、命令、分类（结论按分类）、开始与结束时刻、可定位问题数。
fn evidence(
    key: &str,
    command: &str,
    outcome: CheckOutcome,
    at: i64,
    problems: usize,
) -> CheckEvidence {
    let conclusion = super::outcome::conclusion(&outcome, &[]);
    CheckEvidence {
        tool_call_id: format!("call-{key}-{at}"),
        run_id: "run-1".into(),
        workspace_id: None,
        workspace_label: None,
        workspace_removed: None,
        plan_version: 1,
        item_key: key.into(),
        necessity: Necessity::Required,
        command: command.into(),
        cwd: "/ws".into(),
        environment: CheckEnvironment {
            variables: vec![("PATH".into(), "/tools/bin".into())],
            tools: TOOLS.iter().map(|t| (*t).to_owned()).collect(),
        },
        inputs: InputManifest {
            blob_id: "blob".into(),
            files: 5,
            unreadable: vec![],
        },
        unsaved: vec![],
        execution: CheckExecution::Exited {
            exit_code: i32::from(conclusion != Conclusion::Passed),
            signal: None,
        },
        output_blob: None,
        started_at: at,
        ended_at: at + 1,
        result: CheckResult {
            outcome,
            conclusion,
            changed_during: vec![],
            created_during: vec![],
            problems: (0..problems)
                .map(|line| LocatedProblem {
                    path: "src/a.js".into(),
                    line: line as u32 + 1,
                    column: None,
                    message: String::new(),
                })
                .collect(),
        },
    }
}

fn tools() -> Vec<String> {
    TOOLS.iter().map(|t| (*t).to_owned()).collect()
}

fn has(reasons: &[String], parts: &[&str]) -> bool {
    reasons
        .iter()
        .any(|r| parts.iter().all(|part| r.contains(part)))
}

// —— 证据适用性 ——

#[test]
fn evidence_is_reused_while_its_inputs_method_and_toolchain_match_and_documents_do_not_count() {
    let item = test_item("pnpm run test");
    let evidence = evidence("script:test", "pnpm run test", passed(), 10, 0);
    let tools = tools();
    let tested = project();
    let mut readme = with("README.md", Some("# todo, now with notes"));
    readme
        .files
        .insert("docs/notes.md".into(), version("notes"));
    for (what, now) in [("unchanged", project()), ("only documents", readme)] {
        let current = Current {
            workspace_id: None,
            workspace_label: None,
            manifest: &now,
            tools: Ok(&tools),
            restored: &[("README.md".into(), 20)],
        };
        assert_eq!(
            stale(&item, &evidence, Some(&tested), &current),
            Vec::<String>::new(),
            "{what}: the evidence still applies"
        );
    }
}

/// 68「计划命令（归一空白比较）」：只差引号外空白的证据仍适用；引号内空白不同则方法已变。
#[test]
fn evidence_whose_command_differs_only_in_unquoted_whitespace_still_applies() {
    let tested = project();
    let tools = tools();
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &tested,
        tools: Ok(&tools),
        restored: &[],
    };
    let item = test_item(r#"pnpm run test -- "a b""#);
    let spaced = evidence(
        "script:test",
        " pnpm  run\ttest -- \"a b\"\n",
        passed(),
        10,
        0,
    );
    assert_eq!(
        stale(&item, &spaced, Some(&tested), &current),
        Vec::<String>::new()
    );
    let quoted = evidence("script:test", r#"pnpm run test -- "a  b""#, passed(), 10, 0);
    let reasons = stale(&item, &quoted, Some(&tested), &current);
    assert!(
        reasons.iter().any(|r| r.contains("检查方法已变")),
        "{reasons:?}"
    );
}

#[test]
fn file_dependency_config_method_toolchain_and_restore_changes_each_make_the_evidence_stale() {
    let item = test_item("pnpm run test");
    let evidence = evidence("script:test", "pnpm run test", passed(), 10, 0);
    let tested = project();
    let other_tools = vec!["Node /tools/bin/node → /tools/node-23/bin/node".to_owned()];
    let mut unreadable = project();
    unreadable.files.remove("src/a.js");
    unreadable.unreadable.push("src/a.js".into());
    let mut created = project();
    created
        .files
        .insert("src/b.js".into(), version("export const b = 2;"));
    let restored = [("src/a.js".to_owned(), 11)];
    // (说明, 条目, 被测清单, 此刻清单, 工具链, 恢复, 原因中应有的词)。
    type Case<'a> = (
        &'a str,
        PlanItem,
        Option<&'a Manifest>,
        Manifest,
        &'a [String],
        &'a [(String, i64)],
        &'a [&'a str],
    );
    let tools = tools();
    let cases: Vec<Case> = vec![
        (
            "file",
            item.clone(),
            Some(&tested),
            with("src/a.js", Some("export const a = 2;")),
            &tools,
            &[],
            &["相关输入已变", "src/a.js"],
        ),
        (
            "deleted",
            item.clone(),
            Some(&tested),
            with("test/a.test.js", None),
            &tools,
            &[],
            &["相关输入已变", "test/a.test.js"],
        ),
        (
            "created",
            item.clone(),
            Some(&tested),
            created,
            &tools,
            &[],
            &["相关输入已变", "src/b.js"],
        ),
        (
            "dependency",
            item.clone(),
            Some(&tested),
            with("pnpm-lock.yaml", Some("lockfileVersion: '9.1'")),
            &tools,
            &[],
            &["依赖", "pnpm-lock.yaml"],
        ),
        (
            "config",
            item.clone(),
            Some(&tested),
            with("package.json", Some("{}")),
            &tools,
            &[],
            &["配置", "package.json"],
        ),
        (
            "unreadable now",
            item.clone(),
            Some(&tested),
            unreadable,
            &tools,
            &[],
            &["读不到", "src/a.js"],
        ),
        (
            "manifest lost",
            item.clone(),
            None,
            project(),
            &tools,
            &[],
            &["被测输入清单读不到"],
        ),
        (
            "method",
            test_item("pnpm exec vitest run"),
            Some(&tested),
            project(),
            &tools,
            &[],
            &["检查方法已变", "pnpm exec vitest run"],
        ),
        (
            "toolchain",
            item.clone(),
            Some(&tested),
            project(),
            &other_tools,
            &[],
            &["工具链已变"],
        ),
        (
            "restore",
            item.clone(),
            Some(&tested),
            project(),
            &tools,
            &restored,
            &["恢复", "src/a.js"],
        ),
    ];
    for (what, item, tested, now, tools, restored, words) in cases {
        let current = Current {
            workspace_id: None,
            workspace_label: None,
            manifest: &now,
            tools: Ok(tools),
            restored,
        };
        let reasons = stale(&item, &evidence, tested, &current);
        assert!(has(&reasons, words), "{what}: {reasons:?}");
    }
    let now = project();
    for (what, at) in [("before", 9), ("as it started", 10)] {
        let restored = [("src/a.js".to_owned(), at)];
        let current = Current {
            workspace_id: None,
            workspace_label: None,
            manifest: &now,
            tools: Ok(&tools),
            restored: &restored,
        };
        assert!(
            stale(&item, &evidence, Some(&tested), &current).is_empty(),
            "a restore {what} the check is what the check tested"
        );
    }
}

#[test]
fn changed_inputs_are_named_by_kind_and_long_lists_are_cut_short() {
    let item = test_item("pnpm run test");
    let evidence = evidence("script:test", "pnpm run test", passed(), 10, 0);
    let tested = project();
    let tools = tools();
    let reason = |now: Manifest| {
        let current = Current {
            workspace_id: None,
            workspace_label: None,
            manifest: &now,
            tools: Ok(&tools),
            restored: &[],
        };
        stale(&item, &evidence, Some(&tested), &current)
    };
    assert_eq!(
        reason(with("pnpm-lock.yaml", Some("lockfileVersion: '9.1'"))),
        ["相关输入已变：依赖 pnpm-lock.yaml"]
    );
    assert_eq!(
        reason(with("package.json", Some("{}"))),
        ["相关输入已变：配置 package.json"]
    );
    let mut mixed = with("src/a.js", Some("export const a = 2;"));
    mixed.files.insert("tsconfig.json".into(), version("{}"));
    mixed
        .files
        .insert("vite.config.ts".into(), version("export default {}"));
    assert_eq!(
        reason(mixed),
        ["相关输入已变：配置 tsconfig.json、vite.config.ts；文件 src/a.js"]
    );
    let many = |n: usize| {
        let mut m = project();
        for i in 0..n {
            m.files.insert(format!("src/n{i}.js"), version("x"));
        }
        m
    };
    assert_eq!(
        reason(many(5)),
        ["相关输入已变：文件 src/n0.js、src/n1.js、src/n2.js、src/n3.js、src/n4.js"]
    );
    assert_eq!(
        reason(many(6)),
        ["相关输入已变：文件 src/n0.js、src/n1.js、src/n2.js、src/n3.js、src/n4.js 等 6 项"]
    );
}

#[test]
fn a_requirement_confirmation_goes_stale_when_any_file_the_requirement_or_a_restore_changes() {
    let confirmation = Confirmation {
        id: "c1".into(),
        item: requirement(&["Build a todo app"]),
        note: "tried it in the browser".into(),
        tested: Some(project()),
        confirmed_at: 10,
    };
    let tools = tools();
    let same = requirement(&["Build a todo app"]);
    let now = project();
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &now,
        tools: Ok(&tools),
        restored: &[],
    };
    assert!(confirmation_stale(&same, &confirmation, &current).is_empty());
    assert!(has(
        &confirmation_stale(
            &requirement(&["Build a todo app", "Also sort by date"]),
            &confirmation,
            &current
        ),
        &["需求已变"]
    ));
    let docs = with("README.md", Some("# todo v2"));
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &docs,
        tools: Ok(&tools),
        restored: &[],
    };
    assert!(
        has(
            &confirmation_stale(&same, &confirmation, &current),
            &["README.md"]
        ),
        "the user judged the whole delivery, documents included"
    );
    let restored = [("src/a.js".to_owned(), 11)];
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &now,
        tools: Ok(&tools),
        restored: &restored,
    };
    assert!(has(
        &confirmation_stale(&same, &confirmation, &current),
        &["恢复", "src/a.js"]
    ));
}

/// 票 130（裁定第 5 条）：确认时与此刻的需求来源都换成了占位，两者相同也无法核实，确认不再适用。
#[test]
fn a_requirement_confirmation_whose_source_input_was_erased_cannot_be_verified() {
    let erased = requirement(&[crate::store::ERASED_INPUT, "Also sort by date"]);
    let confirmation = Confirmation {
        id: "c1".into(),
        item: erased.clone(),
        note: "tried it in the browser".into(),
        tested: Some(project()),
        confirmed_at: 10,
    };
    let tools = tools();
    let now = project();
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &now,
        tools: Ok(&tools),
        restored: &[],
    };
    assert!(has(
        &confirmation_stale(&erased, &confirmation, &current),
        &["彻底清除", "无法核实"]
    ));
}

// —— 完成判断 ——

fn plan(items: Vec<PlanItem>) -> VerificationPlan {
    VerificationPlan {
        plan_id: "p".into(),
        task_id: "t".into(),
        version: 3,
        origin: PlanOrigin::Discovered {
            turn_id: Some("turn".into()),
        },
        created_at: 1,
        items,
    }
}

fn judged<'a>(
    report: &'a durio_protocol::verification::VerifyReport,
    key: &str,
) -> &'a durio_protocol::verification::ItemJudgment {
    report
        .items
        .iter()
        .find(|i| i.item_key == key)
        .unwrap_or_else(|| panic!("no {key} in {report:#?}"))
}

#[test]
fn the_report_passes_only_when_every_required_item_has_applicable_passing_evidence() {
    let mut lint = test_item("pnpm run lint");
    lint.key = "script:lint".into();
    lint.kind = CheckKind::Lint;
    lint.necessity = Necessity::Supplementary;
    let mut e2e = test_item("pnpm run e2e");
    e2e.key = "script:e2e".into();
    e2e.necessity = Necessity::Excluded;
    let mut build = test_item("pnpm run build");
    build.key = "script:build".into();
    build.kind = CheckKind::Build;
    build.command = None;
    build.reason = "package.json 没有 build 脚本".into();
    build.necessity = Necessity::Supplementary;
    let plan = plan(vec![
        requirement(&["Build a todo app"]),
        test_item("pnpm run test"),
        lint,
        e2e,
        build,
    ]);
    let tools = tools();
    let now = project();
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &now,
        tools: Ok(&tools),
        restored: &[],
    };
    let confirmed = Confirmation {
        id: "c1".into(),
        item: requirement(&["Build a todo app"]),
        note: "tried it".into(),
        tested: Some(project()),
        confirmed_at: 30,
    };
    let checks = |outcome: CheckOutcome| {
        vec![
            (
                evidence("script:test", "pnpm run test", failed(), 10, 1),
                Some(project()),
            ),
            (
                evidence("script:test", "pnpm run test", outcome, 20, 0),
                Some(project()),
            ),
            (
                evidence("script:lint", "pnpm run lint", failed(), 21, 2),
                Some(project()),
            ),
        ]
    };

    let all = report(
        &plan,
        &checks(passed()),
        std::slice::from_ref(&confirmed),
        &current,
        vec![],
        99,
    );
    assert_eq!(all.plan_version, 3);
    assert_eq!(all.judged_at, 99);
    assert_eq!(all.conclusion, Conclusion::Passed, "{all:#?}");
    assert!(all.gaps.is_empty());
    let test = judged(&all, "script:test");
    assert_eq!(
        (test.conclusion, test.evidence.as_deref()),
        (Conclusion::Passed, Some("call-script:test-20")),
        "the latest evidence is the one that counts"
    );
    assert!(test.basis.contains("仍适用"), "{test:?}");
    let lint = judged(&all, "script:lint");
    assert_eq!(
        (lint.necessity, lint.conclusion),
        (Necessity::Supplementary, Conclusion::Failed),
        "a failing supplementary check is shown, it does not block"
    );
    assert!(
        all.items.iter().all(|i| i.item_key != "script:e2e"),
        "excluded items are not judged"
    );
    let build = judged(&all, "script:build");
    assert_eq!(build.conclusion, Conclusion::Unverified);
    assert!(build.basis.contains("没有 build 脚本"), "{build:?}");
    assert_eq!(judged(&all, "requirement").evidence.as_deref(), Some("c1"));

    let unconfirmed = report(&plan, &checks(passed()), &[], &current, vec![], 99);
    assert_eq!(unconfirmed.conclusion, Conclusion::Unverified);
    assert_eq!(unconfirmed.gaps, ["requirement"]);
    assert!(
        judged(&unconfirmed, "requirement")
            .basis
            .contains("用户验收"),
        "exit 0 and passing tests do not cover the requirement"
    );

    for (what, outcome, expected) in [
        ("assertion", failed(), Conclusion::Failed),
        (
            "zero tests",
            CheckOutcome::ZeroTests { detail: "0".into() },
            Conclusion::Unverified,
        ),
        (
            "required skip",
            CheckOutcome::RequiredSkip { skipped: 1 },
            Conclusion::Unverified,
        ),
        (
            "infrastructure",
            CheckOutcome::InfrastructureFailed {
                detail: "127".into(),
            },
            Conclusion::Unverified,
        ),
        (
            "missing output",
            CheckOutcome::MissingOutput {
                detail: "none".into(),
            },
            Conclusion::Unverified,
        ),
    ] {
        let r = report(
            &plan,
            &checks(outcome),
            std::slice::from_ref(&confirmed),
            &current,
            vec![],
            99,
        );
        assert_eq!(r.conclusion, expected, "{what}");
        assert_eq!(r.gaps, ["script:test"], "{what}");
    }

    let changed = with("src/a.js", Some("export const a = 2;"));
    let later = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &changed,
        tools: Ok(&tools),
        restored: &[],
    };
    let stale_pass = report(
        &plan,
        &checks(passed()),
        std::slice::from_ref(&confirmed),
        &later,
        vec!["src/a.js".into()],
        99,
    );
    assert_eq!(
        stale_pass.conclusion,
        Conclusion::Unverified,
        "{stale_pass:#?}"
    );
    assert_eq!(stale_pass.gaps, ["requirement", "script:test"]);
    let test = judged(&stale_pass, "script:test");
    assert_eq!(test.evidence, None);
    assert!(
        test.basis.contains("已不适用") && has(&test.stale, &["src/a.js"]),
        "{test:?}"
    );
    assert_eq!(stale_pass.unsaved, ["src/a.js"]);

    let none = report(&plan, &[], &[], &current, vec![], 99);
    assert!(judged(&none, "script:test").basis.contains("尚未检查"));
    assert_eq!(none.conclusion, Conclusion::Unverified);
}

// —— 修复 ——

fn grant(at: i64) -> RepairGrant {
    RepairGrant {
        reason: "keep going".into(),
        added: REPAIR_GRANT,
        granted_at: at,
    }
}

fn budget(rounds: u32, minutes: u32, model_requests: u32) -> RepairBudget {
    RepairBudget {
        rounds,
        minutes,
        model_requests,
    }
}

/// 测试先失败（3 个问题），之后的复验依次有 `problems` 个问题（0 为通过）；每份证据相隔 1 分钟。
fn rechecks(problems: &[usize]) -> Vec<CheckEvidence> {
    std::iter::once(3)
        .chain(problems.iter().copied())
        .enumerate()
        .map(|(i, n)| {
            let outcome = if n == 0 { passed() } else { failed() };
            evidence(
                "script:test",
                "pnpm run test",
                outcome,
                i as i64 * MINUTE,
                n,
            )
        })
        .collect()
}

#[test]
fn repair_starts_at_the_first_unpassed_evidence_and_counts_rechecks_of_unpassed_items() {
    let mut checks = vec![evidence("script:lint", "pnpm run lint", passed(), 0, 0)];
    assert_eq!(started(&checks), None);
    let idle = state(&checks, &[], 0, MINUTE);
    assert_eq!((idle.started_at, idle.stop.clone()), (None, None));
    assert_eq!(idle.limit, REPAIR_DEFAULT);
    assert_eq!(
        idle.used,
        budget(0, 0, 0),
        "nothing used before repair starts"
    );

    checks.extend(rechecks(&[2]));
    checks.push(evidence(
        "script:lint",
        "pnpm run lint",
        passed(),
        5 * MINUTE,
        0,
    ));
    checks.push(evidence(
        "script:build",
        "pnpm run build",
        failed(),
        6 * MINUTE,
        1,
    ));
    assert_eq!(started(&checks), Some(1), "the first failure ended at 1 ms");
    let s = state(&checks, &[], 4, 10 * MINUTE);
    assert_eq!(
        s.used,
        budget(1, 9, 4),
        "one recheck of a failing item; a passing item and a first check are not rounds"
    );
    assert_eq!(s.stalled, 0, "3 → 2 problems is progress");
    assert_eq!(s.stop, None);
}

#[test]
fn rounds_deadline_and_model_requests_stop_rechecks_and_a_grant_raises_the_limit_without_resetting_use()
 {
    let three = rechecks(&[2, 1, 1]);
    let s = state(&three, &[], 0, 4 * MINUTE);
    assert_eq!(s.used.rounds, 3);
    let stop = s.stop.expect("3 of 3 rounds used");
    assert_eq!(stop.kind, RepairStopKind::Rounds);
    assert!(
        stop.reason.contains("3／3") && stop.next.contains("延长"),
        "{stop:?}"
    );

    let extended = state(&three, &[grant(5 * MINUTE)], 0, 6 * MINUTE);
    assert_eq!(extended.limit, budget(6, 60, 40));
    assert_eq!(
        extended.used.rounds, 3,
        "the grant does not reset what was used"
    );
    assert_eq!(extended.stop, None);
    assert_eq!(extended.grants.len(), 1);

    let one = rechecks(&[2]);
    let late = state(&one, &[], 0, 31 * MINUTE);
    assert_eq!(late.stop.map(|s| s.kind), Some(RepairStopKind::Deadline));
    let at_deadline = state(&one, &[], 0, 1 + 30 * MINUTE);
    assert_eq!(
        at_deadline.stop.map(|s| s.kind),
        Some(RepairStopKind::Deadline),
        "30 of 30 minutes used"
    );
    let skewed = state(&one, &[], 0, -MINUTE);
    assert_eq!(
        (skewed.used.minutes, skewed.stop),
        (0, None),
        "a clock that went back counts no time"
    );
    let busy = state(&one, &[], 20, 2 * MINUTE);
    assert_eq!(
        busy.stop.map(|s| s.kind),
        Some(RepairStopKind::ModelRequests)
    );
    assert_eq!(state(&one, &[], 19, 2 * MINUTE).stop, None);
}

#[test]
fn two_rechecks_without_fewer_failures_stop_for_no_progress_until_the_user_extends() {
    let stuck = rechecks(&[3, 4]);
    let s = state(&stuck, &[], 0, 3 * MINUTE);
    assert_eq!(s.stalled, 2);
    let stop = s.stop.expect("no progress");
    assert_eq!(stop.kind, RepairStopKind::NoProgress);
    assert!(stop.reason.contains("没有减少"), "{stop:?}");

    let once = state(&rechecks(&[2, 2]), &[], 0, 3 * MINUTE);
    assert_eq!(
        (once.stalled, once.stop),
        (1, None),
        "one round without progress"
    );

    let after_grant = state(&stuck, &[grant(90_000)], 0, 3 * MINUTE);
    assert_eq!(after_grant.stalled, 1, "only rounds after the grant count");
    assert_eq!(after_grant.stop, None);
    let same_moment = state(&stuck, &[grant(2 * MINUTE + 1)], 0, 3 * MINUTE);
    assert_eq!(
        same_moment.stalled, 0,
        "a round that ended as the grant was made is before it"
    );

    let fixed = state(&rechecks(&[1, 0]), &[], 0, 3 * MINUTE);
    assert_eq!(fixed.stalled, 0, "3 → 1 → passed is progress each time");
    let mut unlocated = rechecks(&[1, 1]);
    unlocated[2].result.problems.clear();
    let s = state(&unlocated, &[], 0, 3 * MINUTE);
    assert_eq!(
        s.stalled, 1,
        "a failure without located problems still counts as one"
    );
}

#[test]
fn a_check_is_not_rerun_on_unchanged_inputs_after_a_known_result_or_while_its_last_outcome_is_unknown()
 {
    let quiet = state(&[], &[], 0, 0);
    let failing = evidence("script:test", "pnpm run test", failed(), 10, 1);
    let held_same = held(Some(&failing), &[], &quiet).expect("same inputs");
    assert!(held_same.contains("相同的被测输入"), "{held_same}");
    assert_eq!(
        held(Some(&failing), &["相关输入已变：src/a.js".into()], &quiet),
        None,
        "changed inputs make the recheck worth running"
    );
    let mut flaky = failing.clone();
    flaky.result.changed_during = vec!["src/a.js".into()];
    assert_eq!(
        held(Some(&flaky), &[], &quiet),
        None,
        "the covered version was uncertain"
    );
    let infra = evidence(
        "script:test",
        "pnpm run test",
        CheckOutcome::InfrastructureFailed {
            detail: "ENOTFOUND".into(),
        },
        10,
        0,
    );
    assert_eq!(
        held(Some(&infra), &[], &quiet),
        None,
        "the environment may have recovered"
    );
    let pass = evidence("script:test", "pnpm run test", passed(), 10, 0);
    assert_eq!(held(Some(&pass), &[], &quiet), None);
    assert_eq!(held(None, &[], &quiet), None);

    let mut unknown = infra.clone();
    unknown.execution = CheckExecution::Unknown {
        detail: "supervisor lost".into(),
    };
    let held_unknown = held(Some(&unknown), &["相关输入已变".into()], &quiet).expect("unknown");
    assert!(held_unknown.contains("结局未知"), "{held_unknown}");
    let same_moment = state(&[], &[grant(unknown.ended_at)], 0, 30);
    assert!(
        held(Some(&unknown), &["相关输入已变".into()], &same_moment).is_some(),
        "a grant made as it ended is not a continuation after it"
    );
    let continued = state(&[], &[grant(20)], 0, 30);
    assert_eq!(
        held(Some(&unknown), &["相关输入已变".into()], &continued),
        None,
        "the user's explicit continuation after it"
    );

    let stopped = state(&rechecks(&[3, 4]), &[], 0, 3 * MINUTE);
    let recheck = evidence("script:test", "pnpm run test", failed(), 10, 1);
    let held_stop = held(Some(&recheck), &["相关输入已变".into()], &stopped).expect("stopped");
    assert!(
        held_stop.contains("没有减少") && held_stop.contains("下一步"),
        "{held_stop}"
    );
    assert_eq!(
        held(Some(&pass), &["相关输入已变".into()], &stopped),
        None,
        "a passing item is not a recheck"
    );
}

/// 评审修复 P-1（票 129）：需求来源的输入内容已清理，两边都是同一句占位也不能认定确认仍适用。
#[test]
fn a_requirement_confirmation_whose_source_input_was_cleaned_cannot_be_verified() {
    let cleaned = requirement(&[crate::store::CLEARED_INPUT, "Also sort by date"]);
    let confirmation = Confirmation {
        id: "c1".into(),
        item: cleaned.clone(),
        note: "tried it in the browser".into(),
        tested: Some(project()),
        confirmed_at: 10,
    };
    let tools = tools();
    let now = project();
    let current = Current {
        workspace_id: None,
        workspace_label: None,
        manifest: &now,
        tools: Ok(&tools),
        restored: &[],
    };
    assert!(has(
        &confirmation_stale(&cleaned, &confirmation, &current),
        &["内容已清理", "无法核实"]
    ));
}
