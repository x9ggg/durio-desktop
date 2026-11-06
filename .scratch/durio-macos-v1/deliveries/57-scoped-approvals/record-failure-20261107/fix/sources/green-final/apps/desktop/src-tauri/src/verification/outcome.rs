//! 检查结果的分类、结论与输出中可定位问题的提取（纯函数）。
//!
//! 报告解析只认 TAP、`node --test` 的 spec 汇总、vitest 与 jest 的文本汇总（票 12 默认值）；其他输出只有退出码作
//! 依据。分类只描述这一次执行能支持什么：exit 0 不证明需求覆盖，零用例、必需项跳过、缺输出与基础设施失败都不是
//! 通过；项目输出只影响这一份证据的分类，不改变计划、权限或验收规则。

use std::path::Path;
use std::sync::LazyLock;

use durio_protocol::verification::{
    CheckExecution, CheckKind, CheckOutcome, Conclusion, LocatedProblem, Necessity, ReportFormat,
    TestCounts,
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
static TAP_SUMMARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^# (tests|pass|fail|cancelled|skip|skipped|todo) (\d+)\s*$").unwrap()
});
static TAP_POINT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(not )?ok \d+\b(.*)$").unwrap());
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

/// 按执行事实与输出分类；`output` 为 None 表示没有输出可读。
pub fn classify(
    kind: CheckKind,
    necessity: Necessity,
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
        } => by_output(kind, necessity, *exit_code, &plain(output.unwrap_or(""))),
    }
}

fn by_output(kind: CheckKind, necessity: Necessity, exit: i32, text: &str) -> CheckOutcome {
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
    if let Some(counts) = counts(text) {
        return by_counts(necessity, exit, counts);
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

/// 输出中的测试汇总；没有可识别的汇总时为 None。
fn counts(text: &str) -> Option<TestCounts> {
    summary(&NODE_SUMMARY, text, ReportFormat::NodeTest)
        .or_else(|| summary(&TAP_SUMMARY, text, ReportFormat::Tap))
        .or_else(|| tap_points(text))
        .or_else(|| segments(&VITEST, text, ReportFormat::Vitest))
        .or_else(|| segments(&JEST, text, ReportFormat::Jest))
}

/// `名称 数目` 形式的汇总行（node spec 与 TAP 注释）。
fn summary(pattern: &Regex, text: &str, format: ReportFormat) -> Option<TestCounts> {
    let mut found = false;
    let (mut tests, mut passed, mut failed, mut skipped) = (None, 0, 0, 0);
    for capture in pattern.captures_iter(text) {
        let n: u32 = capture[2].parse().ok()?;
        found = true;
        match &capture[1] {
            "tests" => tests = Some(n),
            "pass" => passed += n,
            "fail" | "cancelled" => failed += n,
            _ => skipped += n,
        }
    }
    found.then(|| TestCounts {
        format,
        passed,
        failed,
        skipped,
        total: tests.unwrap_or(passed + failed + skipped),
    })
}

/// 没有汇总注释的 TAP：顶层的 `ok`／`not ok` 行，`# SKIP`／`# TODO` 计为跳过。
fn tap_points(text: &str) -> Option<TestCounts> {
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
    Some(TestCounts {
        format: ReportFormat::Tap,
        passed,
        failed,
        skipped,
        total: passed + failed + skipped,
    })
}

/// vitest 的 `Tests  1 failed | 2 passed (3)` 与 jest 的 `Tests: 1 failed, 2 passed, 3 total`。
fn segments(pattern: &Regex, text: &str, format: ReportFormat) -> Option<TestCounts> {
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
    Some(TestCounts {
        format,
        passed,
        failed,
        skipped,
        total: capture[2].parse().ok()?,
    })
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
