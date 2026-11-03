//! 宿主与每 Run 执行监督器之间的控制通道（票 21 星形拓扑）。每帧一行 JSON。
//!
//! 宿主拉起监督器时经环境变量交付 socket 路径、一次性 token 与 Run 身份；监督器连接后先发
//! [`SupervisorFrame::Hello`]，宿主回 [`SupervisorCommand::Welcome`] 或 [`SupervisorCommand::Rejected`]。
//! 之后宿主发 [`SupervisorCommand::Exec`]／[`SupervisorCommand::Kill`]，监督器以同一 `exec_id` 回报结果。
//! 控制通道结束时，监督器终止仍在运行的命令并退出。监督器不持有任何凭证。

use serde::{Deserialize, Serialize};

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
    /// 以 `/bin/bash -c <command>` 在 `cwd` 执行；环境只有 `env`（不继承监督器自身环境）。
    Exec {
        exec_id: u64,
        command: String,
        cwd: String,
        env: Vec<(String, String)>,
    },
    /// 终止该命令的整个进程组。
    Kill {
        exec_id: u64,
    },
}
