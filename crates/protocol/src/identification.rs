//! 项目识别的跨进程视图数据（票 144；规格 141 §1.4、票 22 Q4）。
//!
//! 识别结果是只读扫描 Workspace 清单与目录结构得出的可重建派生视图：
//! - 绝不执行任何项目脚本，永不写入 Project Memory；
//! - 每项已识别事实均附带 `{ value, sourceFile, identifiedAt }`；
//! - 清单损坏、超预算截断与非 TS/JS 生态的「未识别」均如实呈现，绝不猜测。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Workspace 识别归属的生态分类（票 22 Q4：初版只承诺 TS/JS 生态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ProjectEcosystem {
    /// TS/JS 生态（存在 `package.json`、JS 锁文件、`tsconfig.json` 或 `jsconfig.json`）。
    TsJs,
    /// 非 TS/JS 生态（仅报告语言占比与 Git 远端；框架与包管理器明确显示「未识别」）。
    Other,
}

/// 单条带来源文件与识别时间的识别事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IdentifiedFact {
    pub value: String,
    pub source_file: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// `package.json#scripts` 中的一条脚本（仅读取，绝不执行）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IdentifiedScript {
    pub name: String,
    /// 脚本命令原文（即该项的 `value`）。
    pub value: String,
    pub source_file: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// 经 `git2` 只读配置读取到的 Git 远端（不启动 `git` 进程）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IdentifiedGitRemote {
    pub name: String,
    /// 远端 URL（即该项的 `value`）。
    pub value: String,
    pub source_file: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// 包管理器识别结果（与 `turn_context`、`verification/plan` 共用唯一判定来源）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PackageManagerFact {
    /// 已识别（来自 `package.json#packageManager` 或单一包管理器的锁文件）。
    Identified {
        /// 规范名称：`npm`、`pnpm`、`yarn` 或 `bun`。
        value: String,
        /// 来源文件（`package.json` 或锁文件名）。
        source_file: String,
        /// 来自 `package.json#packageManager` 时保留声明原文（如 `pnpm@12.16.1`）。
        declared: Option<String>,
        /// 来自锁文件判定时的锁文件列表。
        lockfiles: Vec<String>,
        /// 识别时刻（UTC 毫秒）。
        #[ts(type = "number")]
        identified_at: i64,
    },
    /// 多种包管理器的锁文件并存，无法确定（不猜测）。
    Ambiguous {
        lockfiles: Vec<String>,
        source_file: String,
        reason: String,
        /// 识别时刻（UTC 毫秒）。
        #[ts(type = "number")]
        identified_at: i64,
    },
    /// 未识别（非 TS/JS 生态，或缺少 `packageManager` 字段与锁文件；不猜测）。
    Unidentified {
        /// 识别时刻（UTC 毫秒）。
        #[ts(type = "number")]
        identified_at: i64,
    },
}

/// 语言占比目录扫描因预算上限而截断的原因（票 23 默认：≤ 20,000 文件、≤ 5 秒）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ScanTruncation {
    FileLimit,
    TimeLimit,
}

/// 语言占比中的一项语言统计。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LanguageShare {
    /// 语言名称（即该项的 `value`）。
    pub value: String,
    /// 该语言命中的文件数。
    #[ts(type = "number")]
    pub files: u64,
    /// 在已归类语言文件中的千分比（0..=1000，例如 625 表示 62.5%）。
    pub permille: u32,
    pub source_file: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// 按扩展名统计的语言占比与扫描预算结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LanguageBreakdown {
    /// 本次实际扫描的普通文件总数（含未归入已知语言的扩展名）。
    #[ts(type = "number")]
    pub scanned_files: u64,
    /// 归入已知语言的文件总数（作为 `permille` 分母）。
    #[ts(type = "number")]
    pub recognized_files: u64,
    /// 按文件数降序、语言名升序排列的语言占比。
    pub languages: Vec<LanguageShare>,
    /// 超出扫描预算时标注截断原因；未超限时为 None。
    pub truncated: Option<ScanTruncation>,
    /// 本次扫描使用的文件数预算上限。
    #[ts(type = "number")]
    pub max_files: u64,
    /// 本次扫描使用的时间预算上限（毫秒）。
    #[ts(type = "number")]
    pub max_duration_ms: u64,
    /// 遍历过程中因权限等原因无法读取的条目数。
    #[ts(type = "number")]
    pub unreadable_entries: u64,
    pub source_file: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// 读取或解析某个清单／配置时遇到的明确失败原因（如 `package.json` 非法 JSON）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct IdentificationIssue {
    pub source_file: String,
    pub reason: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
}

/// 单个活动 Workspace 的识别结果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WorkspaceIdentificationStatus {
    /// 目录可用并已完成只读识别。
    Identified {
        ecosystem: ProjectEcosystem,
        package_name: Option<Box<IdentifiedFact>>,
        scripts: Vec<IdentifiedScript>,
        frameworks: Vec<IdentifiedFact>,
        package_manager: Box<PackageManagerFact>,
        js_configs: Vec<IdentifiedFact>,
        runtime_constraints: Vec<IdentifiedFact>,
        git_remotes: Vec<IdentifiedGitRemote>,
        languages: Box<LanguageBreakdown>,
        issues: Vec<IdentificationIssue>,
    },
    /// 目录此刻不可用（沿用 `workspace::directory_state()` 判定）；未读取磁盘。
    Unavailable {
        problem: crate::app::DirectoryProblem,
    },
}

/// 项目内一个活动（未移除）Workspace 的只读识别摘要。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceIdentification {
    pub workspace_id: String,
    pub root_path: String,
    /// 可读目录名（末级目录名，回退原路径）。
    pub label: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
    pub status: WorkspaceIdentificationStatus,
}

/// 项目的只读识别结果（覆盖该项目全部未移除的活动 Workspace）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIdentification {
    pub project_id: String,
    pub project_name: String,
    /// 识别时刻（UTC 毫秒）。
    #[ts(type = "number")]
    pub identified_at: i64,
    pub workspaces: Vec<WorkspaceIdentification>,
}
