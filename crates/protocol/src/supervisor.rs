//! 宿主与每 Run 执行监督器之间的控制通道（票 21 星形拓扑）。每帧一行 JSON。
//!
//! 宿主拉起监督器时经环境变量交付 socket 路径、一次性 token 与 Run 身份；监督器连接后先发
//! [`SupervisorFrame::Hello`]，宿主回 [`SupervisorCommand::Welcome`] 或 [`SupervisorCommand::Rejected`]。
//! 之后宿主发 [`SupervisorCommand::Exec`]／[`SupervisorCommand::Stop`]，监督器以同一 `exec_id` 回报命令进程的
//! 身份（[`SupervisorFrame::Started`]）与结果。控制通道结束时，监督器强制终止仍在运行的命令并退出。
//! 监督器不持有任何凭证。
//!
//! 结果分开回报实际退出（组长的退出码或信号）与收束（[`ProcessCollection`]，票 59）：命令的进程组是声明的收束
//! 范围，组长退出、发出信号都不等于组里已没有运行中的成员。
//!
//! 交互进程（票 64）用 [`SupervisorCommand::Spawn`] 启动，之后以同一 `exec_id` 交付输入、尺寸与停止；输出按读到的
//! 顺序流式回报，不在结果里合并。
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
    /// 命令进程已启动：组长（其 pid 即命令的进程组号）与它的启动时刻（微秒；读不到时为 None）。
    Started {
        exec_id: u64,
        leader: u32,
        started_micros: Option<u64>,
    },
    /// 命令已结束；`output` 是合并的 stdout／stderr（按写出顺序，UTF-8 有损解码）。`exit` 为组长的退出；
    /// 收束到期组长仍未退出时为 None。`collection` 是其进程组的收束结果。
    Finished {
        exec_id: u64,
        exit: Option<ExecExit>,
        output: String,
        collection: ProcessCollection,
    },
    /// 命令未能启动。
    StartFailed { exec_id: u64, detail: String },
    /// 交互进程（[`SupervisorCommand::Spawn`]）写出的一段字节，按读到的顺序（票 64）。
    Output {
        exec_id: u64,
        stream: OutputStream,
        data: Vec<u8>,
    },
    /// 交互进程已结束：组长的实际退出（收束到期组长仍未退出时为 None）与其进程组的收束结果。输出已经由
    /// [`SupervisorFrame::Output`] 全部交出（之后不再有）。
    Exited {
        exec_id: u64,
        exit: Option<ExecExit>,
        collection: ProcessCollection,
    },
    /// 进程组已收到挂起信号（`SIGSTOP`；票 174）：仅反映对已核实进程组发信号成功的观察事实，不承诺冻结脱离进程组的后代。
    Suspended { exec_id: u64 },
    /// 进程组已收到继续信号（`SIGCONT`；票 174）：仅反映对已核实进程组发信号成功的观察事实。
    Resumed { exec_id: u64 },
    /// 对宿主 [`SupervisorCommand::Ping`] 的高优心跳应答（票 175）：附当前仍在追踪的活跃 `exec_id` 列表。
    Pong {
        seq: u64,
        connection_epoch: u64,
        active_execs: Vec<u64>,
    },
    /// 脱离监督器在 `jobs/<16-hex>.sock` 接受同 UID 连接后发出的首帧协议宣告，供宿主识别版本及旧协议兼容只停止通道（票 176）。
    DetachHello {
        job_id: String,
        protocol_version: u32,
    },
    /// 单作业监督器已绑定脱离 socket 并写入凭证摘要，宿主据此将 `detach_stage` 从 `staged` 推进至 `armed`（票 176）。
    DetachReady {
        job_id: String,
        supervisor_pid: u32,
        supervisor_started_micros: Option<u64>,
        protocol_version: u32,
    },
    /// 单作业监督器无法进入崩溃脱离态（如 `sun_path` 超限或目标路径冲突；票 176）。
    DetachFailed { job_id: String, detail: String },
    /// 宿主经已验真脱离监督器完成认证后返回的权威运行态、离线缓冲输出与自然退出／收束事实（票 176）。
    Reattached {
        job_id: String,
        exec_id: u64,
        leader: u32,
        started_micros: Option<u64>,
        alive: bool,
        suspended: bool,
        exit: Option<ExecExit>,
        collection: Option<ProcessCollection>,
        buffered_output: Vec<BufferedChunk>,
        dropped_bytes: u64,
        tx_id: String,
    },
    /// 脱离重连凭证或事务校验失败（票 176）。
    ReattachRejected { job_id: String, detail: String },
    /// 监督器已退役旧重连 token 摘要并确认本次轮换事务完成（票 176）。
    TokenRotationCommitted { job_id: String, tx_id: String },
}

/// 宿主离线期间由单作业脱离监督器在有界环形缓冲中保留的一段输出（票 176）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BufferedChunk {
    pub stream: OutputStream,
    pub data: Vec<u8>,
}

/// 交互进程输出的来源（票 64、票 10）：没有伪终端时 stdout 与 stderr 分开；有伪终端时只有一条终端字节流，
/// 不能拆回两条。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OutputStream {
    Stdout,
    Stderr,
    Terminal,
}

/// 伪终端尺寸（行、列）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TermSize {
    pub rows: u16,
    pub cols: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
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
    /// 停止该命令：先请整个进程组协作退出，`grace_ms` 毫秒后仍有运行中的成员再强制终止；尚未启动的不再启动。
    /// 若进程组此刻处于挂起态：`force_if_suspended == true`（写入保护进程）直接 `SIGKILL` 且绝不发 `SIGCONT`；
    /// `false`（非写入保护进程）在同控制代次下发 `SIGTERM + SIGCONT` 协作收束，宽限期满升 `SIGKILL`（票 174）。
    Stop {
        exec_id: u64,
        grace_ms: u64,
        #[serde(default)]
        force_if_suspended: bool,
    },
    /// 挂起已声明且核实身份的进程组（`SIGSTOP`；票 174），保留资源占用。
    Suspend {
        exec_id: u64,
    },
    /// 继续已挂起的进程组（`SIGCONT`；票 174）。
    Resume {
        exec_id: u64,
    },
    /// 交互进程（票 64）：与 Exec 同一授权、Seatbelt 边界与进程组收束，但输入输出持续交换。`terminal` 有尺寸时
    /// 在一个新的伪终端里运行（标准输入输出都是它，输出为一条终端字节流）；没有时标准输入、stdout、stderr
    /// 是三条管道。输出以 [`SupervisorFrame::Output`] 流式回报，结束时回报 [`SupervisorFrame::Exited`]。
    Spawn {
        exec_id: u64,
        command: ProcessCommand,
        cwd: String,
        env: Vec<(String, String)>,
        grant: ExecutionGrant,
        terminal: Option<TermSize>,
    },
    /// 写给该交互进程标准输入的字节；`close`：随后关闭标准输入（没有伪终端时即 EOF）。
    Input {
        exec_id: u64,
        data: Vec<u8>,
        close: bool,
    },
    /// 调整该交互进程伪终端的尺寸（没有伪终端时忽略）。
    Resize {
        exec_id: u64,
        size: TermSize,
    },
    /// 宿主高优单向心跳探针（票 175）：监督器须经高优通道立即回发 [`SupervisorFrame::Pong`]。
    Ping {
        seq: u64,
        sent_monotonic_ms: u64,
        connection_epoch: u64,
    },
    /// 为专属单作业监督器启用崩溃脱离存续（票 176）：绑定 `listen_socket`（0600），记录凭证摘要与离线到期墙钟上限。
    EnableDetachOnCrash {
        job_id: String,
        listen_socket: String,
        token_sha256: String,
        generation: u64,
        grant_expires_at_ms: Option<u64>,
    },
    /// 主动退出前先撤销崩溃脱离存续（票 176）：移除脱离监听并恢复控制通道 EOF 停止语义。
    DisableDetachOnCrash {
        job_id: String,
    },
    /// 宿主重启后向已验真脱离监督器发起两段式重连与 token 轮换提交（票 176）；`stop_only` 为真时执行受控停止并回报收束。
    Reattach {
        job_id: String,
        token: String,
        next_token_sha256: String,
        next_generation: u64,
        tx_id: String,
        stop_only: bool,
    },
    /// 宿主已持久化新 token 后通知监督器退役旧 token 摘要（票 176）。
    CommitTokenRotation {
        job_id: String,
        tx_id: String,
    },
}

/// Shell 是用户终端输入；Program 由宿主构造，程序与参数直接交给 OS，不经 shell。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProcessCommand {
    Shell { script: String },
    Program { program: String, args: Vec<String> },
}

/// 命令进程组的收束结果（票 59）。只有组里已没有运行中的成员才算收束。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProcessCollection {
    /// 组里已没有运行中的成员；`forced`：宽限期满后强制终止过。
    Collected { forced: bool },
    /// 无法确认已收束：仍有运行中的成员（`running`）、成员无法查看，或进程身份无法核对。默认保留依赖它的资源。
    /// 宿主可另记用户裁定解除具体 Workspace 写入占用（票 72-A），仍保留本项 Pending，不冒充 OS 已核对；监督器不产生用户裁定。
    Pending { running: Vec<u32>, detail: String },
}

/// 宿主为一条命令下发的有效授权（票 25 文件与网络边界）：监督器据此生成 deny-default 的 Seatbelt profile。
/// 只含路径、服务名与端口，不含秘密；也作为该 ToolCall 的授权事实记入核心库。系统路径的只读执行、
/// loopback 与 Unix socket 的拒绝由 profile 固定，不在授权里；`listen` 是其中唯一的本机例外。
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
    /// 本机监听例外（票 25、票 65）：方向为入站，允许在这些 loopback 端口上 listen 并接受连接。只由宿主为
    /// 开发服务器的实例写入，随实例的 profile 固定、随实例结束失效；没有时为空（旧记录读回也为空）。
    #[serde(default)]
    pub listen: Vec<u16>,
}
