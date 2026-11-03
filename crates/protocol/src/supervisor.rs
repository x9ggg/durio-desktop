//! 宿主与每 Run 执行监督器之间的控制通道（票 21 星形拓扑）。每帧一行 JSON。
//!
//! 宿主拉起监督器时经环境变量交付 socket 路径、一次性 token 与 Run 身份；监督器连接后先发
//! [`SupervisorFrame::Hello`]，宿主回 [`SupervisorCommand::Welcome`] 或 [`SupervisorCommand::Rejected`]。
//! 之后宿主发 [`SupervisorCommand::Exec`]／[`SupervisorCommand::Kill`]，监督器以同一 `exec_id` 回报结果。
//! 控制通道结束时，监督器终止仍在运行的命令并退出。监督器不持有任何凭证。
//!
//! 每条 Exec 带宿主为它下发的有效授权（[`ExecutionGrant`]，票 25、票 55）：监督器据此生成 Seatbelt profile，
//! 只经 `/usr/bin/sandbox-exec` 启动命令；没有不带边界的执行方式。

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const ENV_SUPERVISOR_SOCKET: &str = "DURIO_SUPERVISOR_SOCKET";
/// 宿主为本次拉起铸造的一次性 token；只用于握手，不下传给命令。
pub const ENV_SUPERVISOR_TOKEN: &str = "DURIO_SUPERVISOR_TOKEN";
pub const ENV_SUPERVISOR_RUN: &str = "DURIO_SUPERVISOR_RUN";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SupervisorFrame {
    Hello {
        protocol_version: u32,
        run_id: String,
        token: String,
    },
    /// 命令已结束；`output` 是合并的 stdout／stderr（按写出顺序，UTF-8 有损解码）。
    Finished {
        exec_id: u64,
        exit: ExecExit,
        output: String,
    },
    /// 命令未能启动。
    StartFailed { exec_id: u64, detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExecExit {
    Code { code: i32 },
    Signal { signal: i32 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SupervisorCommand {
    Welcome,
    Rejected {
        detail: String,
    },
    /// 在 `grant` 生成的 Seatbelt profile 内以 `/bin/bash -c <command>` 在 `cwd` 执行；环境只有 `env`
    /// （不继承监督器自身环境）。
    Exec {
        exec_id: u64,
        command: String,
        cwd: String,
        env: Vec<(String, String)>,
        grant: ExecutionGrant,
    },
    /// 终止该命令的整个进程组。
    Kill {
        exec_id: u64,
    },
}

/// 宿主为一条命令下发的有效授权（票 25 文件与网络边界）：监督器据此生成 deny-default 的 Seatbelt profile。
/// 只含路径与服务名，不含秘密；也作为该 ToolCall 的授权事实记入核心库。系统路径的只读执行、
/// loopback 与 Unix socket 的拒绝由 profile 固定，不在授权里。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionGrant {
    /// 读写（含其下内容）：Workspace 根、执行侧数据区的替代 home 与本 Run 临时目录、工具链要求的字面路径。
    pub read_write: Vec<String>,
    /// 只读＋执行（含其下内容）：登记的工具链资源。
    pub read_only: Vec<String>,
    /// 用户真实主目录：其下除授予的路径外一概不可见，元数据也不例外。
    pub home: String,
    /// 禁区：即使位于上面的放行范围内也拒绝读写（应用数据区与其中的控制 socket、凭证库）。
    pub denied: Vec<String>,
    /// mach-lookup 例外（平台服务名）。
    pub mach_services: Vec<String>,
}
