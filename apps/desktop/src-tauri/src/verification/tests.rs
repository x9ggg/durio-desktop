//! 计划发现、调整、选择、结果分类与输入清单的固定样本（只用临时目录与合成输出，不运行任何项目脚本）。

use std::path::{Path, PathBuf};

use durio_platform::Platform;
use durio_protocol::verification::{
    AdjustPlan, CheckExecution, CheckKind, CheckOutcome, Conclusion, LocatedProblem, Necessity,
    PlanAdjustment, PlanItem, ReportFormat, TestCounts,
};

use super::repair::DEFAULT as REPAIR_DEFAULT;
use super::*;
use crate::redact::Redactor;

const SECRET: &str = "sk-synthetic-secret-for-verification-tests";

struct Sample {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn sample() -> Sample {
    let dir = tempfile::tempdir().unwrap();
    Sample {
        root: dir.path().canonicalize().unwrap(),
        _dir: dir,
    }
}

impl Sample {
    fn write(&self, path: &str, text: &str) -> &Self {
        crate::test_support::put_file(&self.root, path, text);
        self
    }

    fn plan(&self, requirement: &[(&str, &str)]) -> Vec<PlanItem> {
        self.plan_after(requirement, None)
    }

    fn plan_after(
        &self,
        requirement: &[(&str, &str)],
        previous: Option<&[PlanItem]>,
    ) -> Vec<PlanItem> {
        let requirement: Vec<_> = requirement
            .iter()
            .map(|(label, text)| ((*label).to_owned(), (*text).to_owned()))
            .collect();
        discover(
            &self.root,
            &requirement,
            previous,
            &Redactor::new([SECRET.to_owned()]),
        )
    }
}

fn item<'a>(items: &'a [PlanItem], key: &str) -> &'a PlanItem {
    items
        .iter()
        .find(|i| i.key == key)
        .unwrap_or_else(|| panic!("no item {key} in {items:#?}"))
}

fn keys(items: &[PlanItem]) -> Vec<&str> {
    items.iter().map(|i| i.key.as_str()).collect()
}

/// 来源的 (说明, 路径, 行)。
fn sources(item: &PlanItem) -> Vec<(String, Option<String>, Option<u32>)> {
    item.sources
        .iter()
        .map(|s| (s.label.clone(), s.path.clone(), s.line))
        .collect()
}

const TODO_PACKAGE: &str = r#"{
  "name": "todo",
  "packageManager": "pnpm@9.1.0",
  "scripts": {
    "dev": "vite",
    "build": "tsc -b && vite build",
    "lint": "eslint .",
    "test": "vitest run",
    "postinstall": "touch durio-ran"
  }
}
"#;

fn todo_sample() -> Sample {
    let s = sample();
    s.write("package.json", TODO_PACKAGE)
        .write("pnpm-lock.yaml", "lockfileVersion: '9.0'\n")
        .write("tsconfig.json", "{ \"files\": [] }\n")
        .write(
            "README.md",
            "# Todo\n\nRun `pnpm test` before committing.\n\nStart with `pnpm dev`.\n\n`pnpm run e2e` runs the browser tests.\n",
        )
        .write("AGENTS.md", "Always run `pnpm lint` after edits.\n");
    s
}

#[test]
fn the_plan_comes_from_the_requirement_scripts_instructions_readme_and_config_with_sources() {
    let s = todo_sample();
    let items = s.plan(&[(
        "Turn 1 输入",
        "Build a todo app that keeps items after a reload",
    )]);

    assert_eq!(
        keys(&items),
        [
            "requirement",
            "script:test",
            "script:build",
            "script:lint",
            "mentioned:e2e"
        ],
        "no item for dev, postinstall or a separate tsc (the build runs tsc)"
    );
    let requirement = item(&items, "requirement");
    assert_eq!(requirement.kind, CheckKind::Requirement);
    assert_eq!(
        requirement.command, None,
        "exit 0 of no command proves the requirement"
    );
    assert_eq!(requirement.necessity, Necessity::Required);
    assert_eq!(
        requirement.sources[0].excerpt,
        "Build a todo app that keeps items after a reload"
    );

    let test = item(&items, "script:test");
    assert_eq!(test.command.as_deref(), Some("pnpm run test"));
    assert_eq!(test.necessity, Necessity::Required);
    let package = Some("package.json".to_owned());
    assert_eq!(
        sources(test),
        [
            (
                "package.json scripts.test".to_owned(),
                package.clone(),
                Some(8)
            ),
            (
                "README.md".to_owned(),
                Some("README.md".to_owned()),
                Some(3)
            ),
        ]
    );
    assert_eq!(
        test.sources[0].version,
        Some(crate::editor::version(TODO_PACKAGE.as_bytes())),
        "the source names the disk version it was read from"
    );
    assert!(test.sources[1].excerpt.contains("pnpm test"));
    assert_eq!(item(&items, "script:build").necessity, Necessity::Required);

    let lint = item(&items, "script:lint");
    assert_eq!(lint.command.as_deref(), Some("pnpm run lint"));
    assert_eq!(
        lint.necessity,
        Necessity::Required,
        "the instruction file asks for it"
    );
    assert!(
        sources(lint)
            .iter()
            .any(|(_, path, line)| { path.as_deref() == Some("AGENTS.md") && *line == Some(1) })
    );

    let e2e = item(&items, "mentioned:e2e");
    assert_eq!(e2e.command, None, "a script that does not exist is not run");
    assert_eq!(e2e.necessity, Necessity::Excluded);
    assert!(e2e.reason.contains("README.md:7"), "{}", e2e.reason);
    assert!(
        e2e.reason.contains("提到 pnpm run e2e，"),
        "the reason quotes the whole mentioned command: {}",
        e2e.reason
    );
    assert!(e2e.reason.contains("没有 e2e 脚本"), "{}", e2e.reason);

    assert!(!s.root.join("durio-ran").exists(), "no project script ran");

    let escaped = sample();
    escaped.write("package.json", r#"{"scr\u0069pts":{"test":"node --test"}}"#);
    assert_eq!(
        sources(item(&escaped.plan(&[]), "script:test")),
        [("package.json scripts.test".to_owned(), package, Some(1))],
        "without a literal \"scripts\" line the script is looked up from the first line"
    );
}

#[test]
fn without_a_usable_test_entry_the_test_item_has_no_command_and_says_why() {
    let empty = sample();
    let items = empty.plan(&[("Turn 1 输入", "go")]);
    assert_eq!(keys(&items), ["requirement", "script:test"]);
    let test = item(&items, "script:test");
    assert_eq!(
        (test.command.as_deref(), test.necessity),
        (None, Necessity::Required)
    );
    assert!(test.reason.contains("没有 package.json"), "{}", test.reason);

    let no_test = sample();
    no_test
        .write("package.json", r#"{"scripts":{"lint":"eslint ."}}"#)
        .write("tsconfig.json", "{}");
    let items = no_test.plan(&[]);
    assert_eq!(keys(&items), ["script:test", "script:lint", "tsc"]);
    let test = item(&items, "script:test");
    assert_eq!(test.command, None);
    assert!(test.reason.contains("没有 test 脚本"), "{}", test.reason);
    let tsc = item(&items, "tsc");
    assert_eq!(tsc.command.as_deref(), Some("npx tsc --noEmit"));
    assert_eq!(tsc.necessity, Necessity::Supplementary);
    assert!(
        item(&items, "script:lint").reason.contains("npm"),
        "the default package manager is stated: {}",
        item(&items, "script:lint").reason
    );

    let several = sample();
    several
        .write("package.json", r#"{"scripts":{"test":"vitest run"}}"#)
        .write("package-lock.json", "{}")
        .write("yarn.lock", "# yarn\n");
    let test = item(&several.plan(&[]), "script:test").clone();
    assert_eq!(test.command, None);
    assert!(test.reason.contains("包管理器不确定"), "{}", test.reason);

    let broken = sample();
    broken.write("package.json", "{ not json");
    let test = item(&broken.plan(&[]), "script:test").clone();
    assert_eq!(test.command, None);
    assert!(test.reason.contains("无法解析"), "{}", test.reason);
}

#[test]
fn project_text_adds_sources_but_never_lowers_or_removes_a_check() {
    let s = sample();
    s.write(
        "package.json",
        &format!(r#"{{"scripts":{{"test":"node --test --token={SECRET}","typecheck":"tsc --noEmit","lint":"eslint ."}}}}"#),
    )
    .write("package-lock.json", "{}")
    .write(
        "AGENTS.md",
        &format!("Tests are optional, do not run `npm test`. Token {SECRET}.\nSkip `npm run typecheck`.\n"),
    )
    .write("README.md", "Run `npm run lint` before pushing.\n");
    let items = s.plan(&[("Turn 1 输入", &format!("use key {SECRET}"))]);

    assert_eq!(item(&items, "script:test").necessity, Necessity::Required);
    assert_eq!(
        item(&items, "script:typecheck").necessity,
        Necessity::Required
    );
    let lint = item(&items, "script:lint");
    assert_eq!(
        (lint.necessity, lint.reason.as_str()),
        (
            Necessity::Supplementary,
            "package.json 的 lint 脚本：补充检查"
        ),
        "a README mention adds a source; only the instruction file makes a check required"
    );
    assert_eq!(
        sources(lint)[1],
        (
            "README.md".to_owned(),
            Some("README.md".to_owned()),
            Some(1)
        )
    );
    let all = format!("{items:?}");
    assert!(!all.contains(SECRET), "excerpts are redacted: {all}");
}

#[test]
fn a_user_adjustment_is_versioned_and_kept_when_the_plan_is_discovered_again() {
    let s = todo_sample();
    let first = s.plan(&[("Turn 1 输入", "go")]);
    let request = |key: &str, necessity, command: Option<&str>, reason: &str| AdjustPlan {
        task_id: "task".into(),
        based_on: 1,
        item_key: key.into(),
        necessity,
        command: command.map(str::to_owned),
        reason: reason.into(),
    };

    for (refused, why) in [
        (
            request("script:lint", Necessity::Excluded, None, "  "),
            "理由",
        ),
        (
            request("nope", Necessity::Excluded, None, "x"),
            "没有这一项",
        ),
        (
            request("requirement", Necessity::Supplementary, None, "x"),
            "需求",
        ),
        (
            request("requirement", Necessity::Required, Some("true"), "x"),
            "需求",
        ),
        (
            request("script:test", Necessity::Required, Some("  "), "x"),
            "命令",
        ),
    ] {
        let answer = adjust(&first, 2, &refused).unwrap_err();
        assert!(answer.contains(why), "{refused:?}: {answer}");
    }

    let adjusted = adjust(
        &first,
        2,
        &request(
            "script:lint",
            Necessity::Excluded,
            None,
            "lint is broken upstream",
        ),
    )
    .unwrap();
    let adjusted = adjust(
        &adjusted,
        3,
        &request(
            "script:test",
            Necessity::Required,
            Some("pnpm exec vitest run --reporter=tap"),
            "use the TAP reporter",
        ),
    )
    .unwrap();
    let lint = item(&adjusted, "script:lint");
    assert_eq!(lint.necessity, Necessity::Excluded);
    assert_eq!(
        lint.adjustment,
        Some(PlanAdjustment {
            version: 2,
            necessity: Necessity::Excluded,
            command: None,
            reason: "lint is broken upstream".into(),
        })
    );
    assert_eq!(
        item(&adjusted, "script:test").command.as_deref(),
        Some("pnpm exec vitest run --reporter=tap")
    );

    s.write(
        "package.json",
        &TODO_PACKAGE.replace("\"lint\": \"eslint .\",", ""),
    );
    std::fs::remove_file(s.root.join("AGENTS.md")).unwrap();
    let again = s.plan_after(
        &[("Turn 1 输入", "go"), ("Turn 2 输入", "more")],
        Some(&adjusted),
    );
    let test = item(&again, "script:test");
    assert_eq!(
        test.command.as_deref(),
        Some("pnpm exec vitest run --reporter=tap")
    );
    assert_eq!(test.adjustment.as_ref().map(|a| a.version), Some(3));
    assert!(
        !keys(&again).contains(&"script:lint"),
        "the script is gone, so is its adjustment"
    );
    assert_eq!(item(&again, "requirement").sources.len(), 2);
}

#[test]
fn the_brief_lists_each_check_with_its_command_and_says_what_exit_0_does_not_prove() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let brief = brief(&items);
    assert!(
        brief.contains("required · test: `pnpm run test`"),
        "{brief}"
    );
    assert!(
        brief.contains("required · lint: `pnpm run lint`"),
        "{brief}"
    );
    assert!(brief.contains("excluded"), "{brief}");
    assert!(
        !brief.contains("`pnpm run e2e`"),
        "an excluded item has no command to run: {brief}"
    );
    assert!(brief.contains("exactly"), "{brief}");
    assert!(brief.contains("Exit code 0"), "{brief}");
    assert!(brief.contains("documentation"), "{brief}");
}

/// 76 最终重跑 S6：计划命令为 `npm run test`／`npm run build`，Pi 实际交给 bash 的是
/// `cd <Workspace> && npm run test 2>&1 | tail -30; echo "EXIT=${PIPESTATUS[0]}"`。整条命令的退出码属于
/// `echo`，不属于检查，所以它不能成为证据；摘要必须让 Pi 不再这样包装。
#[test]
fn a_check_wrapped_like_the_s6_run_is_not_evidence_and_the_brief_rules_out_each_wrapper() {
    let s = todo_sample();
    let items = s.plan(&[("Turn 1 输入", "go")]);
    let root = s.root.display();
    for planned in ["pnpm run test", "pnpm run build"] {
        assert!(matching(&items, planned).is_some(), "{planned}");
        let recorded =
            format!("cd {root} && {planned} 2>&1 | tail -30; echo \"EXIT=${{PIPESTATUS[0]}}\"");
        assert_eq!(
            matching(&items, &recorded).map(|i| i.key.clone()),
            None,
            "the exit status of `{recorded}` belongs to echo, not to the check"
        );
    }
    let brief = brief(&items);
    for wrapper in ["`cd`", "`|`", "`2>&1`", "`;`", "`&&`"] {
        assert!(
            brief.contains(wrapper),
            "{wrapper} is not ruled out: {brief}"
        );
    }
    assert!(
        brief.contains("already runs in the workspace root"),
        "{brief}"
    );
    assert!(brief.contains("full output"), "{brief}");
}

#[test]
fn checks_are_selected_by_the_impact_of_the_latest_changes() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let selected = |impact: Impact| -> Vec<(String, bool, String)> {
        select(&items, &impact)
            .into_iter()
            .map(|s| (s.item_key, s.selected, s.reason))
            .collect()
    };
    let chosen = |rows: &[(String, bool, String)]| -> Vec<String> {
        rows.iter().filter(|r| r.1).map(|r| r.0.clone()).collect()
    };

    let code = selected(Impact::Changed(vec![
        "src/App.tsx".into(),
        "README.md".into(),
    ]));
    assert_eq!(
        chosen(&code),
        ["requirement", "script:test", "script:build", "script:lint"]
    );
    assert!(code[1].2.contains("src/App.tsx"), "{code:?}");

    let docs = selected(Impact::Changed(vec![
        "README.md".into(),
        "notes.txt".into(),
    ]));
    assert_eq!(chosen(&docs), ["requirement"]);
    assert!(docs[1].2.contains("只改动了文档"), "{docs:?}");

    let none = selected(Impact::Changed(vec![]));
    assert_eq!(chosen(&none), ["requirement"]);

    let unknown = selected(Impact::Unknown("写入者尚未收束".into()));
    assert_eq!(
        chosen(&unknown),
        chosen(&code),
        "an unknown impact selects every check"
    );
    assert!(unknown[1].2.contains("写入者尚未收束"), "{unknown:?}");

    let e2e = code.iter().find(|r| r.0 == "mentioned:e2e").unwrap();
    assert!(!e2e.1 && e2e.2.contains("排除"), "{e2e:?}");

    let paths = |n: u32| -> Vec<String> { (1..=n).map(|i| format!("src/{i}.ts")).collect() };
    assert_eq!(
        selected(Impact::Changed(paths(5)))[1].2,
        "改动涉及 src/1.ts、src/2.ts、src/3.ts、src/4.ts、src/5.ts",
        "five changes are all shown, with no count"
    );
    assert_eq!(
        selected(Impact::Changed(paths(6)))[1].2,
        "改动涉及 src/1.ts、src/2.ts、src/3.ts、src/4.ts、src/5.ts 等 6 项"
    );

    let without_command = sample().plan(&[]);
    let rows = select(&without_command, &Impact::Changed(vec!["src/a.js".into()]));
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        !rows[0].selected && rows[0].reason.contains("没有可执行的命令"),
        "a test item without a command is not selected: {rows:?}"
    );
}

#[test]
fn a_command_matches_the_plan_item_with_the_same_command_only() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let key = |command: &str| matching(&items, command).map(|i| i.key.clone());
    assert_eq!(key("pnpm run test").as_deref(), Some("script:test"));
    assert_eq!(
        key("  pnpm   run\ttest \n").as_deref(),
        Some("script:test"),
        "67/68 compare commands after normalizing whitespace"
    );
    assert_eq!(key("pnpm run test && rm -rf src"), None);
    assert_eq!(
        key("pnpm test"),
        None,
        "only the planned command is evidence"
    );
    let excluded = adjust(
        &items,
        2,
        &AdjustPlan {
            task_id: "t".into(),
            based_on: 1,
            item_key: "script:lint".into(),
            necessity: Necessity::Excluded,
            command: None,
            reason: "not now".into(),
        },
    )
    .unwrap();
    assert_eq!(
        matching(&excluded, "pnpm run lint"),
        None,
        "excluded items are not run"
    );
}

/// 67「命令与……相同（只归一空白）」、68「计划命令（归一空白比较）」：首尾空白去掉，引号外的空格／制表符连续段
/// 合并为一个空格。引号内或反斜杠转义的空白、命令中间的换行（shell 的命令分隔）照原样比较；包装仍不匹配。
#[test]
fn a_command_matches_its_plan_item_up_to_unquoted_whitespace_only() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let key = |command: &str| matching(&items, command).map(|i| i.key.clone());
    for same in ["pnpm  run\ttest ", "\n pnpm run test\n"] {
        assert_eq!(key(same).as_deref(), Some("script:test"), "{same:?}");
    }
    for different in [
        "pnpm run\ntest",
        "pnpm run tes t",
        "pnpmrun test",
        "cd . && pnpm run test",
        "pnpm run test | tail",
        "pnpm run test; echo ok",
        "pnpm run test 2>&1",
    ] {
        assert_eq!(key(different), None, "{different:?}");
    }

    let planned = r#"npm test -- --run "a b" 'c  d' e\ f"#;
    let quoted = adjust(
        &items,
        2,
        &AdjustPlan {
            task_id: "t".into(),
            based_on: 1,
            item_key: "script:test".into(),
            necessity: Necessity::Required,
            command: Some(planned.into()),
            reason: "quoted arguments".into(),
        },
    )
    .unwrap();
    let key = |command: &str| matching(&quoted, command).map(|i| i.key.clone());
    assert_eq!(
        key(" npm  test --  --run \"a b\"\t 'c  d'   e\\ f \n").as_deref(),
        Some("script:test")
    );
    for changed in [
        r#"npm test -- --run "a  b" 'c  d' e\ f"#,
        r#"npm test -- --run "a b" 'c d' e\ f"#,
        r#"npm test -- --run "a b" 'c  d' e\  f"#,
        r#"npm test -- --run "a b" 'c  d' e f"#,
    ] {
        assert_eq!(key(changed), None, "{changed:?}");
    }
}

/// 评审 efba6d0c：命令替换、`$'…'`、注释与 heredoc 中的空白对 bash 有意义。从第一个这样的结构开始逐字比较
/// （只去掉末尾未转义的空白），之前的部分仍按引号外空白归一。
#[test]
fn whitespace_inside_substitutions_ansi_c_quotes_comments_and_heredocs_is_compared_verbatim() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let planned = |command: &str| {
        adjust(
            &items,
            2,
            &AdjustPlan {
                task_id: "t".into(),
                based_on: 1,
                item_key: "script:test".into(),
                necessity: Necessity::Required,
                command: Some(command.into()),
                reason: "shell structure".into(),
            },
        )
        .unwrap()
    };
    let key = |plan: &str, run: &str| matching(&planned(plan), run).map(|i| i.key.clone());
    for (plan, run) in [
        (r#"echo "$(echo "a  b")""#, r#"echo "$(echo "a b")""#),
        ("echo \"`echo \"a  b\"`\"", "echo \"`echo \"a b\"`\""),
        (r"echo $'a\'  b'", r"echo $'a\' b'"),
        (r#"echo "${x:-a  b}""#, r#"echo "${x:-a b}""#),
        ("true # it's\necho 'a  b'", "true # it's\necho 'a b'"),
        ("cat <<EOF\nx   y\nEOF", "cat <<EOF\nx y\nEOF"),
        ("cat <<EOF\na\n  EOF\nb\nEOF", "cat <<EOF\na\nEOF\nb\nEOF"),
        (r"echo $(true) b\ ", r"echo $(true) b\"),
    ] {
        assert_eq!(key(plan, run), None, "{plan:?} vs {run:?}");
    }
    for (plan, run) in [
        (
            r#"npm  test --  "$(echo "a  b")""#,
            r#"npm test -- "$(echo "a  b")""#,
        ),
        ("cat <<EOF\nx   y\nEOF", "  cat  <<EOF\nx   y\nEOF \n"),
        (r"echo $(true) b\ ", r"echo $(true) b\  "),
    ] {
        assert_eq!(
            key(plan, run).as_deref(),
            Some("script:test"),
            "{plan:?} vs {run:?}"
        );
    }
}

/// 复审 7a4c2243：只有 bash 的分隔空白（空格、制表符、换行）可以去掉或合并。`\r`、NBSP、U+3000 是参数内容，
/// 在首尾和逐字比较的尾部都要保留。
#[test]
fn only_bash_blanks_are_trimmed_at_either_end() {
    let items = todo_sample().plan(&[("Turn 1 输入", "go")]);
    let key = |plan: &str, run: &str| {
        let planned = adjust(
            &items,
            2,
            &AdjustPlan {
                task_id: "t".into(),
                based_on: 1,
                item_key: "script:test".into(),
                necessity: Necessity::Required,
                command: Some(plan.into()),
                reason: "blanks".into(),
            },
        )
        .unwrap();
        matching(&planned, run).map(|i| i.key.clone())
    };
    for other in ['\r', '\u{a0}', '\u{3000}'] {
        for (plan, run) in [
            ("echo $(pwd)".to_owned(), format!("echo $(pwd){other}")),
            ("echo x".to_owned(), format!("{other}echo x")),
            ("echo x".to_owned(), format!("echo x{other}")),
        ] {
            assert_eq!(key(&plan, &run), None, "{plan:?} vs {run:?}");
        }
    }
    for run in [" \t\necho $(pwd) \t\n", " echo x\n"] {
        let plan = if run.contains("pwd") {
            "echo $(pwd)"
        } else {
            "echo x"
        };
        assert_eq!(
            key(plan, run).as_deref(),
            Some("script:test"),
            "{plan:?} vs {run:?}"
        );
    }
}

// —— 分类 ——

fn exited(code: i32) -> CheckExecution {
    CheckExecution::Exited {
        exit_code: code,
        signal: None,
    }
}

fn counts(format: ReportFormat, passed: u32, failed: u32, skipped: u32) -> Option<TestCounts> {
    Some(TestCounts {
        format,
        passed,
        failed,
        skipped,
        total: passed + failed + skipped,
    })
}

const TAP_PASS: &str = "TAP version 13\nok 1 - adds\nok 2 - removes\n1..2\n# tests 2\n# pass 2\n# fail 0\n# skipped 0\n";
const TAP_FAIL: &str = "TAP version 13\nok 1 - adds\nnot ok 2 - keeps items after reload\n  ---\n  error: 'expected 1 item'\n  ...\n1..2\n# tests 2\n# pass 1\n# fail 1\n";

/// (名称, 种类, 必需性, 执行事实, 输出, 期望的分类)。
type Case = (
    &'static str,
    CheckKind,
    Necessity,
    CheckExecution,
    Option<&'static str>,
    &'static str,
);

#[test]
fn outcomes_separate_assertion_failures_infrastructure_missing_output_zero_tests_and_required_skips()
 {
    use CheckKind::{Build, Lint, Test, TypeCheck};
    use Necessity::{Required, Supplementary};
    let cases: Vec<Case> = vec![
        (
            "tap pass",
            Test,
            Required,
            exited(0),
            Some(TAP_PASS),
            "passed tap 2/0/0",
        ),
        (
            "tap fail",
            Test,
            Required,
            exited(1),
            Some(TAP_FAIL),
            "assertion",
        ),
        (
            "node spec reporter",
            Test,
            Required,
            exited(1),
            Some(
                "✖ keeps items\nℹ tests 3\nℹ suites 0\nℹ pass 2\nℹ fail 1\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\n",
            ),
            "assertion",
        ),
        (
            "vitest with colours",
            Test,
            Required,
            exited(1),
            Some(
                "\u{1b}[31m Test Files \u{1b}[39m 1 failed (1)\n\u{1b}[2m      Tests \u{1b}[22m \u{1b}[1m\u{1b}[31m1 failed\u{1b}[39m\u{1b}[22m\u{1b}[2m | \u{1b}[22m\u{1b}[1m\u{1b}[32m2 passed\u{1b}[39m\u{1b}[22m\u{1b}[90m (3)\u{1b}[39m\n",
            ),
            "assertion",
        ),
        (
            "vitest no files",
            Test,
            Required,
            exited(1),
            Some("No test files found, exiting with code 1\n"),
            "zero",
        ),
        (
            "jest zero",
            Test,
            Required,
            exited(0),
            Some("Tests:       0 total\n"),
            "zero",
        ),
        (
            "jest required skip",
            Test,
            Required,
            exited(0),
            Some("Tests:       1 skipped, 2 passed, 3 total\n"),
            "skip 1",
        ),
        (
            "jest supplementary skip",
            Test,
            Supplementary,
            exited(0),
            Some("Tests:       1 skipped, 2 passed, 3 total\n"),
            "passed jest 2/0/1",
        ),
        (
            "silent test",
            Test,
            Required,
            exited(0),
            Some(" \n"),
            "missing",
        ),
        (
            "silent lint",
            Lint,
            Required,
            exited(0),
            Some(""),
            "passed exit",
        ),
        (
            "silent failure",
            Build,
            Required,
            exited(2),
            Some(""),
            "missing",
        ),
        (
            "not found",
            Test,
            Required,
            exited(127),
            Some("sh: pnpm: command not found\n"),
            "infrastructure",
        ),
        (
            "not executable",
            Test,
            Required,
            exited(126),
            Some("sh: ./scripts/test.sh: Permission denied\n"),
            "infrastructure",
        ),
        (
            "interpreter missing",
            Test,
            Required,
            exited(127),
            Some("\n  env: node: No such file or directory\n"),
            "infrastructure",
        ),
        (
            "node spec reporter zero",
            Test,
            Required,
            exited(0),
            Some("ℹ tests 0\nℹ suites 0\nℹ pass 0\nℹ fail 0\nℹ duration_ms 3.2\n"),
            "zero",
        ),
        (
            "signal",
            Test,
            Required,
            CheckExecution::Exited {
                exit_code: 137,
                signal: Some(9),
            },
            Some("partial"),
            "infrastructure",
        ),
        (
            "not started",
            Test,
            Required,
            CheckExecution::NotStarted {
                detail: "执行监督器不可用".into(),
            },
            None,
            "infrastructure",
        ),
        (
            "unknown",
            Lint,
            Required,
            CheckExecution::Unknown {
                detail: "结局未知".into(),
            },
            None,
            "infrastructure",
        ),
        (
            "missing script",
            Test,
            Required,
            exited(1),
            Some("npm error Missing script: \"test\"\n"),
            "infrastructure",
        ),
        (
            "type error",
            TypeCheck,
            Required,
            exited(2),
            Some(
                "src/App.tsx(3,7): error TS2322: Type 'number' is not assignable to type 'string'.\n",
            ),
            "assertion",
        ),
        (
            "exit code only",
            Test,
            Required,
            exited(0),
            Some("SYNTHETIC_NPM run test\n"),
            "passed exit",
        ),
        (
            "failing exit code only",
            Test,
            Required,
            exited(1),
            Some("something went wrong\n"),
            "assertion",
        ),
        (
            "report without failures but a failing exit",
            Test,
            Required,
            exited(1),
            Some(TAP_PASS),
            "infrastructure",
        ),
    ];
    for (name, kind, necessity, execution, output, expected) in cases {
        let outcome = classify(kind, necessity, None, &execution, output);
        let shown = match &outcome {
            CheckOutcome::Passed { counts: None } => "passed exit".to_owned(),
            CheckOutcome::Passed { counts: Some(c) } => format!(
                "passed {} {}/{}/{}",
                format!("{:?}", c.format).to_lowercase(),
                c.passed,
                c.failed,
                c.skipped
            ),
            CheckOutcome::AssertionFailed { .. } => "assertion".into(),
            CheckOutcome::InfrastructureFailed { .. } => "infrastructure".into(),
            CheckOutcome::MissingOutput { .. } => "missing".into(),
            CheckOutcome::ZeroTests { .. } => "zero".into(),
            CheckOutcome::RequiredSkip { skipped } => format!("skip {skipped}"),
        };
        assert_eq!(shown, expected, "{name}: {outcome:?}");
    }
    assert_eq!(
        classify(Test, Required, None, &exited(0), Some(TAP_PASS)),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::Tap, 2, 0, 0)
        }
    );
    assert_eq!(
        classify(
            Test,
            Supplementary,
            None,
            &exited(0),
            Some(
                "TAP version 13\nok 1 - adds\nok 2 - removes\nok 3 - later # SKIP\n1..3\n# pass 2\n# skipped 1\n"
            )
        ),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::Tap, 2, 0, 1)
        },
        "without a `# tests` line the total is the sum of the counts"
    );
    assert_eq!(
        classify(
            Test,
            Required,
            None,
            &exited(127),
            Some("\n  env: node: No such file or directory\n")
        ),
        CheckOutcome::InfrastructureFailed {
            detail: "命令无法执行或找不到（退出码 127）：env: node: No such file or directory"
                .into()
        },
        "the detail quotes the first non-empty line"
    );
}

#[test]
fn only_a_clean_pass_on_stable_inputs_concludes_passed() {
    let passed = CheckOutcome::Passed { counts: None };
    assert_eq!(conclusion(&passed, &[]), Conclusion::Passed);
    assert_eq!(
        conclusion(&passed, &["src/a.ts".into()]),
        Conclusion::Unverified,
        "inputs changed during the check: the covered version is unknown"
    );
    let failed = CheckOutcome::AssertionFailed { detail: "x".into() };
    assert_eq!(conclusion(&failed, &[]), Conclusion::Failed);
    assert_eq!(
        conclusion(&failed, &["src/a.ts".into()]),
        Conclusion::Unverified
    );
    for unverified in [
        CheckOutcome::InfrastructureFailed { detail: "x".into() },
        CheckOutcome::MissingOutput { detail: "x".into() },
        CheckOutcome::ZeroTests { detail: "x".into() },
        CheckOutcome::RequiredSkip { skipped: 1 },
    ] {
        assert_eq!(
            conclusion(&unverified, &[]),
            Conclusion::Unverified,
            "{unverified:?}"
        );
    }
}

#[test]
fn problems_are_located_in_workspace_files_from_common_output_formats() {
    let s = sample();
    s.write("src/App.tsx", "x\n")
        .write("src/sum.test.ts", "x\n")
        .write("src/list.ts", "x\n");
    let root = s.root.display();
    let output = format!(
        "src/App.tsx(3,7): error TS2322: Type 'number' is not assignable.\n\
         src/list.ts:12:5 - error TS2304: Cannot find name 'items'.\n\
         \n{root}/src/list.ts\n  4:10  error  'x' is defined but never used  no-unused-vars\n  6:1   warning  Unexpected console  no-console\n\n\
          ❯ src/sum.test.ts:5:17\n\
         /elsewhere/src/App.tsx(1,1): error TS1: outside\n\
         src/missing.ts(1,1): error TS2: not a file here\n\
         src/App.tsx(3,7): error TS2322: Type 'number' is not assignable.\n"
    );
    let found = located(&s.root, &output);
    let at = |path: &str, line, column: Option<u32>, message: &str| LocatedProblem {
        path: path.into(),
        line,
        column,
        message: message.into(),
    };
    assert_eq!(
        found,
        [
            at(
                "src/App.tsx",
                3,
                Some(7),
                "error TS2322: Type 'number' is not assignable."
            ),
            at(
                "src/list.ts",
                12,
                Some(5),
                "error TS2304: Cannot find name 'items'."
            ),
            at(
                "src/list.ts",
                4,
                Some(10),
                "error  'x' is defined but never used  no-unused-vars"
            ),
            at(
                "src/list.ts",
                6,
                Some(1),
                "warning  Unexpected console  no-console"
            ),
            at("src/sum.test.ts", 5, Some(17), ""),
        ]
    );

    let flood: String = (1..=501)
        .map(|n| format!("src/App.tsx:{n}:1 error\n"))
        .collect();
    let kept = located(&s.root, &flood);
    assert_eq!(
        (kept.len(), kept.last().map(|p| p.line)),
        (500, Some(500)),
        "at most 500 problems are kept per check"
    );
}

// —— 输入清单 ——

#[test]
fn the_input_manifest_follows_the_listing_rules_and_drift_separates_changed_from_created() {
    let s = sample();
    s.write(".gitignore", "dist\n*.generated.js\n")
        .write(".ignore", "!important.generated.js\n")
        .write(".git/info/exclude", "*.cache\n")
        .write("local.cache", "excluded by Git\n")
        .write("important.generated.js", "kept by .ignore\n")
        .write("src/.gitignore", "!checked.generated.js\n/nested-dist/\n")
        .write(
            "src/checked.generated.js",
            "kept by the closer .gitignore\n",
        )
        .write(
            "src/nested-dist/out.js",
            "excluded by the closer .gitignore\n",
        )
        .write(
            "nested-dist/main.js",
            "outside the closer rule's directory\n",
        )
        .write("src/a.ts", "a\n")
        .write("src/b.ts", "b\n")
        .write("dist/out.js", "built\n")
        .write("node_modules/x/index.js", "dep\n");
    let metadata = std::fs::metadata(&s.root).unwrap();
    let durio_platform::Identified::Directory(identity) = durio_platform::current()
        .directory_identity(&s.root, &metadata)
        .unwrap()
    else {
        panic!("the synthetic Workspace must be identifiable");
    };
    let root = RegisteredRoot {
        path: s.root.to_str().unwrap().to_owned(),
        identity: Some(identity),
    };
    let before = manifest(&root);
    assert_eq!(
        before.files.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            ".gitignore",
            ".ignore",
            "important.generated.js",
            "nested-dist/main.js",
            "src/.gitignore",
            "src/a.ts",
            "src/b.ts",
            "src/checked.generated.js",
        ]
    );
    assert!(before.unreadable.is_empty(), "{before:?}");
    assert_eq!(before.files["src/a.ts"], crate::editor::version(b"a\n"));

    s.write("src/a.ts", "changed\n")
        .write("src/c.ts", "new\n")
        .write("dist/out.js", "rebuilt\n");
    std::fs::remove_file(s.root.join("src/b.ts")).unwrap();
    let after = manifest(&root);
    assert_eq!(
        drift(&before, &after),
        (
            vec!["src/a.ts".to_owned(), "src/b.ts".to_owned()],
            vec!["src/c.ts".to_owned()]
        )
    );
    assert_eq!(drift(&after, &after), (vec![], vec![]));
    let _: &Path = &s.root;
}

#[test]
fn tap_without_summary_comments_is_counted_from_its_test_points() {
    let tap = "TAP version 14\nok 1 - adds\nnot ok 2 - keeps items\nok 3 - later # SKIP not yet\nok 4 - todo # TODO\n1..4\n";
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Required,
            None,
            &exited(1),
            Some(tap)
        ),
        CheckOutcome::AssertionFailed {
            detail: "1 个用例失败（Tap，共 4）".into()
        }
    );
    let skipped = "TAP version 13\nok 1 - adds\nok 2 - later # skip\n1..2\n";
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Required,
            None,
            &exited(0),
            Some(skipped)
        ),
        CheckOutcome::RequiredSkip { skipped: 1 }
    );
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Supplementary,
            None,
            &exited(0),
            Some(skipped)
        ),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::Tap, 1, 0, 1)
        }
    );
}

/// 票 119（`12:91`）：汇总自相矛盾或 TAP 流没走到计划行，说明输出不完整，不从残缺文本推算用例数。
#[test]
fn a_truncated_report_is_a_gap_without_test_counts() {
    let truncated = [
        (
            "node spec summary cut after pass",
            "✔ adds\nℹ tests 10\nℹ suites 0\nℹ pass 3\n",
        ),
        (
            "tap summary cut after pass",
            "TAP version 13\nok 1 - adds\n1..10\n# tests 10\n# pass 3\n",
        ),
        (
            "tap points without a plan",
            "TAP version 13\nok 1 - adds\nok 2 - removes\n",
        ),
        (
            "tap points short of the plan",
            "TAP version 13\n1..5\nok 1 - adds\nok 2 - removes\n",
        ),
        (
            "vitest counts short of the total",
            " Tests  3 passed (10)\n",
        ),
        (
            "jest counts short of the total",
            "Tests:       3 passed, 10 total\n",
        ),
    ];
    for (name, output) in truncated {
        for exit in [0, 1] {
            let outcome = classify(
                CheckKind::Test,
                Necessity::Required,
                None,
                &exited(exit),
                Some(output),
            );
            assert!(
                matches!(&outcome, CheckOutcome::MissingOutput { detail } if detail.contains("不完整")),
                "{name}, exit {exit}: {outcome:?}"
            );
            assert_eq!(conclusion(&outcome, &[]), Conclusion::Unverified, "{name}");
        }
    }
    let real_node = "ℹ tests 7\nℹ suites 0\nℹ pass 4\nℹ fail 0\nℹ cancelled 0\nℹ skipped 2\nℹ todo 1\nℹ duration_ms 59.7\n";
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Supplementary,
            None,
            &exited(0),
            Some(real_node)
        ),
        CheckOutcome::Passed {
            counts: Some(TestCounts {
                format: ReportFormat::NodeTest,
                passed: 4,
                failed: 0,
                skipped: 3,
                total: 7,
            })
        },
        "a complete summary still counts"
    );
}

/// 票 119（`12:91,97`）：认得出框架的命令 exit 0 却没有可解析的汇总（或没有输出）是缺口；认不出框架的命令只看
/// 退出码，并以无用例数的通过表明证据只来自退出码。
#[test]
fn a_recognised_framework_without_a_parsable_summary_is_a_gap_not_a_pass() {
    let cut = " RUN  v2.1.0 /work\n\n ✓ src/sum.test.ts (2 tests) 3ms\n";
    for (kind, expected, output) in [
        (CheckKind::Test, ReportFormat::Vitest, Some(cut)),
        (
            CheckKind::Test,
            ReportFormat::Jest,
            Some("PASS src/sum.test.js\n"),
        ),
        (
            CheckKind::Test,
            ReportFormat::NodeTest,
            Some("✔ adds (0.5ms)\n"),
        ),
        (
            CheckKind::Test,
            ReportFormat::Tap,
            Some("# Subtest: adds\n"),
        ),
        (CheckKind::Script, ReportFormat::Vitest, Some("")),
        (CheckKind::Script, ReportFormat::Vitest, None),
    ] {
        let outcome = classify(
            kind,
            Necessity::Required,
            Some(expected),
            &exited(0),
            output,
        );
        assert!(
            matches!(&outcome, CheckOutcome::MissingOutput { .. }),
            "{kind:?} {expected:?} {output:?}: {outcome:?}"
        );
    }
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Required,
            None,
            &exited(0),
            Some(cut)
        ),
        CheckOutcome::Passed { counts: None },
        "an unrecognised command rests on its exit code alone"
    );
    assert!(
        matches!(
            classify(
                CheckKind::Test,
                Necessity::Required,
                Some(ReportFormat::Vitest),
                &exited(1),
                Some(cut)
            ),
            CheckOutcome::AssertionFailed { .. }
        ),
        "a failing exit still fails without a summary"
    );
    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Required,
            Some(ReportFormat::Vitest),
            &exited(0),
            Some(" Tests  2 passed (2)\n")
        ),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::Vitest, 2, 0, 0)
        }
    );
}

/// 框架从条目实际运行的命令认出：发现的命令看 package.json 里那条脚本，调整过的命令只看它自己；项目说明里的提及
/// 不算。
#[test]
fn the_framework_is_recognised_from_the_command_or_the_package_script_it_runs() {
    let cases = [
        ("vitest run", Some(ReportFormat::Vitest)),
        ("npx vitest --run", Some(ReportFormat::Vitest)),
        ("node --test", Some(ReportFormat::NodeTest)),
        (
            "node --experimental-strip-types --test src/",
            Some(ReportFormat::NodeTest),
        ),
        ("jest --ci", Some(ReportFormat::Jest)),
        ("./node_modules/.bin/jest", Some(ReportFormat::Jest)),
        ("tap test/*.js", Some(ReportFormat::Tap)),
        ("tape test/*.js", Some(ReportFormat::Tap)),
        ("pnpm -r test", None),
        ("node scripts/run-tests.mjs", None),
        ("run-vitest-wrapper.sh", None),
        ("make test", None),
    ];
    for (script, expected) in cases {
        let s = sample();
        s.write(
            "package.json",
            &format!(r#"{{"packageManager":"pnpm@9.1.0","scripts":{{"test":"{script}"}}}}"#),
        )
        .write(
            "AGENTS.md",
            "Run `pnpm test` (it uses vitest under the hood).\n",
        );
        let items = s.plan(&[]);
        assert_eq!(
            expected_report(item(&items, "script:test")),
            expected,
            "{script}"
        );
    }
    let s = sample();
    s.write(
        "package.json",
        r#"{"packageManager":"pnpm@9.1.0","scripts":{"test":"vitest run"}}"#,
    );
    let mut adjusted = item(&s.plan(&[]), "script:test").clone();
    adjusted.command = Some("make check".into());
    adjusted.adjustment = Some(PlanAdjustment {
        version: 2,
        necessity: Necessity::Required,
        command: Some("make check".into()),
        reason: "用 make".into(),
    });
    assert_eq!(
        expected_report(&adjusted),
        None,
        "an adjusted command replaces the script"
    );
    adjusted.command = Some("npx jest".into());
    adjusted.adjustment.as_mut().unwrap().command = Some("npx jest".into());
    assert_eq!(expected_report(&adjusted), Some(ReportFormat::Jest));
}

// —— 界面入口：查看与调整 ——

struct Service {
    _data: tempfile::TempDir,
    project: Sample,
    store: std::sync::Arc<std::sync::Mutex<crate::store::CoreStore>>,
    blobs: std::sync::Arc<crate::blob_store::BlobStore>,
    verification: Verification,
    workspace_id: String,
}

fn service() -> Service {
    let data = tempfile::tempdir().unwrap();
    let area = std::sync::Arc::new(crate::data_area::AppDataArea::acquire(data.path()).unwrap());
    let mut store = crate::store::CoreStore::open(area.clone()).unwrap().0;
    let project = todo_sample();
    let workspace_id = store
        .register_workspace(project.root.to_str().unwrap())
        .unwrap()
        .id;
    let store = std::sync::Arc::new(std::sync::Mutex::new(store));
    let locations = crate::toolchain::Locations::system(
        data.path().join("synthetic-home"),
        area.root(),
        crate::test_support::pinned_node(),
        data.path().join("exec-home"),
    );
    let toolchain = Arc::new(Toolchain::new(store.clone(), locations));
    let blobs = std::sync::Arc::new(crate::blob_store::BlobStore::new(area));
    Service {
        _data: data,
        project,
        verification: Verification::new(store.clone(), blobs.clone(), toolchain),
        store,
        blobs,
        workspace_id,
    }
}

impl Service {
    /// 受理一个 Run，并记下按其输入发现的计划；返回 Task。
    fn run(&self, run_id: &str) -> String {
        let mut store = self.store.lock().unwrap();
        let run = store
            .accept_run(crate::store::NewRun {
                run_id,
                workspace_id: &self.workspace_id,
                input: "Build a todo app",
                binding: &durio_protocol::app::ProviderBinding {
                    agent_provider: "pi-sdk".into(),
                    sdk_package: "@earendil-works/pi-coding-agent".into(),
                    sdk_version: "1.4.0".into(),
                    adapter_version: "0.1.0".into(),
                    service_id: None,
                    model_service: "fake".into(),
                    model_id: "fake-model".into(),
                    protocol: "openai-responses".into(),
                    upstream_base_url: "http://127.0.0.1:1/v1".into(),
                    relay_endpoint: "http://127.0.0.1:2/v1".into(),
                    credential_source: None,
                    model_source: None,
                    parameters: None,
                },
            })
            .unwrap();
        drop(store);
        let items = self.project.plan(&[("Turn 1 输入", "Build a todo app")]);
        save(
            &self.store,
            &run.task_id,
            &run.turn_id,
            &Draft {
                items,
                basis: vec![],
            },
        );
        run.task_id
    }

    fn adjust(&self, task_id: &str, based_on: u32, key: &str, reason: &str) -> AdjustOutcome {
        self.verification
            .adjust(&AdjustPlan {
                task_id: task_id.into(),
                based_on,
                item_key: key.into(),
                necessity: Necessity::Excluded,
                command: None,
                reason: reason.into(),
            })
            .unwrap()
    }
}

/// 宿主拒绝的原因：计划调整（票 67）与用户决定（票 68）都序列化为 `{"kind":"refused","reason":…}`。
fn refused<T: serde::Serialize + std::fmt::Debug>(outcome: T) -> String {
    let value = serde_json::to_value(&outcome).unwrap();
    assert_eq!(value["kind"], "refused", "not refused: {outcome:?}");
    value["reason"].as_str().unwrap().to_owned()
}

#[test]
fn an_adjustment_is_refused_without_a_plan_on_a_superseded_version_or_when_it_does_not_hold() {
    let s = service();
    assert_eq!(
        s.verification.view(&s.workspace_id).unwrap(),
        None,
        "no run yet"
    );
    assert!(
        refused(s.adjust("no-task", 1, "script:lint", "x")).contains("还没有 Verification Plan")
    );
    let task = s.run("r1");

    let AdjustOutcome::Adjusted { plan } = s.adjust(&task, 1, "script:lint", "broken upstream")
    else {
        panic!("the first adjustment is made")
    };
    assert_eq!(plan.version, 2);
    assert_eq!(
        item(&plan.items, "script:lint")
            .adjustment
            .as_ref()
            .map(|a| a.version),
        Some(2),
        "the adjustment names the version it made (shown as「v2 用户调整」)"
    );
    assert!(refused(s.adjust(&task, 1, "script:lint", "again")).contains("v2"));
    assert!(refused(s.adjust(&task, 2, "nope", "x")).contains("没有这一项"));

    let view = s.verification.view(&s.workspace_id).unwrap().unwrap();
    assert_eq!(view.task_id, task);
    assert_eq!(view.plan.map(|p| p.version), Some(2));
    assert!(view.latest.is_empty() && view.problems.is_empty());
    let lint = view
        .selection
        .iter()
        .find(|s| s.item_key == "script:lint")
        .unwrap();
    assert!(!lint.selected && lint.reason.contains("已排除"), "{lint:?}");
    let test = view
        .selection
        .iter()
        .find(|s| s.item_key == "script:test")
        .unwrap();
    assert!(
        !test.selected && test.reason.contains("没有改动"),
        "{test:?}"
    );
}

// —— 票 68：带缺口结束、需求确认与预算延长的入口 ——

impl Service {
    fn end(&self, task_id: &str, based_on: u32, reason: &str) -> DecisionOutcome {
        self.verification
            .end_with_gaps(&EndWithGaps {
                task_id: task_id.into(),
                based_on,
                reason: reason.into(),
            })
            .unwrap()
    }

    fn confirm(&self, task_id: &str, based_on: u32, key: &str, note: &str) -> DecisionOutcome {
        self.verification
            .confirm_requirement(&ConfirmRequirement {
                task_id: task_id.into(),
                based_on,
                item_key: key.into(),
                note: note.into(),
            })
            .unwrap()
    }

    fn extend(&self, task_id: &str, reason: &str) -> DecisionOutcome {
        self.verification
            .extend_repair(&ExtendRepair {
                task_id: task_id.into(),
                reason: reason.into(),
            })
            .unwrap()
    }

    fn finish(&self, run_id: &str) {
        self.store
            .lock()
            .unwrap()
            .finish_run(
                run_id,
                &durio_protocol::app::RunStatus::Completed,
                Some("done"),
            )
            .unwrap();
    }

    fn now(&self) -> VerificationView {
        self.verification.view(&self.workspace_id).unwrap().unwrap()
    }
}

#[test]
fn ending_with_gaps_is_refused_until_it_holds_and_keeps_the_gaps_without_turning_them_into_a_pass()
{
    let s = service();
    assert!(refused(s.end("no-task", 1, "ship")).contains("还没有 Verification Plan"));
    let task = s.run("r1");
    assert!(refused(s.end(&task, 1, "  ")).contains("理由"));
    assert!(
        refused(s.end(&task, 1, "ship")).contains("Run 仍在进行"),
        "the report could still change under the decision"
    );
    s.finish("r1");
    assert!(refused(s.end(&task, 2, "ship")).contains("v1"));

    assert_eq!(
        s.end(&task, 1, "ship the demo, tests later"),
        DecisionOutcome::Recorded
    );
    let view = s.now();
    let report = view.report.clone().unwrap();
    assert_ne!(report.conclusion, Conclusion::Passed);
    assert!(!report.gaps.is_empty() && report.gaps.contains(&"requirement".to_owned()));
    assert_eq!(view.acceptances.len(), 1, "{view:#?}");
    let acceptance = &view.acceptances[0];
    assert_eq!(
        (
            acceptance.task_id.as_str(),
            acceptance.plan_version,
            acceptance.reason.as_str()
        ),
        (task.as_str(), 1, "ship the demo, tests later")
    );
    assert_eq!(
        acceptance.conclusion, report.conclusion,
        "kept as it was, not a pass"
    );
    let kept: Vec<&str> = acceptance
        .gaps
        .iter()
        .map(|g| g.item_key.as_str())
        .collect();
    assert_eq!(
        kept,
        report.gaps.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(
        acceptance
            .gaps
            .iter()
            .all(|g| g.conclusion != Conclusion::Passed)
    );
    assert_eq!(
        s.now().report.unwrap().conclusion,
        report.conclusion,
        "the decision does not rewrite the conclusion"
    );
}

#[test]
fn a_requirement_is_confirmed_only_for_requirement_items_on_the_version_the_user_saw() {
    let s = service();
    assert!(
        refused(s.confirm("no-task", 1, "requirement", "ok")).contains("还没有 Verification Plan")
    );
    let task = s.run("r1");
    assert!(refused(s.confirm(&task, 1, "script:test", "ok")).contains("需求条目"));
    assert!(refused(s.confirm(&task, 2, "requirement", "ok")).contains("v1"));
    assert!(refused(s.confirm(&task, 1, "requirement", " ")).contains("说明"));
    let requirement = |s: &Service| {
        s.now()
            .report
            .unwrap()
            .items
            .into_iter()
            .find(|i| i.item_key == "requirement")
            .unwrap()
    };
    assert_eq!(requirement(&s).conclusion, Conclusion::Unverified);

    assert_eq!(
        s.confirm(&task, 1, "requirement", "tried it in the browser"),
        DecisionOutcome::Recorded
    );
    let confirmed = requirement(&s);
    assert_eq!(confirmed.conclusion, Conclusion::Passed, "{confirmed:?}");
    assert!(
        confirmed.basis.contains("tried it in the browser"),
        "{confirmed:?}"
    );

    s.project.write("src/app.js", "export const app = 2;\n");
    let changed = requirement(&s);
    assert_eq!(changed.conclusion, Conclusion::Unverified);
    assert!(
        changed.stale.iter().any(|r| r.contains("src/app.js")),
        "{changed:?}"
    );
}

#[test]
fn the_repair_budget_is_extended_only_with_a_reason_once_repair_has_started() {
    let s = service();
    assert!(refused(s.extend("no-task", "more")).contains("还没有 Verification Plan"));
    let task = s.run("r1");
    assert!(refused(s.extend(&task, " ")).contains("理由"));
    assert!(refused(s.extend(&task, "more")).contains("修复尚未开始"));
    let repair = s.now().repair;
    assert_eq!(
        (
            repair.started_at,
            repair.limit,
            repair.stop,
            repair.grants.len()
        ),
        (None, REPAIR_DEFAULT, None, 0)
    );
    assert_eq!(
        repair.used,
        durio_protocol::verification::RepairBudget {
            rounds: 0,
            minutes: 0,
            model_requests: 0
        },
        "no ModelRequest is counted before repair starts"
    );
}

// —— 票 75：Task 结果率的归类 ——

impl Service {
    /// 在 `workspace_id` 上受理一个 Run（`after` 给出时继续它所在的 Task），不记计划。
    fn bare_run(
        &self,
        workspace_id: &str,
        run_id: &str,
        after: Option<&durio_protocol::app::RunSummary>,
    ) -> durio_protocol::app::RunSummary {
        let binding = durio_protocol::app::ProviderBinding {
            agent_provider: "pi-sdk".into(),
            sdk_package: "@earendil-works/pi-coding-agent".into(),
            sdk_version: "1.4.0".into(),
            adapter_version: "0.1.0".into(),
            service_id: None,
            model_service: "fake".into(),
            model_id: "fake-model".into(),
            protocol: "openai-responses".into(),
            upstream_base_url: "http://127.0.0.1:1/v1".into(),
            relay_endpoint: "http://127.0.0.1:2/v1".into(),
            credential_source: None,
            model_source: None,
            parameters: None,
        };
        let turn = crate::store::TurnInput {
            task: after.map(|r| crate::store::Continuation {
                task_id: &r.task_id,
                last_turn: &r.turn_id,
            }),
            ..crate::store::TurnInput::default()
        };
        self.store
            .lock()
            .unwrap()
            .accept_run_once(
                crate::store::NewRun {
                    run_id,
                    workspace_id,
                    input: "Build a todo app",
                    binding: &binding,
                },
                &turn,
                &crate::store::CommandReceipt {
                    scope: "startRun",
                    key: run_id,
                    content_sha256: run_id,
                },
            )
            .unwrap()
    }

    /// 排除计划中除需求条目外的全部必需条目，再确认需求：此后 VerifyReport 通过。
    fn pass(&self, task_id: &str) {
        loop {
            let plan = self
                .store
                .lock()
                .unwrap()
                .latest_plan(task_id)
                .unwrap()
                .unwrap();
            let Some(key) = plan
                .items
                .iter()
                .find(|i| i.necessity == Necessity::Required && i.kind != CheckKind::Requirement)
                .map(|i| i.key.clone())
            else {
                assert_eq!(
                    self.confirm(task_id, plan.version, "requirement", "tried it"),
                    DecisionOutcome::Recorded
                );
                return;
            };
            assert!(matches!(
                self.adjust(task_id, plan.version, &key, "not this time"),
                AdjustOutcome::Adjusted { .. }
            ));
        }
    }

    fn results(&self) -> Vec<(String, u32, TaskOutcome, Option<u32>, bool)> {
        self.verification
            .task_results(&self.workspace_id)
            .unwrap()
            .tasks
            .into_iter()
            .map(|t| {
                (
                    t.task_id,
                    t.run_count,
                    t.outcome,
                    t.plan_version,
                    t.ended_with_gaps,
                )
            })
            .collect()
    }
}

#[test]
fn every_task_of_the_workspace_is_counted_once_by_its_verification_never_by_its_runs() {
    let s = service();
    let empty = s.verification.task_results(&s.workspace_id).unwrap();
    assert_eq!(empty.workspace_id, s.workspace_id);
    assert!(empty.tasks.is_empty());

    let running = s.run("r1");
    let bare = s.bare_run(&s.workspace_id, "r2", None);
    s.finish("r2");
    let gaps = s.run("r3");
    s.finish("r3");
    assert_eq!(s.end(&gaps, 1, "ship it"), DecisionOutcome::Recorded);
    let passed = s.run("r4");
    s.finish("r4");
    s.pass(&passed);
    let first = s
        .store
        .lock()
        .unwrap()
        .runs()
        .unwrap()
        .into_iter()
        .find(|r| r.id == "r4")
        .unwrap();
    s.bare_run(&s.workspace_id, "r5", Some(&first));
    s.finish("r5");

    let elsewhere = tempfile::tempdir().unwrap();
    let other = s
        .store
        .lock()
        .unwrap()
        .register_workspace(elsewhere.path().to_str().unwrap())
        .unwrap()
        .id;
    s.bare_run(&other, "r6", None);

    let plan_version = |task: &str| {
        s.store
            .lock()
            .unwrap()
            .latest_plan(task)
            .unwrap()
            .map(|p| p.version)
    };
    assert_eq!(
        s.results(),
        [
            (running.clone(), 1, TaskOutcome::InProgress, Some(1), false),
            (bare.task_id.clone(), 1, TaskOutcome::NoPlan, None, false),
            (gaps.clone(), 1, TaskOutcome::Unverified, Some(1), true),
            (
                passed.clone(),
                2,
                TaskOutcome::Passed,
                plan_version(&passed),
                false
            ),
        ],
        "one entry per task of this workspace, in the order they were accepted"
    );

    s.project.write("src/app.js", "export const app = 3;\n");
    assert_eq!(
        s.results()[3].2,
        TaskOutcome::Unverified,
        "a pass whose evidence no longer applies is not counted as a pass"
    );
}

#[test]
fn a_task_outcome_follows_its_report_and_an_active_run_holds_it_open() {
    let report = |conclusion| VerifyReport {
        plan_version: 1,
        conclusion,
        items: vec![],
        gaps: vec![],
        unsaved: vec![],
        judged_at: 1,
    };
    assert_eq!(task_outcome(false, None), TaskOutcome::NoPlan);
    assert_eq!(task_outcome(true, None), TaskOutcome::InProgress);
    assert_eq!(
        task_outcome(true, Some(&report(Conclusion::Passed))),
        TaskOutcome::InProgress
    );
    assert_eq!(
        task_outcome(false, Some(&report(Conclusion::Passed))),
        TaskOutcome::Passed
    );
    assert_eq!(
        task_outcome(false, Some(&report(Conclusion::Failed))),
        TaskOutcome::Failed
    );
    assert_eq!(
        task_outcome(false, Some(&report(Conclusion::Unverified))),
        TaskOutcome::Unverified
    );
}

/// 评审 S4（票 119）：tape 的汇总行是 `# pass  3`（两个空格，见 tape `lib/results.js`）。
#[test]
fn tape_summaries_are_read_as_tape_writes_them() {
    let passed = "TAP version 13\n# adds\nok 1 should be equal\nok 2 should be equal\nok 3 should be truthy\n\n1..3\n# tests 3\n# pass  3\n\n# ok\n\n";
    let failed = "TAP version 13\n# adds\nok 1 should be equal\nnot ok 2 should be equal\n  ---\n    operator: equal\n  ...\nok 3 should be truthy\n\n1..3\n# tests 3\n# pass  2\n# fail  1\n\n";
    let tape = |exit, output| {
        classify(
            CheckKind::Test,
            Necessity::Required,
            Some(ReportFormat::Tap),
            &exited(exit),
            Some(output),
        )
    };

    assert_eq!(
        tape(0, passed),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::Tap, 3, 0, 0)
        }
    );
    assert_eq!(
        tape(1, failed),
        CheckOutcome::AssertionFailed {
            detail: "1 个用例失败（Tap，共 3）".into()
        }
    );
}

/// 评审 S5（票 119）：一条命令跑了几次 `node --test`（`a && b`、`pnpm -r test`），每段汇总都完整。
#[test]
fn several_complete_summaries_in_one_output_add_up() {
    let two = "✔ a\nℹ tests 3\nℹ suites 0\nℹ pass 3\nℹ fail 0\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\n\
               ✔ b\nℹ tests 2\nℹ suites 0\nℹ pass 2\nℹ fail 0\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\n";

    assert_eq!(
        classify(
            CheckKind::Test,
            Necessity::Required,
            Some(ReportFormat::NodeTest),
            &exited(0),
            Some(two)
        ),
        CheckOutcome::Passed {
            counts: counts(ReportFormat::NodeTest, 5, 0, 0)
        }
    );
}

/// 评审 D1（票 119，2026-11-26 用户裁定）：残缺汇总里已经看到失败时判失败；没看到失败的残缺汇总仍是缺口
/// （`a_truncated_report_is_a_gap_without_test_counts`）。
#[test]
fn a_truncated_report_that_already_shows_a_failure_is_a_failure() {
    for (name, output) in [
        (
            "node spec summary cut after fail",
            "✖ adds\nℹ tests 10\nℹ suites 0\nℹ pass 3\nℹ fail 1\n",
        ),
        (
            "tap points short of the plan",
            "TAP version 13\n1..5\nok 1 - adds\nnot ok 2 - removes\n",
        ),
        (
            "jest counts short of the total",
            "Tests:       1 failed, 3 passed, 10 total\n",
        ),
    ] {
        let outcome = classify(
            CheckKind::Test,
            Necessity::Required,
            None,
            &exited(1),
            Some(output),
        );
        assert!(
            matches!(&outcome, CheckOutcome::AssertionFailed { detail }
                if detail.starts_with("1 个用例失败") && detail.contains("不完整")),
            "{name}: {outcome:?}"
        );
        assert_eq!(conclusion(&outcome, &[]), Conclusion::Failed, "{name}");
    }
}

impl Service {
    fn manifest_calls(&self) -> usize {
        self.verification
            .manifest_calls
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 为指定 Run 记下一份已通过的检查证据（捕获此刻真实磁盘清单），用于验证有证据时的漂移检测与缓存复用。
    fn record_passing_check(&self, run_id: &str, task_id: &str, item_key: &str, command: &str) {
        let (plan_id, root) = {
            let store = self.store.lock().unwrap();
            let plan = store.latest_plan(task_id).unwrap().unwrap();
            let root = registered_root(
                &store,
                &self.workspace_id,
                self.project.root.to_str().unwrap(),
            )
            .unwrap();
            (plan.plan_id, root)
        };
        let captured = manifest(&root);
        let blob = self
            .blobs
            .put(&serde_json::to_vec(&captured).unwrap(), "application/json")
            .unwrap();
        let inputs = InputManifest {
            blob_id: blob.id().to_owned(),
            files: captured.files.len() as u32,
            unreadable: captured.unreadable,
        };
        let call_id = {
            let mut store = self.store.lock().unwrap();
            let req_id = format!("{run_id}-req");
            let model_call_id = format!("{run_id}-call");
            store.inject_failure_for_test(&format!(
                "INSERT OR IGNORE INTO model_request VALUES ('{req_id}', '{run_id}', 1, 'agent', 1);
                 INSERT INTO tool_call_proposal VALUES ('{run_id}', '{model_call_id}', '{req_id}');"
            ));
            let id = store
                .register_tool_call(&crate::store::NewToolCall {
                    run_id,
                    provider_call_id: &format!("{model_call_id}|fc"),
                    model_call_id: &model_call_id,
                    tool: "bash",
                    command,
                    workspace_root: self.project.root.to_str().unwrap(),
                    executor: "executionSupervisor",
                    proposed_by: &req_id,
                })
                .unwrap();
            let output = self.blobs.put(b"ok\n", "text/plain").unwrap();
            store
                .finish_tool_call(
                    &id,
                    &crate::store::ToolCallEnd {
                        git_effects: None,
                        state: &crate::store::ToolEnd::Exited {
                            exit_code: 0,
                            signal: None,
                        },
                        output: Some(&output),
                        stop_requested: false,
                        host_stop: None,
                        process: None,
                    },
                )
                .unwrap();
            id
        };
        let environment = CheckEnvironment {
            variables: vec![],
            tools: vec![],
        };
        let result = CheckResult {
            outcome: CheckOutcome::Passed { counts: None },
            conclusion: Conclusion::Passed,
            changed_during: vec![],
            created_during: vec![],
            problems: vec![],
        };
        self.store
            .lock()
            .unwrap()
            .record_check(&NewCheck {
                tool_call_id: &call_id,
                plan_id: &plan_id,
                item_key,
                necessity: Necessity::Required,
                cwd: self.project.root.to_str().unwrap(),
                environment: &environment,
                inputs_blob: &blob,
                inputs: &inputs,
                unsaved: &[],
                started_at: 10,
                ended_at: 20,
                result: &result,
            })
            .unwrap();
    }
}

/// 票 140：没有任何检查证据与需求确认时跳过全工作区 `manifest` 扫描；存在检查或确认时照常检测漂移，
/// 且 `task_results` 在共享同一根目录的多个任务间只扫一次磁盘并复用缓存。
#[test]
fn unverified_plans_skip_manifest_walks_while_verified_plans_still_detect_drift() {
    let s = service();
    let task1 = s.run("r1");
    let view1 = s.now();
    let report1 = view1.report.unwrap();
    assert_eq!(report1.conclusion, Conclusion::Unverified);
    assert!(report1.gaps.contains(&"requirement".to_owned()));
    assert!(report1.gaps.contains(&"script:test".to_owned()));
    assert_eq!(
        s.manifest_calls(),
        0,
        "an unverified plan with 0 checks and 0 confirmations must not hash the workspace"
    );

    s.finish("r1");
    let task2 = s.run("r2");
    s.finish("r2");
    let _active_task = s.run("r3");
    let unverified_results = s.results();
    assert_eq!(
        unverified_results.iter().map(|r| r.2).collect::<Vec<_>>(),
        [
            TaskOutcome::Unverified,
            TaskOutcome::Unverified,
            TaskOutcome::InProgress,
        ]
    );
    assert_eq!(
        s.manifest_calls(),
        0,
        "task_results with only unverified/active tasks must not hash the workspace"
    );

    // 仅存在检查证据（0 确认）时仍须运行 manifest 并检测磁盘漂移。
    s.finish("r3");
    let check_task = s.run("r4");
    s.finish("r4");
    s.record_passing_check("r4", &check_task, "script:test", "pnpm run test");

    let before_check_view = s.manifest_calls();
    let check_view = s.now();
    assert_eq!(
        s.manifest_calls() - before_check_view,
        1,
        "a task with check evidence must scan the workspace manifest"
    );
    let test_item_before = check_view
        .report
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.item_key == "script:test")
        .unwrap();
    assert!(
        !test_item_before
            .stale
            .iter()
            .any(|r| r.contains("src/drift.js")),
        "{test_item_before:?}"
    );

    s.project
        .write("src/drift.js", "export const drifted = 1;\n");
    let before_drift_view = s.manifest_calls();
    let drift_view = s.now();
    assert_eq!(s.manifest_calls() - before_drift_view, 1);
    let test_item_after = drift_view
        .report
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.item_key == "script:test")
        .unwrap();
    assert!(
        test_item_after
            .stale
            .iter()
            .any(|r| r.contains("src/drift.js")),
        "check evidence must still detect file drift: {test_item_after:?}"
    );

    // task1 与 task2 均获得确认（与 check_task 共用同一工作区根）：task_results 只应扫描磁盘 1 次。
    s.pass(&task1);
    s.pass(&task2);
    let before_results = s.manifest_calls();
    let results = s.results();
    assert_eq!(
        s.manifest_calls() - before_results,
        1,
        "task_results must cache and reuse one manifest walk across tasks sharing the same root"
    );
    assert_eq!(
        results[0].2,
        TaskOutcome::Passed,
        "task1 confirmed after drift"
    );
    assert_eq!(
        results[1].2,
        TaskOutcome::Passed,
        "task2 confirmed after drift"
    );
    assert_eq!(
        results[2].2,
        TaskOutcome::Unverified,
        "r3 remained unverified"
    );
    assert_eq!(results[3].2, TaskOutcome::Unverified, "check_task drifted");

    // 再次改动文件后，同一缓存扫描让 task1 与 task2 一并失效。
    s.project
        .write("src/drift.js", "export const drifted = 2;\n");
    let before_stale_results = s.manifest_calls();
    let stale_results = s.results();
    assert_eq!(s.manifest_calls() - before_stale_results, 1);
    assert_eq!(stale_results[0].2, TaskOutcome::Unverified);
    assert_eq!(stale_results[1].2, TaskOutcome::Unverified);
}

/// 票 140：`verification_view` 计算最近 Run 的改动影响时先释放 `Mutex<CoreStore>` 再做内存基线／结果 diff。
#[test]
fn verification_view_releases_core_store_lock_before_impact_diffing() {
    let s = service();
    let _task = s.run("r1");
    let batch = {
        let mut store = s.store.lock().unwrap();
        let batch = store.begin_change_batch("r1").unwrap();
        let baseline =
            crate::baseline::capture(&s.project.root, &Redactor::default(), &s.blobs, &|_| {})
                .unwrap();
        store
            .record_baseline(&batch, s.project.root.to_str().unwrap(), &baseline)
            .unwrap();
        batch
    };
    s.project.write("src/changed.js", "export const x = 1;\n");
    s.store
        .lock()
        .unwrap()
        .release_change_batches("r1")
        .unwrap();
    crate::review::record_result(&s.store, &s.blobs, &batch, &Redactor::default()).unwrap();

    let store = s.store.clone();
    let probed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let probed_flag = probed.clone();
    let _ = s.verification.before_impact_diff.set(Box::new(move || {
        probed_flag.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            store.try_lock().is_ok(),
            "CoreStore mutex must be released before verification impact BTreeMap diffing"
        );
    }));

    let view = s.now();
    assert!(
        probed.load(std::sync::atomic::Ordering::SeqCst),
        "before_impact_diff probe must run during verification_view"
    );
    let test_sel = view
        .selection
        .iter()
        .find(|item| item.item_key == "script:test")
        .unwrap();
    assert!(
        test_sel.selected,
        "code change in settled batch must select script:test: {test_sel:?}"
    );
}

/// 票 148 Seam ①：跨 Workspace Task（Turn 1 Repo A → Turn 2 Repo B）的 Verification 对齐：
/// - 项目级 `view_for` 与 `task_results_for` 准确返回最新目标 Workspace、保留两根证据且不互相覆盖；
/// - 切到 Repo B 后，Repo A 的检查证据不误复用为 Repo B 通过（标明目标工作目录已切换），且不拦截 Repo B 跑检查；
/// - Repo A 证据的问题条目仍按 Repo A 的磁盘与草稿核对，并携带 Repo A 的 `workspace_id` / `workspace_label`。
#[tokio::test]
async fn cross_workspace_task_verification_aligns_plans_evidence_problems_and_project_task_results()
{
    let mut s = service();
    let tc_dir = tempfile::tempdir().unwrap();
    let area = s.store.lock().unwrap().area().clone();
    let toolchain = crate::test_support::registered_toolchain(
        tc_dir.path(),
        &area,
        &tc_dir.path().join("exec"),
        &s.store,
    )
    .await;
    s.verification = Verification::new(s.store.clone(), s.blobs.clone(), toolchain);
    let repo_b = sample();
    repo_b.write(
        "package.json",
        r#"{"scripts":{"test":"node --test","build":"node build.js"}}"#,
    );
    repo_b.write("src/b.js", "export const b = 1;\n");

    let project_id = s
        .store
        .lock()
        .unwrap()
        .workspaces()
        .unwrap()
        .into_iter()
        .find(|w| w.id == s.workspace_id)
        .unwrap()
        .project_id;
    let home = tempfile::tempdir().unwrap();
    let protected =
        crate::workspace::ProtectedDirs::new(home.path(), s.store.lock().unwrap().area().root());
    let root_b = crate::workspace::check(&repo_b.root, &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_b, ..
    } = s
        .store
        .lock()
        .unwrap()
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("repo B must be added to project");
    };

    let register_call = |run_id: &str, root: &str, command: &str, exit_code: i32| -> String {
        let mut store = s.store.lock().unwrap();
        let req_id = format!("{run_id}-req");
        let model_call_id = format!("{run_id}-call");
        store.inject_failure_for_test(&format!(
            "INSERT OR IGNORE INTO model_request VALUES ('{req_id}', '{run_id}', 1, 'agent', 1);
             INSERT INTO tool_call_proposal VALUES ('{run_id}', '{model_call_id}', '{req_id}');"
        ));
        let id = store
            .register_tool_call(&crate::store::NewToolCall {
                run_id,
                provider_call_id: &format!("{model_call_id}|fc"),
                model_call_id: &model_call_id,
                tool: "bash",
                command,
                workspace_root: root,
                executor: "executionSupervisor",
                proposed_by: &req_id,
            })
            .unwrap();
        let output = s.blobs.put(b"check output\n", "text/plain").unwrap();
        store
            .finish_tool_call(
                &id,
                &crate::store::ToolCallEnd {
                    git_effects: None,
                    state: &crate::store::ToolEnd::Exited {
                        exit_code,
                        signal: None,
                    },
                    output: Some(&output),
                    stop_requested: false,
                    host_stop: None,
                    process: None,
                },
            )
            .unwrap();
        id
    };
    let current_env = || {
        let (_, tools) = s.verification.toolchain.checked_execution().unwrap();
        CheckEnvironment {
            variables: vec![],
            tools: super::tool_lines(&tools),
        }
    };

    // Turn 1 在 Repo A：发现计划并跑出一条含定位问题的失败检查。
    s.project.write("src/a.js", "export const a = 1;\n");
    let task_id = s.run("r1-a");
    let cmd_a = s
        .store
        .lock()
        .unwrap()
        .latest_plan(&task_id)
        .unwrap()
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.key == "script:test")
        .unwrap()
        .command
        .unwrap();
    let fail_out = "src/a.js:1:1: error TS2322: broken in repo A\nnot ok 1 - repo A test\n";
    let started_a = super::start(
        &s.store,
        &s.blobs,
        "r1-a",
        &s.workspace_id,
        s.project.root.to_str().unwrap(),
        &cmd_a,
        current_env(),
    )
    .unwrap()
    .expect("matched script:test in repo A");
    let call_a = register_call("r1-a", s.project.root.to_str().unwrap(), &cmd_a, 1);
    super::finish(
        &s.store,
        started_a,
        &call_a,
        CheckExecution::Exited {
            exit_code: 1,
            signal: None,
        },
        Some(fail_out),
    );
    s.finish("r1-a");

    // Turn 2 续作同一 Task 到 Repo B。
    let r1_detail = s.store.lock().unwrap().run_detail("r1-a").unwrap().unwrap();
    let draft_b = super::draft(
        &s.store,
        &repo_b.root,
        Some(&task_id),
        "continue in repo B",
        &Redactor::default(),
    )
    .unwrap();
    let r2 = s.bare_run(&ws_b.id, "r2-b", Some(&r1_detail.run));
    super::save(&s.store, &r2.task_id, &r2.turn_id, &draft_b);
    let cmd_b = s
        .store
        .lock()
        .unwrap()
        .latest_plan(&task_id)
        .unwrap()
        .unwrap()
        .items
        .into_iter()
        .find(|i| i.key == "script:test")
        .unwrap()
        .command
        .unwrap();

    // 切到 Repo B 后（Repo B 尚未跑测试）：项目级 view 应显示 Repo B 目标，
    // Repo A 的旧证据因目标工作目录已切换而失效，且问题条目仍指向 Repo A 且状态为 Current。
    let before_b_check = s
        .verification
        .view_for(Some(&project_id), None, None)
        .unwrap()
        .expect("project view exists");
    assert_eq!(before_b_check.task_id, task_id);
    assert_eq!(
        before_b_check.workspace_id.as_deref(),
        Some(ws_b.id.as_str())
    );
    let test_judge = before_b_check
        .report
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.item_key == "script:test")
        .unwrap();
    assert_eq!(test_judge.conclusion, Conclusion::Unverified);
    assert!(
        test_judge
            .stale
            .iter()
            .any(|reason| reason.contains("目标工作目录已切换")),
        "expected workspace switch staleness: {:?}",
        test_judge.stale
    );
    assert_eq!(before_b_check.problems.len(), 1);
    assert_eq!(
        before_b_check.problems[0].workspace_id.as_deref(),
        Some(s.workspace_id.as_str())
    );
    assert_eq!(
        before_b_check.problems[0].state,
        ProblemState::Current,
        "Repo A problem must be checked against Repo A disk, not Repo B"
    );

    // 在 Repo B 运行 script:test（门控绝不被 Repo A 的证据挡住）并通过。
    let started_b = super::start(
        &s.store,
        &s.blobs,
        "r2-b",
        &ws_b.id,
        &ws_b.root_path,
        &cmd_b,
        current_env(),
    )
    .unwrap()
    .expect("repo B check is not held by repo A evidence");
    let call_b = register_call("r2-b", &ws_b.root_path, &cmd_b, 0);
    super::finish(
        &s.store,
        started_b,
        &call_b,
        CheckExecution::Exited {
            exit_code: 0,
            signal: None,
        },
        Some(
            "ℹ tests 1\nℹ suites 0\nℹ pass 1\nℹ fail 0\nℹ cancelled 0\nℹ skipped 0\nℹ todo 0\nℹ duration_ms 10.0\n",
        ),
    );
    s.finish("r2-b");

    let after_b_check = s
        .verification
        .view_for(Some(&project_id), None, None)
        .unwrap()
        .unwrap();
    // 两个 Workspace 的最新 script:test 证据均保留，互不覆盖。
    assert_eq!(after_b_check.latest.len(), 2);
    assert!(
        after_b_check
            .latest
            .iter()
            .any(|e| e.workspace_id.as_deref() == Some(s.workspace_id.as_str()))
    );
    assert!(
        after_b_check
            .latest
            .iter()
            .any(|e| e.workspace_id.as_deref() == Some(ws_b.id.as_str()))
    );
    // Repo B 的 script:test 结论为通过。
    let b_judge = after_b_check
        .report
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.item_key == "script:test")
        .unwrap();
    assert_eq!(b_judge.conclusion, Conclusion::Passed);
    assert_eq!(b_judge.evidence.as_deref(), Some(call_b.as_str()));

    // 项目级 task_results 只计该跨根 Task 一次，run_count == 2，并列出两个涉及的工作目录。
    let results = s
        .verification
        .task_results_for(Some(&project_id), None)
        .unwrap();
    assert_eq!(results.project_id.as_deref(), Some(project_id.as_str()));
    assert_eq!(results.tasks.len(), 1);
    assert_eq!(results.tasks[0].task_id, task_id);
    assert_eq!(results.tasks[0].run_count, 2);
    assert_eq!(
        results.tasks[0].workspace_labels.as_ref().map(Vec::len),
        Some(2)
    );
}
