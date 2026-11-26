//! 检查结果的分类、结论与输出中可定位问题的提取（纯函数）。
//!
//! 报告解析只认 TAP、`node --test` 的 spec 汇总、vitest 与 jest 的文本汇总（票 12 默认值）；认不出框架的命令只有
//! 退出码作依据。汇总自相矛盾、或认得出框架却没有汇总时，输出不完整，记为缺口而不推算用例数（票 119）。分类只描述这一次执行能支持什么：exit 0 不证明需求覆盖，零用例、必需项跳过、缺输出与基础设施失败都不是
//! 通过；项目输出只影响这一份证据的分类，不改变计划、权限或验收规则。

use std::path::Path;
use std::sync::LazyLock;

use durio_protocol::verification::{
    CheckExecution, CheckKind, CheckOutcome, Conclusion, LocatedProblem, Necessity, PlanItem,
    ReportFormat, TestCounts,
};
use regex::Regex;

/// 每份证据至多记下的问题数。
const PROBLEM_LIMIT: usize = 500;

/// 说明是运行环境而不是被测代码出了问题的输出。
const INFRASTRUCTURE_MARKERS: [&str; 10] = [
    "command not found",
    "Missing script",
    "ERR_PNPM_NO_SCRIPT",
    "Cannot find module",
    "MODULE_NOT_FOUND",
    "ENOTFOUND",
    "ECONNREFUSED",
    "EAI_AGAIN",
    "EACCES",
    "Operation not permitted",
];
/// 测试框架说没有找到任何用例。
const ZERO_MARKERS: [&str; 2] = ["No test files found", "No tests found"];

static ANSI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1b\[[0-9;]*[A-Za-z]").unwrap());
static NODE_SUMMARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^ℹ (tests|pass|fail|cancelled|skipped|todo) (\d+)\s*$").unwrap()
});
/// tape 在名称后补空格对齐（`# pass  3`）。
static TAP_SUMMARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^# (tests|pass|fail|cancelled|skip|skipped|todo) +(\d+)\s*$").unwrap()
});
static TAP_POINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(not )?ok \d+\b(.*)$").unwrap());
static TAP_PLAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^1\.\.(\d+)").unwrap());
/// 命令里的框架：独立的 `vitest`／`jest`／`tap`／`tape` 程序名（可带路径），或带 `--test` 的 `node`。
static FRAMEWORK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?:^|[\s/"'])(vitest|jest|tap|tape|node)(?:$|[\s"';&|])([^;&|]*)"#).unwrap()
});
static VITEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*Tests\s+(.*)\((\d+)\)\s*$").unwrap());
static JEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^Tests:\s+(.*?)(\d+) total\s*$").unwrap());
static SEGMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+) (failed|passed|skipped|todo)").unwrap());
static LOCATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?P<path>[^\s:()'"`]+\.[A-Za-z0-9]+)(?:\((?P<l1>\d+),(?P<c1>\d+)\)|:(?P<l2>\d+)(?::(?P<c2>\d+))?)(?P<rest>.*)$"#,
    )
    .unwrap()
});
static STYLISH_ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+(\d+):(\d+)\s+(.*?)\s*$").unwrap());

/// 条目实际运行的命令属于哪个可解析的框架；认不出时为 None（只看退出码）。
/// 发现的命令看 package.json 里它运行的那条脚本；调整过的命令只看它自己。
pub fn expected_report(item: &PlanItem) -> Option<ReportFormat> {
    let mut texts: Vec<&str> = item.command.iter().map(String::as_str).collect();
    if item.adjustment.as_ref().is_none_or(|a| a.command.is_none()) {
        texts.extend(
            item.sources
                .iter()
                .filter(|s| s.label.starts_with(super::plan::SCRIPT_SOURCE))
                .map(|s| s.excerpt.as_str()),
        );
    }
    texts.iter().find_map(|text| {
        FRAMEWORK.captures_iter(text).find_map(|c| match &c[1] {
            "vitest" => Some(ReportFormat::Vitest),
            "jest" => Some(ReportFormat::Jest),
            "tap" | "tape" => Some(ReportFormat::Tap),
            _ => c[2]
                .split_whitespace()
                .any(|arg| arg == "--test")
                .then_some(ReportFormat::NodeTest),
        })
    })
}

/// 按执行事实与输出分类；`output` 为 None 表示没有输出可读。`expected` 是命令所属的可解析框架（[`expected_report`]）。
pub fn classify(
    kind: CheckKind,
    necessity: Necessity,
    expected: Option<ReportFormat>,
    execution: &CheckExecution,
    output: Option<&str>,
) -> CheckOutcome {
    let infrastructure = |detail| CheckOutcome::InfrastructureFailed { detail };
    match execution {
        CheckExecution::NotStarted { detail } => infrastructure(format!("命令未执行：{detail}")),
        CheckExecution::Unknown { detail } => infrastructure(format!("结局未知：{detail}")),
        CheckExecution::Exited {
            exit_code,
            signal: Some(signal),
        } => infrastructure(format!("被信号 {signal} 终止（退出码 {exit_code}）")),
        CheckExecution::Exited {
            exit_code,
            signal: None,
        } => by_output(
            kind,
            necessity,
            expected,
            *exit_code,
            &plain(output.unwrap_or("")),
        ),
    }
}

fn by_output(
    kind: CheckKind,
    necessity: Necessity,
    expected: Option<ReportFormat>,
    exit: i32,
    text: &str,
) -> CheckOutcome {
    if exit == 126 || exit == 127 {
        return CheckOutcome::InfrastructureFailed {
            detail: format!(
                "命令无法执行或找不到（退出码 {exit}）：{}",
                first_line(text)
            ),
        };
    }
    if let Some(marker) = ZERO_MARKERS.iter().find(|m| text.contains(*m)) {
        return CheckOutcome::ZeroTests {
            detail: format!("测试框架报告「{marker}」"),
        };
    }
    match counts(text) {
        Some(Ok(counts)) => by_counts(necessity, exit, counts),
        // 残缺的汇总里已经看到失败：失败本身是可靠的局部结论（票 119，2026-11-26 用户裁定）。
        Some(Err((found, detail))) if found.failed > 0 => CheckOutcome::AssertionFailed {
            detail: format!("{} 个用例失败；{detail}", found.failed),
        },
        Some(Err((_, detail))) => CheckOutcome::MissingOutput { detail },
        None => without_report(kind, expected, exit, text),
    }
}

/// 没有可解析的报告：认得出框架时 exit 0 也是缺口；认不出时只看退出码。
fn without_report(
    kind: CheckKind,
    expected: Option<ReportFormat>,
    exit: i32,
    text: &str,
) -> CheckOutcome {
    if let (Some(format), 0) = (expected, exit) {
        return CheckOutcome::MissingOutput {
            detail: format!(
                "退出码 0，但输出里没有可解析的 {format:?} 汇总（报告不完整）：不判通过，不推算用例数"
            ),
        };
    }
    if text.trim().is_empty() {
        return silent(kind, exit);
    }
    if exit == 0 {
        return CheckOutcome::Passed { counts: None };
    }
    match INFRASTRUCTURE_MARKERS.iter().find(|m| text.contains(*m)) {
        Some(marker) => CheckOutcome::InfrastructureFailed {
            detail: format!("退出码 {exit}，输出含「{marker}」：{}", first_line(text)),
        },
        None => CheckOutcome::AssertionFailed {
            detail: format!("退出码 {exit}；没有可解析的报告，按退出码判为失败"),
        },
    }
}

fn by_counts(necessity: Necessity, exit: i32, counts: TestCounts) -> CheckOutcome {
    if counts.failed > 0 {
        return CheckOutcome::AssertionFailed {
            detail: format!(
                "{} 个用例失败（{:?}，共 {}）",
                counts.failed, counts.format, counts.total
            ),
        };
    }
    if counts.total == 0 {
        return CheckOutcome::ZeroTests {
            detail: format!("报告（{:?}）中执行的用例为 0", counts.format),
        };
    }
    if exit != 0 {
        return CheckOutcome::InfrastructureFailed {
            detail: format!("报告没有失败用例，但退出码为 {exit}：框架或运行环境出错"),
        };
    }
    if counts.skipped > 0 && necessity == Necessity::Required {
        return CheckOutcome::RequiredSkip {
            skipped: counts.skipped,
        };
    }
    CheckOutcome::Passed {
        counts: Some(counts),
    }
}

/// 没有任何输出：失败时分不清原因；测试没有输出时无法确认执行了什么。其他检查成功时本来就可能不输出。
fn silent(kind: CheckKind, exit: i32) -> CheckOutcome {
    if exit != 0 {
        return CheckOutcome::MissingOutput {
            detail: format!("退出码 {exit} 且没有任何输出：无法区分断言失败与基础设施失败"),
        };
    }
    if kind == CheckKind::Test {
        return CheckOutcome::MissingOutput {
            detail: "退出码 0 但没有任何输出：无法确认执行了哪些测试".into(),
        };
    }
    CheckOutcome::Passed { counts: None }
}

/// 条件结论：只有没有失败、且检查期间被测输入没有变化时才是通过；输入变了时失败也不能归到某个版本。
pub fn conclusion(outcome: &CheckOutcome, changed_during: &[String]) -> Conclusion {
    match outcome {
        _ if !changed_during.is_empty() => Conclusion::Unverified,
        CheckOutcome::Passed { .. } => Conclusion::Passed,
        CheckOutcome::AssertionFailed { .. } => Conclusion::Failed,
        _ => Conclusion::Unverified,
    }
}

fn plain(text: &str) -> String {
    ANSI.replace_all(text, "").into_owned()
}

fn first_line(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("")
}

// —— 报告 ——

/// 输出中的测试汇总；没有可识别的汇总时为 None，汇总不完整（各项合计与总数不符、TAP 流没走到计划）时为 Err，
/// 连同残缺汇总里已经读到的数目。
fn counts(text: &str) -> Option<Result<TestCounts, (TestCounts, String)>> {
    let (found, expected) = summary(&NODE_SUMMARY, text, ReportFormat::NodeTest)
        .or_else(|| summary(&TAP_SUMMARY, text, ReportFormat::Tap))
        .or_else(|| tap_points(text))
        .or_else(|| segments(&VITEST, text, ReportFormat::Vitest))
        .or_else(|| segments(&JEST, text, ReportFormat::Jest))?;
    let sum = found.passed + found.failed + found.skipped;
    Some(match expected {
        Some(total) if total == sum => Ok(found),
        Some(total) => {
            let detail = format!(
                "{:?} 报告不完整：总数 {total}，各项合计 {sum}，输出可能被截断；不推算用例数",
                found.format
            );
            Err((found, detail))
        }
        None => {
            let detail = format!(
                "{:?} 报告不完整：没有计划行，输出可能被截断；不推算用例数",
                found.format
            );
            Err((found, detail))
        }
    })
}

/// `名称 数目` 形式的汇总行（node spec 与 TAP 注释）。一条命令跑了几次框架时每段汇总都计入。
/// 连同报告声明的总数（没有 `tests` 行时为各项合计）。
fn summary(pattern: &Regex, text: &str, format: ReportFormat) -> Option<(TestCounts, Option<u32>)> {
    let mut found = false;
    let (mut tests, mut passed, mut failed, mut skipped) = (None, 0, 0, 0);
    for capture in pattern.captures_iter(text) {
        let n: u32 = capture[2].parse().ok()?;
        found = true;
        match &capture[1] {
            "tests" => tests = Some(tests.unwrap_or(0) + n),
            "pass" => passed += n,
            "fail" | "cancelled" => failed += n,
            _ => skipped += n,
        }
    }
    let sum = passed + failed + skipped;
    found.then(|| {
        let total = tests.unwrap_or(sum);
        (
            TestCounts {
                format,
                passed,
                failed,
                skipped,
                total,
            },
            Some(total),
        )
    })
}

/// 没有汇总注释的 TAP：顶层的 `ok`／`not ok` 行，`# SKIP`／`# TODO` 计为跳过。
/// 连同计划行 `1..N` 声明的数目（没有计划行时为 None）。
fn tap_points(text: &str) -> Option<(TestCounts, Option<u32>)> {
    if !text.contains("TAP version") {
        return None;
    }
    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    for capture in TAP_POINT.captures_iter(text) {
        let directive = capture[2].to_uppercase();
        if directive.contains("# SKIP") || directive.contains("# TODO") {
            skipped += 1;
        } else if capture.get(1).is_some() {
            failed += 1;
        } else {
            passed += 1;
        }
    }
    let plan = TAP_PLAN.captures(text).and_then(|c| c[1].parse().ok());
    Some((
        TestCounts {
            format: ReportFormat::Tap,
            passed,
            failed,
            skipped,
            total: passed + failed + skipped,
        },
        plan,
    ))
}

/// vitest 的 `Tests  1 failed | 2 passed (3)` 与 jest 的 `Tests: 1 failed, 2 passed, 3 total`。
/// 连同报告声明的总数。
fn segments(
    pattern: &Regex,
    text: &str,
    format: ReportFormat,
) -> Option<(TestCounts, Option<u32>)> {
    let capture = pattern.captures(text)?;
    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    for segment in SEGMENT.captures_iter(&capture[1]) {
        let n: u32 = segment[1].parse().ok()?;
        match &segment[2] {
            "failed" => failed += n,
            "passed" => passed += n,
            _ => skipped += n,
        }
    }
    let total = capture[2].parse().ok()?;
    Some((
        TestCounts {
            format,
            passed,
            failed,
            skipped,
            total,
        },
        Some(total),
    ))
}

// —— 可定位的问题 ——

/// 输出中能定位到 `root` 内现有文件:行的问题，按出现顺序去重：`路径(行,列)`、`路径:行[:列]`，以及 eslint stylish
/// （单独一行文件路径，其下缩进的 `行:列  消息`）。`root` 之外或不存在的文件不列入。
pub fn located(root: &Path, output: &str) -> Vec<LocatedProblem> {
    let text = plain(output);
    let mut found: Vec<LocatedProblem> = Vec::new();
    let mut stylish: Option<String> = None;
    for line in text.lines() {
        let problem = location(root, line).or_else(|| stylish_item(stylish.clone()?, line));
        match problem {
            Some(problem) if !found.contains(&problem) => found.push(problem),
            Some(_) => {}
            None => stylish = in_root(root, line.trim()),
        }
        if found.len() >= PROBLEM_LIMIT {
            break;
        }
    }
    found
}

fn stylish_item(path: String, line: &str) -> Option<LocatedProblem> {
    let item = STYLISH_ITEM.captures(line)?;
    Some(LocatedProblem {
        path,
        line: item[1].parse().ok()?,
        column: item[2].parse().ok(),
        message: item[3].to_owned(),
    })
}

fn location(root: &Path, line: &str) -> Option<LocatedProblem> {
    let capture = LOCATION.captures(line)?;
    let path = in_root(root, &capture["path"])?;
    let number = |a: &str, b: &str| capture.name(a).or_else(|| capture.name(b));
    let message = capture["rest"].trim_start_matches([':', '-', ' ', '\t']);
    Some(LocatedProblem {
        path,
        line: number("l1", "l2")?.as_str().parse().ok()?,
        column: number("c1", "c2").and_then(|c| c.as_str().parse().ok()),
        message: message.trim_end().to_owned(),
    })
}

/// `root` 内现有普通文件的相对路径（解析链接后仍须在 `root` 内）。
fn in_root(root: &Path, path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    let real = root.join(path).canonicalize().ok()?;
    let relative = real.strip_prefix(root).ok()?.to_string_lossy().into_owned();
    real.is_file().then_some(relative)
}
