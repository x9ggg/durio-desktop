//! durio 跨进程协议类型。Rust 是唯一定义处，TS 类型由 `gen-ts` 生成到 `packages/protocol`。
//!
//! - [`control`]：宿主与 Gateway 之间的控制通道（Unix socket 上的 NDJSON 帧）。
//! - [`app`]：宿主经 Tauri 命令／事件交给 UI 的视图数据。
//! - [`supervisor`]：宿主与每 Run 执行监督器之间的控制通道（两端都是 Rust，不生成 TS）。

pub mod app;
pub mod control;
pub mod supervisor;

/// 控制通道协议版本；握手要求双方精确相等（票 21 启动序列 ④）。
pub const PROTOCOL_VERSION: u32 = 6;

/// 控制通道上一帧的线上形式：一行 JSON（NDJSON）。
pub fn frame_line<T: serde::Serialize>(frame: &T) -> Vec<u8> {
    let mut line = serde_json::to_vec(frame).expect("协议帧可序列化");
    line.push(b'\n');
    line
}

/// 生成 `packages/protocol/src/index.ts` 的全部内容：常量与类型声明，单文件、无相互 import。
pub fn typescript() -> String {
    use ts_rs::{Config, TS};

    fn decl<T: TS>(cfg: &Config) -> String {
        let docs = T::docs().unwrap_or_default();
        format!("{docs}export {}\n", T::decl(cfg))
    }

    let cfg = Config::new();
    let constants = [
        ("PROTOCOL_VERSION", PROTOCOL_VERSION.to_string()),
        ("ENV_SOCKET", format!("{:?}", control::ENV_SOCKET)),
        ("ENV_TOKEN", format!("{:?}", control::ENV_TOKEN)),
        ("ENV_INSTANCE", format!("{:?}", control::ENV_INSTANCE)),
        (
            "EVENT_GATEWAY_STATUS",
            format!("{:?}", app::EVENT_GATEWAY_STATUS),
        ),
        ("EVENT_RUN_CHANGED", format!("{:?}", app::EVENT_RUN_CHANGED)),
        ("EVENT_RUN_OUTPUT", format!("{:?}", app::EVENT_RUN_OUTPUT)),
        ("EVENT_FILE_WATCH", format!("{:?}", app::EVENT_FILE_WATCH)),
        ("EVENT_BUFFER_GATE", format!("{:?}", app::EVENT_BUFFER_GATE)),
        ("PI_SDK_PROVIDER", format!("{:?}", control::PI_SDK_PROVIDER)),
    ];
    let mut out =
        String::from("// 由 crates/protocol 生成，勿手改；更新请运行 `pnpm protocol:gen`。\n\n");
    for (name, value) in constants {
        out.push_str(&format!("export const {name} = {value};\n"));
    }
    for d in [
        decl::<control::GatewayFrame>(&cfg),
        decl::<control::RunEvent>(&cfg),
        decl::<control::RequestedAccess>(&cfg),
        decl::<control::AccessAction>(&cfg),
        decl::<control::Capabilities>(&cfg),
        decl::<control::AgentProvider>(&cfg),
        decl::<control::RunOutcome>(&cfg),
        decl::<control::ProviderStage>(&cfg),
        decl::<control::HostFrame>(&cfg),
        decl::<control::RunContext>(&cfg),
        decl::<control::InstructionText>(&cfg),
        decl::<control::PriorTurn>(&cfg),
        decl::<control::RunModel>(&cfg),
        decl::<control::ToolExecResult>(&cfg),
        decl::<control::ToolOutputRef>(&cfg),
        decl::<control::ToolOutputHeader>(&cfg),
        decl::<control::RejectReason>(&cfg),
        decl::<app::GatewayStatusUpdate>(&cfg),
        decl::<app::GatewayStatus>(&cfg),
        decl::<app::GatewayFailure>(&cfg),
        decl::<app::Workspace>(&cfg),
        decl::<app::WorkspaceView>(&cfg),
        decl::<app::DirectoryState>(&cfg),
        decl::<app::DirectoryProblem>(&cfg),
        decl::<app::OpenWorkspace>(&cfg),
        decl::<app::NotOpenedReason>(&cfg),
        decl::<app::OpenFile>(&cfg),
        decl::<app::OpenedFile>(&cfg),
        decl::<app::FileVersion>(&cfg),
        decl::<app::FileContent>(&cfg),
        decl::<app::TextEncoding>(&cfg),
        decl::<app::LineEnding>(&cfg),
        decl::<app::ReadOnly>(&cfg),
        decl::<app::LargeLimit>(&cfg),
        decl::<app::FileRefusal>(&cfg),
        decl::<app::FileProblem>(&cfg),
        decl::<app::SaveFile>(&cfg),
        decl::<app::SaveOutcome>(&cfg),
        decl::<app::SaveConflict>(&cfg),
        decl::<app::CheckFile>(&cfg),
        decl::<app::DiskState>(&cfg),
        decl::<app::SaveAs>(&cfg),
        decl::<app::SaveAsOutcome>(&cfg),
        decl::<app::FileWatchEvent>(&cfg),
        decl::<app::ResyncCause>(&cfg),
        decl::<app::WatchState>(&cfg),
        decl::<app::EntryKind>(&cfg),
        decl::<app::TreeEntry>(&cfg),
        decl::<app::ListDirectory>(&cfg),
        decl::<app::FileOperation>(&cfg),
        decl::<app::FileOperationOutcome>(&cfg),
        decl::<app::UnreadablePath>(&cfg),
        decl::<app::ListFiles>(&cfg),
        decl::<app::SearchQuery>(&cfg),
        decl::<app::SearchOutcome>(&cfg),
        decl::<app::FileMatches>(&cfg),
        decl::<app::TextMatch>(&cfg),
        decl::<app::SearchStats>(&cfg),
        decl::<app::SearchLimit>(&cfg),
        decl::<app::BufferDraft>(&cfg),
        decl::<app::RecoveredDraft>(&cfg),
        decl::<app::DraftContent>(&cfg),
        decl::<app::GateChoice>(&cfg),
        decl::<app::GateFile>(&cfg),
        decl::<app::GateDecision>(&cfg),
        decl::<app::BufferGateEvent>(&cfg),
        decl::<app::BufferGateRequest>(&cfg),
        decl::<app::StartupReport>(&cfg),
        decl::<app::PreviousExit>(&cfg),
        decl::<app::StoreStartup>(&cfg),
        decl::<app::IntegrityCheck>(&cfg),
        decl::<app::SchemaChange>(&cfg),
        decl::<app::PreMigrationSnapshot>(&cfg),
        decl::<app::RunChanged>(&cfg),
        decl::<app::RunOutputUpdate>(&cfg),
        decl::<app::RunReadiness>(&cfg),
        decl::<app::IsolationCheck>(&cfg),
        decl::<app::ModelServiceView>(&cfg),
        decl::<app::ModelSettings>(&cfg),
        decl::<app::SavedModelSettings>(&cfg),
        decl::<app::CredentialProblem>(&cfg),
        decl::<app::CredentialState>(&cfg),
        decl::<app::ModelSource>(&cfg),
        decl::<app::ActiveModel>(&cfg),
        decl::<app::ModelSettingsView>(&cfg),
        decl::<app::ModelSettingsField>(&cfg),
        decl::<app::SaveModelSettings>(&cfg),
        decl::<app::NotSavedReason>(&cfg),
        decl::<app::TurnSubmission>(&cfg),
        decl::<app::AttachmentRequest>(&cfg),
        decl::<app::RunAcceptance>(&cfg),
        decl::<app::RunSummary>(&cfg),
        decl::<app::RunStopRequest>(&cfg),
        decl::<app::StopAnswer>(&cfg),
        decl::<app::RunPause>(&cfg),
        decl::<app::RunControlKind>(&cfg),
        decl::<app::RunControlOutcome>(&cfg),
        decl::<app::RunControlView>(&cfg),
        decl::<app::RunControlAnswer>(&cfg),
        decl::<app::RunStatus>(&cfg),
        decl::<app::RunFailureStage>(&cfg),
        decl::<app::RunDetail>(&cfg),
        decl::<app::TurnView>(&cfg),
        decl::<app::ContextItem>(&cfg),
        decl::<app::ContextRole>(&cfg),
        decl::<app::LineRange>(&cfg),
        decl::<app::ContextState>(&cfg),
        decl::<app::ProviderBinding>(&cfg),
        decl::<app::ModelRequestView>(&cfg),
        decl::<app::AttemptView>(&cfg),
        decl::<app::AttemptState>(&cfg),
        decl::<app::ToolCallView>(&cfg),
        decl::<app::ToolCallState>(&cfg),
        decl::<supervisor::ExecutionGrant>(&cfg),
        decl::<supervisor::ProcessCollection>(&cfg),
        decl::<app::GrantedAccess>(&cfg),
        decl::<app::AccessSource>(&cfg),
        decl::<app::ApprovalView>(&cfg),
        decl::<app::ApprovalResource>(&cfg),
        decl::<app::ApprovalState>(&cfg),
        decl::<app::ApprovalDecision>(&cfg),
        decl::<app::ApprovalAnswer>(&cfg),
        decl::<app::WorkspaceRules>(&cfg),
        decl::<app::WorkspaceRuleView>(&cfg),
        decl::<app::ChangeBatchView>(&cfg),
        decl::<app::ChangeBatchState>(&cfg),
        decl::<app::BaselineView>(&cfg),
        decl::<app::ProtectionExclusion>(&cfg),
        decl::<app::ExclusionRule>(&cfg),
        decl::<app::ProtectionGap>(&cfg),
        decl::<app::GapReason>(&cfg),
        decl::<app::ObjectVersion>(&cfg),
        decl::<app::DiskObject>(&cfg),
        decl::<app::ChangeKind>(&cfg),
        decl::<app::ChangeSource>(&cfg),
        decl::<app::AcceptScope>(&cfg),
        decl::<app::Acceptance>(&cfg),
        decl::<app::ReviewState>(&cfg),
        decl::<app::ReviewFile>(&cfg),
        decl::<app::BatchResult>(&cfg),
        decl::<app::BatchReview>(&cfg),
        decl::<app::DiffSide>(&cfg),
        decl::<app::NotTextReason>(&cfg),
        decl::<app::FileDiff>(&cfg),
        decl::<app::ShownFile>(&cfg),
        decl::<app::AcceptChanges>(&cfg),
        decl::<app::AcceptOutcome>(&cfg),
        decl::<app::StaleFile>(&cfg),
        decl::<app::AcceptRefusal>(&cfg),
        decl::<app::ToolCallRecords>(&cfg),
        decl::<app::ModelViewRecord>(&cfg),
        decl::<app::ToolKind>(&cfg),
        decl::<app::ToolSource>(&cfg),
        decl::<app::ToolCandidate>(&cfg),
        decl::<app::ToolResource>(&cfg),
        decl::<app::ToolchainDiscovery>(&cfg),
        decl::<app::LoginPathProbe>(&cfg),
        decl::<app::UnusableTool>(&cfg),
        decl::<app::ToolProblem>(&cfg),
        decl::<app::ToolchainView>(&cfg),
        decl::<app::ExecutionBasis>(&cfg),
        decl::<app::RegisteredTool>(&cfg),
        decl::<app::ToolCheck>(&cfg),
        decl::<app::CommandLineTools>(&cfg),
        decl::<app::RegisterToolchain>(&cfg),
        decl::<app::NotRegisteredReason>(&cfg),
        decl::<app::AttemptUsage>(&cfg),
        decl::<app::ReportedUsage>(&cfg),
        decl::<app::AttemptRecords>(&cfg),
        decl::<app::RequestRecord>(&cfg),
        decl::<app::ResponseRecord>(&cfg),
        decl::<app::StreamEvent>(&cfg),
    ] {
        out.push('\n');
        out.push_str(&d);
    }
    out
}
