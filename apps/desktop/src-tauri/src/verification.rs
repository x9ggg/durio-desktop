//! Verification Plan 与检查证据（票 67；票 12「验证计划与命令发现」「实际被测对象与整合」「验证证据、结果与可信范围」、
//! 票 22「问题面板」、票 60「说明文件」）。
//!
//! - 计划：每个 Turn 受理前由宿主从当前需求（该 Task 各 Turn 的输入）、Workspace 根的说明文件（`AGENTS.md`，没有时
//!   `CLAUDE.md`）、`README.md`、`package.json` 的脚本与锁文件、`tsconfig.json` 发现（[`discover`]），只读取、不运行
//!   任何项目脚本。项目文本只能为条目增加来源或把补充项提为必需，不能降低必需性、删除条目或改变权限。用户调整
//!   （[`adjust`]）成为新版本并在之后的发现中沿用。计划摘要随项目事实交给模型（[`brief`]），不要求审批。
//! - 执行：检查由 Agent 经同一 bash 工具运行（同一授权、Seatbelt、写入保护与审批）。命令与 Task 当前计划中某个
//!   未排除条目的命令相同（[`matching`]）时，宿主在交出前记下被测输入清单（[`inputs::manifest`]）、未保存缓冲与
//!   环境描述，结束后按执行事实与输出分类（[`classify`]、[`conclusion`]），连同检查期间输入的变化与可定位的问题
//!   （[`located`]）记为该 ToolCall 的检查证据。证据记不下来不影响命令本身。
//! - 选择：按最近一个 Run 的改动影响（[`select`]）。只改动文档时不选入命令检查；改动范围未确定时全部选入。
//! - 完成判断（票 68，[`judge`]）：每次读取时按当前计划的必需条目重新核对；最近的证据只在被测输入、方法、工具链与
//!   需求仍匹配、其后没有恢复时复用，否则为未验证并说明原因（这也兜住两次 Run 之间用户保存的改动——它不在任何
//!   Change Batch 里）。需求条目只有用户确认能支持。用户可以带缺口结束（不是通过，不改写结论）。
//! - 有限修复（票 68，[`repair`]）：检查交出前，宿主按 Task 累计的限额与无进展停点、相同输入上的已知结果与结局未知
//!   决定是否不运行这次复验；不运行时命令未执行，原因与下一步交还 Provider。

mod inputs;
mod judge;
mod outcome;
mod plan;
mod repair;

pub use inputs::{Manifest, drift};
use inputs::{file_version, manifest};
pub use judge::{Confirmation, Current, report, stale};
pub use outcome::{classify, conclusion, expected_report, located};
pub use plan::{Impact, adjust, brief, matching, select};
#[cfg(test)]
pub use plan::{discover, discover_with_options};
pub use repair::{GRANT as REPAIR_GRANT, held, started, state};

#[cfg(test)]
mod judgment_tests;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use durio_protocol::app::ToolCandidate;
use durio_protocol::verification::{
    AdjustOutcome, AdjustPlan, CheckEnvironment, CheckEvidence, CheckExecution, CheckKind,
    CheckResult, Conclusion, ConfirmRequirement, DecisionOutcome, EndWithGaps, ExtendRepair,
    GapAcceptance, InputManifest, PlanItem, ProblemState, RepairGrant, RepairState, TaskOutcome,
    TaskResult, TaskResults, VerificationPlan, VerificationProblem, VerificationView, VerifyReport,
};

use sha2::{Digest, Sha256};

use crate::blob_store::{BlobRef, BlobStore, hex};
use crate::redact::Redactor;
use crate::shared::now_millis;
use crate::store::{CoreStore, NewCheck, workspace_label};
use crate::toolchain::Toolchain;
use crate::workspace_files::{Directory, RegisteredRoot};

/// 受理一个 Turn 前起草的计划：条目，以及起草时读到的此前各 Turn（写入时据此核对，见
/// [`CoreStore::save_drafted_plan`]）。
pub struct Draft {
    pub items: Vec<PlanItem>,
    basis: Vec<String>,
}

/// 受理一个 Turn 前的计划条目：该 Task 的需求（此前各 Turn 的输入与这次的输入）与上一版本（沿用用户调整）。
#[cfg(test)]
pub fn draft(
    store: &Mutex<CoreStore>,
    root: &Path,
    task_id: Option<&str>,
    input: &str,
    redactor: &Redactor,
) -> Result<Draft, String> {
    draft_with_options(
        store,
        root,
        task_id,
        input,
        redactor,
        true,
        &BTreeMap::new(),
    )
}

/// 同 [`draft`]，支持按目标 Workspace 说明文件总开关与按文件覆盖开关共用单一解析入口（票 148、票 155）。
pub fn draft_with_options(
    store: &Mutex<CoreStore>,
    root: &Path,
    task_id: Option<&str>,
    input: &str,
    redactor: &Redactor,
    include_instructions: bool,
    instruction_overrides: &BTreeMap<String, bool>,
) -> Result<Draft, String> {
    let (turns, previous) = match task_id {
        None => (Vec::new(), None),
        Some(task) => {
            let store = CoreStore::lock(store)?;
            let read = || -> rusqlite::Result<_> {
                Ok((store.task_turns(task)?, store.latest_plan(task)?))
            };
            read().map_err(|e| format!("读取 Verification Plan 失败：{e}"))?
        }
    };
    let basis = turns.iter().map(|t| t.turn_id.clone()).collect();
    let requirement: Vec<plan::Requirement> = turns
        .into_iter()
        .map(|t| t.input)
        .chain(std::iter::once(input.to_owned()))
        .enumerate()
        .map(|(i, text)| (crate::store::turn_label(i), text))
        .collect();
    let previous = previous.map(|p| p.items);
    Ok(Draft {
        items: plan::discover_with_options(
            root,
            &requirement,
            previous.as_deref(),
            redactor,
            include_instructions,
            instruction_overrides,
        ),
        basis,
    })
}

/// 记下受理 `turn_id` 时发现的计划；记不下来时只报告（该 Turn 没有计划版本，界面显示为没有计划）。
pub fn save(store: &Mutex<CoreStore>, task_id: &str, turn_id: &str, draft: &Draft) {
    let saved = CoreStore::lock(store).and_then(|mut s| {
        s.save_drafted_plan(task_id, turn_id, &draft.items, &draft.basis)
            .map_err(|e| e.to_string())
    });
    if let Err(e) = saved {
        eprintln!("[durio] Task {task_id} 的 Verification Plan 没能记下：{e}");
    }
}

/// 交出前记下的检查开端：对应的计划版本与条目、cwd、环境、被测输入清单与未保存缓冲。
pub struct Started {
    plan_id: String,
    item: PlanItem,
    root: RegisteredRoot,
    environment: CheckEnvironment,
    before: Manifest,
    inputs_blob: BlobRef,
    inputs: InputManifest,
    unsaved: Vec<String>,
    started_at: i64,
}

/// 命令是 Run 所属 Task 当前计划中某个条目的命令时，记下检查开端；否则为 `Ok(None)`。计划读不到或清单存不下时
/// 也为 `Ok(None)` 并报告：命令照常执行，只是没有证据。这一检查此刻不应重跑（[`held`]）时为 `Err`（原因与下一步）：
/// 命令不执行。
pub fn start(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    run_id: &str,
    workspace_id: &str,
    root: &str,
    command: &str,
    environment: CheckEnvironment,
) -> Result<Option<Started>, String> {
    let read = || -> Result<_, String> {
        let store = CoreStore::lock(store)?;
        let plan = store.plan_for_run(run_id).map_err(|e| e.to_string())?;
        let drafts = store.drafts(workspace_id).map_err(|e| e.to_string())?;
        let root = registered_root(&store, workspace_id, root)?;
        Ok((plan, drafts, root))
    };
    let Some((plan, drafts, root)) = read()
        .map_err(|e| eprintln!("[durio] 读取 Run {run_id} 的 Verification Plan 失败：{e}"))
        .ok()
    else {
        return Ok(None);
    };
    let Some(plan) = plan else {
        return Ok(None);
    };
    let Some(item) = matching(&plan.items, command).cloned() else {
        return Ok(None);
    };
    let started_at = now_millis();
    let before = manifest(&root);
    if let Some(why) = gate(
        store,
        blobs,
        &plan,
        &item,
        workspace_id,
        &root.path,
        &before,
        &environment,
    ) {
        return Err(why);
    }
    let opening = Opening {
        plan_id: plan.plan_id,
        item,
        environment,
        before,
        started_at,
    };
    Ok(opening.keep(blobs, root, drafts))
}

/// 这一检查此刻不应重跑的原因（见 [`held`]）；读不到判断依据时不拦（只报告）。
#[expect(clippy::too_many_arguments)]
fn gate(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    plan: &VerificationPlan,
    item: &PlanItem,
    workspace_id: &str,
    root_path: &str,
    now: &Manifest,
    environment: &CheckEnvironment,
) -> Option<String> {
    let facts = Facts::read(store, &plan.task_id, workspace_id)
        .map_err(|e| eprintln!("[durio] 读取 Task {} 的修复依据失败：{e}", plan.task_id))
        .ok()?;
    let label = workspace_label(root_path);
    let current = Current {
        workspace_id: Some(workspace_id),
        workspace_label: Some(&label),
        manifest: now,
        tools: Ok(&environment.tools),
        restored: &facts.restored,
    };
    let latest = judge::pick_evidence(&facts.checks, &item.key, Some(workspace_id), |c| c);
    let stale = latest
        .map(|evidence| {
            let manifest = tested(blobs, &evidence.inputs.blob_id);
            stale(item, evidence, manifest.as_ref(), &current)
        })
        .unwrap_or_default();
    held(latest, &stale, &facts.repair)
}

/// 已决定运行的检查：保存被测输入清单，记下未保存缓冲的路径，得到检查开端。
struct Opening {
    plan_id: String,
    item: PlanItem,
    environment: CheckEnvironment,
    before: Manifest,
    started_at: i64,
}

impl Opening {
    fn keep(
        self,
        blobs: &BlobStore,
        root: RegisteredRoot,
        drafts: Vec<crate::store::StoredDraft>,
    ) -> Option<Started> {
        let Opening {
            plan_id,
            item,
            environment,
            before,
            started_at,
        } = self;
        let inputs_blob = blobs
            .put(
                &serde_json::to_vec(&before).expect("清单可序列化"),
                "application/json",
            )
            .map_err(|e| eprintln!("[durio] 被测输入清单没能保存：{e}"))
            .ok()?;
        let unsaved = drafts
            .into_iter()
            .filter_map(|d| {
                Some(
                    Path::new(&d.target)
                        .strip_prefix(&root.path)
                        .ok()?
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect();
        Some(Started {
            plan_id,
            item,
            root,
            environment,
            inputs: InputManifest {
                blob_id: inputs_blob.id().to_owned(),
                files: before.files.len() as u32,
                unreadable: before.unreadable.clone(),
            },
            before,
            inputs_blob,
            unsaved,
            started_at,
        })
    }
}

/// 判断要用的 Task 事实：检查证据（按开始时间）、修复状态、Workspace 中恢复写入过的路径与带缺口结束的记录。
struct Facts {
    checks: Vec<CheckEvidence>,
    repair: RepairState,
    restored: Vec<(String, i64)>,
    acceptances: Vec<GapAcceptance>,
}

impl Facts {
    fn read(store: &Mutex<CoreStore>, task_id: &str, workspace_id: &str) -> Result<Self, String> {
        let store = CoreStore::lock(store)?;
        let read = || -> rusqlite::Result<Self> {
            let checks = store.checks(task_id)?;
            let grants = store.repair_grants(task_id)?;
            let requests = match started(&checks) {
                Some(since) => store.model_requests_since(task_id, since)?,
                None => 0,
            };
            Ok(Self {
                repair: state(&checks, &grants, requests, now_millis()),
                restored: store.restored_paths(workspace_id)?,
                acceptances: store.gap_acceptances(task_id)?,
                checks,
            })
        };
        read().map_err(unread)
    }
}

/// Blob 中的清单；读不到或损坏时为 None（证据无法核实）。
fn tested(blobs: &BlobStore, blob_id: &str) -> Option<Manifest> {
    blobs
        .get_verified(blob_id)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
}

/// 来自同一次工具链核对的执行环境。工具和只读目录的身份一并绑定，路径相同的替换也会失效。
pub fn tool_lines(tools: &[ToolCandidate]) -> Vec<String> {
    tools
        .iter()
        .map(|tool| {
            let identity = serde_json::to_vec(tool).expect("工具身份可序列化");
            let digest = hex(&Sha256::digest(identity));
            format!(
                "{:?} {} → {} [sha256:{digest}]",
                tool.kind, tool.command, tool.real_path
            )
        })
        .collect()
}

/// 命令有结局之后：按执行事实与输出（已脱敏）分类，连同检查期间输入的变化记为该 ToolCall 的检查证据。
pub fn finish(
    store: &Mutex<CoreStore>,
    started: Started,
    tool_call_id: &str,
    execution: CheckExecution,
    output: Option<&str>,
) {
    let after = manifest(&started.root);
    let (changed_during, created_during) = drift(&started.before, &after);
    let item = &started.item;
    let outcome = classify(
        item.kind,
        item.necessity,
        expected_report(item),
        &execution,
        output,
    );
    let conclusion = if started.before.unreadable.is_empty() && after.unreadable.is_empty() {
        conclusion(&outcome, &changed_during)
    } else {
        Conclusion::Unverified
    };
    let root = Path::new(&started.root.path);
    let result = CheckResult {
        conclusion,
        outcome,
        changed_during,
        created_during,
        problems: output.map(|o| located(root, o)).unwrap_or_default(),
    };
    let check = NewCheck {
        tool_call_id,
        plan_id: &started.plan_id,
        item_key: &item.key,
        necessity: item.necessity,
        cwd: &started.root.path,
        environment: &started.environment,
        inputs_blob: &started.inputs_blob,
        inputs: &started.inputs,
        unsaved: &started.unsaved,
        started_at: started.started_at,
        ended_at: now_millis(),
        result: &result,
    };
    let recorded =
        CoreStore::lock(store).and_then(|mut s| s.record_check(&check).map_err(|e| e.to_string()));
    if let Err(e) = recorded {
        eprintln!("[durio] ToolCall {tool_call_id} 的检查证据没能记下：{e}");
    }
}

#[cfg(test)]
type ImpactDiffProbe = Box<dyn Fn() + Send + Sync>;

/// 同一批结果评估内按已登记根目录复用的磁盘清单缓存，避免同根多任务重复遍历与 SHA-256。
#[derive(Default)]
struct ManifestCache {
    entries: Vec<(RegisteredRoot, Manifest)>,
}

impl ManifestCache {
    fn get<'a>(
        &'a mut self,
        root: &RegisteredRoot,
        capture: impl FnOnce(&RegisteredRoot) -> Manifest,
    ) -> &'a Manifest {
        if let Some(index) = self.entries.iter().position(|(cached, _)| cached == root) {
            return &self.entries[index].1;
        }
        let manifest = capture(root);
        self.entries.push((root.clone(), manifest));
        &self.entries.last().expect("刚写入的清单").1
    }
}

/// 界面读取与调整计划的入口。
pub struct Verification {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
    toolchain: Arc<Toolchain>,
    #[cfg(test)]
    manifest_calls: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    before_impact_diff: std::sync::OnceLock<ImpactDiffProbe>,
}

impl Verification {
    pub fn new(
        store: Arc<Mutex<CoreStore>>,
        blobs: Arc<BlobStore>,
        toolchain: Arc<Toolchain>,
    ) -> Self {
        Self {
            store,
            blobs,
            toolchain,
            #[cfg(test)]
            manifest_calls: std::sync::atomic::AtomicUsize::new(0),
            #[cfg(test)]
            before_impact_diff: std::sync::OnceLock::new(),
        }
    }

    fn capture_manifest(&self, root: &RegisteredRoot) -> Manifest {
        #[cfg(test)]
        self.manifest_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        manifest(root)
    }

    /// Workspace 最近一个 Run 所属 Task 的 Verification；还没有 Run 时为 None。
    #[cfg(test)]
    pub fn view(&self, workspace_id: &str) -> Result<Option<VerificationView>, String> {
        self.view_for(None, Some(workspace_id), None)
    }

    /// 项目／指定 Task／单 Workspace 的 Verification（票 148 跨 Workspace Task 对齐）：
    /// - 优先按 `task_id`（若同时给出 `project_id` 则核对同项目归属）；
    /// - 否则按 `project_id` 取项目下最近一个 Run 所属 Task；
    /// - 否则按 `workspace_id` 取该 Workspace 最近一个 Run 所属 Task。
    ///
    /// 每份检查证据与其问题条目按各自来源 Workspace 核对磁盘与未保存缓冲，不跨根错配。
    pub fn view_for(
        &self,
        project_id: Option<&str>,
        workspace_id: Option<&str>,
        task_id: Option<&str>,
    ) -> Result<Option<VerificationView>, String> {
        let store = self.store()?;
        let scope = match (task_id, project_id, workspace_id) {
            (Some(task_id), project_id, _) => store
                .latest_run_scope_for_task(task_id)
                .map_err(unread)?
                .filter(|found| project_id.is_none_or(|pid| found.project_id == pid)),
            (None, Some(project_id), _) => store
                .latest_run_scope_in_project(project_id)
                .map_err(unread)?,
            (None, None, Some(workspace_id)) => store
                .latest_run_scope_in_workspace(workspace_id)
                .map_err(unread)?,
            (None, None, None) => None,
        };
        let Some(scope) = scope else {
            return Ok(None);
        };
        let root = registered_root(&store, &scope.workspace_id, &scope.workspace_root)?;
        let plan = store.latest_plan(&scope.task_id).map_err(unread)?;
        let checks = store.checks(&scope.task_id).map_err(unread)?;
        let impact_inputs = read_impact_snapshots(&store, &scope.workspace_id, &scope.run_id);

        // 收集当前目标 Workspace 与各证据所属 Workspace 的根目录及未保存草稿，锁内一次读完。
        let mut roots_by_ws: HashMap<String, RegisteredRoot> = HashMap::new();
        roots_by_ws.insert(scope.workspace_id.clone(), root.clone());
        for evidence in &checks {
            if let Some(ws_id) = &evidence.workspace_id
                && !roots_by_ws.contains_key(ws_id)
            {
                roots_by_ws.insert(
                    ws_id.clone(),
                    registered_root(&store, ws_id, &evidence.cwd)?,
                );
            }
        }
        let mut unsaved: HashSet<String> = HashSet::new();
        for ws_id in roots_by_ws.keys() {
            for draft in store.drafts(ws_id).map_err(unread)? {
                unsaved.insert(draft.target);
            }
        }
        drop(store);
        #[cfg(test)]
        if let Some(probe) = self.before_impact_diff.get() {
            probe();
        }
        let impact = match impact_inputs {
            Ok(snapshots) => Impact::Changed(
                snapshots
                    .into_iter()
                    .flat_map(|snapshot| crate::review::diff_batch_snapshot(snapshot).0)
                    .map(|c| c.path)
                    .collect(),
            ),
            Err(unknown) => unknown,
        };
        let selection = plan
            .as_ref()
            .map(|p| select(&p.items, &impact))
            .unwrap_or_default();
        let facts = Facts::read(&self.store, &scope.task_id, &scope.workspace_id)?;
        let report = plan
            .as_ref()
            .map(|plan| self.report(plan, &facts, &scope.workspace_id, &root, &unsaved))
            .transpose()?;
        let latest = latest(checks);
        let dirs: HashMap<String, Option<Directory>> = roots_by_ws
            .iter()
            .map(|(ws_id, ws_root)| (ws_id.clone(), ws_root.open().ok()))
            .collect();
        let problems = latest
            .iter()
            .flat_map(|evidence| {
                let ws_id = evidence
                    .workspace_id
                    .as_deref()
                    .unwrap_or(&scope.workspace_id);
                let ev_root = roots_by_ws
                    .get(ws_id)
                    .map_or(root.path.as_str(), |r| r.path.as_str());
                let ev_dir = dirs.get(ws_id).and_then(Option::as_ref);
                self.problems(evidence, plan.as_ref(), ev_root, ev_dir, &unsaved)
            })
            .collect();
        Ok(Some(VerificationView {
            task_id: scope.task_id,
            run_id: scope.run_id,
            project_id: Some(scope.project_id),
            workspace_id: Some(scope.workspace_id),
            workspace_label: Some(workspace_label(&scope.workspace_root)),
            workspace_removed: Some(scope.workspace_removed),
            plan,
            selection,
            latest,
            problems,
            report,
            repair: facts.repair,
            acceptances: facts.acceptances,
        }))
    }

    /// 按当前计划、此刻的磁盘与工具链重新核对（[`judge::report`]），并为每个条目标出此刻重跑会被拒绝的原因。
    fn report(
        &self,
        plan: &VerificationPlan,
        facts: &Facts,
        workspace_id: &str,
        root: &RegisteredRoot,
        unsaved: &HashSet<String>,
    ) -> Result<VerifyReport, String> {
        self.report_with(
            plan,
            facts,
            workspace_id,
            root,
            unsaved,
            &mut ManifestCache::default(),
        )
    }

    fn report_with(
        &self,
        plan: &VerificationPlan,
        facts: &Facts,
        workspace_id: &str,
        root: &RegisteredRoot,
        unsaved: &HashSet<String>,
        manifests: &mut ManifestCache,
    ) -> Result<VerifyReport, String> {
        let confirmations = self.store()?.confirmations(&plan.task_id).map_err(unread)?;
        let tools = if facts.checks.is_empty() {
            Ok(Vec::new())
        } else {
            self.toolchain
                .checked_execution()
                .map(|(_, tools)| tool_lines(&tools))
        };
        // `judge::report` 仅在存在检查证据或需求确认时读取 `current.manifest`；两者皆空时跳过全工作区 SHA-256 扫描（票 140）。
        let empty = Manifest::default();
        let now = if facts.checks.is_empty() && confirmations.is_empty() {
            &empty
        } else {
            manifests.get(root, |root| self.capture_manifest(root))
        };
        let label = workspace_label(&root.path);
        let current = Current {
            workspace_id: Some(workspace_id),
            workspace_label: Some(&label),
            manifest: now,
            tools: tools.as_deref().map_err(String::as_str),
            restored: &facts.restored,
        };
        let checks: Vec<(CheckEvidence, Option<Manifest>)> = facts
            .checks
            .iter()
            .map(|c| (c.clone(), tested(&self.blobs, &c.inputs.blob_id)))
            .collect();
        let confirmations: Vec<Confirmation> = confirmations
            .into_iter()
            .map(|c| Confirmation {
                tested: tested(&self.blobs, &c.inputs_blob),
                id: c.id,
                item: c.item,
                note: c.note,
                confirmed_at: c.confirmed_at,
            })
            .collect();
        let mut unsaved: Vec<String> = unsaved
            .iter()
            .filter_map(|target| {
                Some(
                    Path::new(target)
                        .strip_prefix(&root.path)
                        .ok()?
                        .to_string_lossy()
                        .into_owned(),
                )
            })
            .collect();
        unsaved.sort();
        let mut report = report(
            plan,
            &checks,
            &confirmations,
            &current,
            unsaved,
            now_millis(),
        );
        for judged in &mut report.items {
            let latest =
                judge::pick_evidence(&facts.checks, &judged.item_key, Some(workspace_id), |c| c);
            judged.held = held(latest, &judged.stale, &facts.repair);
        }
        Ok(report)
    }

    /// 用户带缺口结束 Task：记下所针对的计划版本、理由、此刻的整体结论与未通过的必需条件。结论不改写；Run 仍在
    /// 进行、计划已有新版本或没有缺口时拒绝。
    pub fn end_with_gaps(&self, request: &EndWithGaps) -> Result<DecisionOutcome, String> {
        let reason = request.reason.trim();
        if reason.is_empty() {
            return refused("带缺口结束需要理由");
        }
        let (plan, workspace_id, root, active) =
            match self.decided_on(&request.task_id, request.based_on)? {
                Ok(found) => found,
                Err(why) => return refused(&why),
            };
        if active {
            return refused("Run 仍在进行：等它结束或停止之后再结束任务");
        }
        let facts = Facts::read(&self.store, &plan.task_id, &workspace_id)?;
        let report = self.report(&plan, &facts, &workspace_id, &root, &HashSet::new())?;
        if report.gaps.is_empty() {
            return refused("所有必需条件都已通过，没有缺口可以接受");
        }
        self.record_acceptance(&plan, reason, report)
    }

    /// 记下带缺口结束：此刻的整体结论与未通过的必需条件。
    fn record_acceptance(
        &self,
        plan: &VerificationPlan,
        reason: &str,
        report: VerifyReport,
    ) -> Result<DecisionOutcome, String> {
        let acceptance = GapAcceptance {
            task_id: plan.task_id.clone(),
            plan_version: plan.version,
            reason: reason.to_owned(),
            conclusion: report.conclusion,
            gaps: report
                .items
                .into_iter()
                .filter(|i| report.gaps.contains(&i.item_key))
                .collect(),
            accepted_at: now_millis(),
        };
        self.store()?
            .record_gap_acceptance(&plan.plan_id, &acceptance)
            .map_err(|e| format!("带缺口结束没能记下：{e}"))?;
        Ok(DecisionOutcome::Recorded)
    }

    /// 用户确认需求条目已满足（人工验收），针对用户看到的计划版本与此刻的磁盘内容。
    pub fn confirm_requirement(
        &self,
        request: &ConfirmRequirement,
    ) -> Result<DecisionOutcome, String> {
        let (plan, _, root, _) = match self.decided_on(&request.task_id, request.based_on)? {
            Ok(found) => found,
            Err(why) => return refused(&why),
        };
        let Some(item) = plan
            .items
            .iter()
            .find(|i| i.key == request.item_key && i.kind == CheckKind::Requirement)
        else {
            return refused("只有需求条目由用户确认；命令检查要有实际运行的证据");
        };
        let note = request.note.trim();
        if note.is_empty() {
            return refused("确认需要说明确认了什么");
        }
        let now = manifest(&root);
        let blob = self
            .blobs
            .put(
                &serde_json::to_vec(&now).expect("清单可序列化"),
                "application/json",
            )
            .map_err(|e| format!("确认时的磁盘清单没能保存：{e}"))?;
        self.store()?
            .record_confirmation(&plan.task_id, &plan.plan_id, item, note, &blob)
            .map_err(|e| format!("需求确认没能记下：{e}"))?;
        Ok(DecisionOutcome::Recorded)
    }

    /// 用户延长 Task 的修复预算（固定增量 [`REPAIR_GRANT`]）；修复尚未开始时拒绝。
    pub fn extend_repair(&self, request: &ExtendRepair) -> Result<DecisionOutcome, String> {
        let reason = request.reason.trim();
        if reason.is_empty() {
            return refused("延长修复预算需要理由");
        }
        let mut store = self.store()?;
        if store
            .latest_plan(&request.task_id)
            .map_err(unread)?
            .is_none()
        {
            return refused("这个 Task 还没有 Verification Plan");
        }
        if started(&store.checks(&request.task_id).map_err(unread)?).is_none() {
            return refused("修复尚未开始：还没有未通过的检查");
        }
        let grant = RepairGrant {
            reason: reason.to_owned(),
            added: REPAIR_GRANT,
            granted_at: now_millis(),
        };
        store
            .record_repair_grant(&request.task_id, &grant)
            .map_err(|e| format!("预算延长没能记下：{e}"))?;
        Ok(DecisionOutcome::Recorded)
    }

    /// 用户决定所针对的计划（须是用户看到的最近版本）与 Task 所在的 Workspace、根目录及是否有 Run 在进行。
    /// 外层 Err 是读取失败，内层 Err 是拒绝的原因。
    fn decided_on(&self, task_id: &str, based_on: u32) -> Result<Result<Decided, String>, String> {
        let store = self.store()?;
        let plan = store.latest_plan(task_id).map_err(unread)?;
        let scope = store.task_scope(task_id).map_err(unread)?;
        let (Some(plan), Some((workspace_id, root, active))) = (plan, scope) else {
            return Ok(Err("这个 Task 还没有 Verification Plan".into()));
        };
        if plan.version != based_on {
            return Ok(Err(format!(
                "计划已有新版本 v{}（你看到的是 v{based_on}），请按最新版本决定",
                plan.version
            )));
        }
        let root = registered_root(&store, &workspace_id, &root)?;
        Ok(Ok((plan, workspace_id, root, active)))
    }

    /// 一份证据中可定位的问题：被测版本取自它的输入清单，状态按此刻的磁盘与未保存缓冲。
    fn problems(
        &self,
        evidence: &CheckEvidence,
        plan: Option<&VerificationPlan>,
        root: &str,
        dir: Option<&Directory>,
        unsaved: &HashSet<String>,
    ) -> Vec<VerificationProblem> {
        let tested = tested(&self.blobs, &evidence.inputs.blob_id).unwrap_or_default();
        let kind = plan
            .and_then(|p| p.items.iter().find(|i| i.key == evidence.item_key))
            .map_or(durio_protocol::verification::CheckKind::Script, |i| i.kind);
        evidence
            .result
            .problems
            .iter()
            .map(|problem| {
                let version = tested.files.get(&problem.path).cloned();
                let path = Path::new(root).join(&problem.path);
                let state = if unsaved.contains(path.to_string_lossy().as_ref()) {
                    ProblemState::Unsaved
                } else {
                    match dir.and_then(|dir| file_version(dir, &problem.path)) {
                        None => ProblemState::Removed,
                        Some(now) if version.as_ref() == Some(&now) => ProblemState::Current,
                        Some(_) => ProblemState::Changed,
                    }
                };
                VerificationProblem {
                    problem: problem.clone(),
                    workspace_id: evidence.workspace_id.clone(),
                    workspace_label: evidence.workspace_label.clone(),
                    workspace_removed: evidence.workspace_removed,
                    item_key: evidence.item_key.clone(),
                    kind,
                    command: evidence.command.clone(),
                    tool_call_id: evidence.tool_call_id.clone(),
                    tested: version,
                    state,
                }
            })
            .collect()
    }

    /// 调整当前计划中的一项（成为新版本）。用户看到的版本已被取代、或调整不成立时拒绝并说明。
    pub fn adjust(&self, request: &AdjustPlan) -> Result<AdjustOutcome, String> {
        let mut store = self.store()?;
        let refused = |reason: String| Ok(AdjustOutcome::Refused { reason });
        let Some(plan) = store.latest_plan(&request.task_id).map_err(unread)? else {
            return refused("这个 Task 还没有 Verification Plan".into());
        };
        if plan.version != request.based_on {
            return refused(format!(
                "计划已有新版本 v{}（你看到的是 v{}），请按最新版本调整",
                plan.version, request.based_on
            ));
        }
        let items = match adjust(&plan.items, plan.version + 1, request) {
            Ok(items) => items,
            Err(reason) => return refused(reason),
        };
        let saved = store
            .save_adjusted_plan(
                &request.task_id,
                request.based_on,
                &request.item_key,
                request.reason.trim(),
                &items,
            )
            .map_err(|e| format!("计划调整没能记下：{e}"))?;
        match saved {
            Some(plan) => Ok(AdjustOutcome::Adjusted { plan }),
            None => refused("计划已有新版本，请按最新版本调整".into()),
        }
    }

    /// 票 75：Workspace 全部 Task 的结果归类（按受理时间）。每个 Task 计一次；结论按当前计划、此刻的磁盘与工具链
    /// 重算（与 [`Self::view`] 同一判断），Run 完成、HTTP 成功或 Run 的次数都不参与。
    #[cfg(test)]
    pub fn task_results(&self, workspace_id: &str) -> Result<TaskResults, String> {
        self.task_results_for(None, Some(workspace_id))
    }

    /// 票 75／票 148：项目（跨 Workspace）或单 Workspace 全部 Task 的结果归类。
    /// 跨 Workspace Task 按其最近一个 Run 所在目标 Workspace 核对，不因起始 Workspace 与目标不同而错配。
    pub fn task_results_for(
        &self,
        project_id: Option<&str>,
        workspace_id: Option<&str>,
    ) -> Result<TaskResults, String> {
        let store = self.store()?;
        let tasks = match (project_id, workspace_id) {
            (Some(project_id), _) => store.project_tasks(project_id).map_err(unread)?,
            (None, Some(workspace_id)) => store.workspace_tasks(workspace_id).map_err(unread)?,
            (None, None) => Vec::new(),
        };
        let mut unsaved_by_ws: HashMap<String, HashSet<String>> = HashMap::new();
        for task in &tasks {
            if !unsaved_by_ws.contains_key(&task.workspace_id) {
                let drafts: HashSet<String> = store
                    .drafts(&task.workspace_id)
                    .map_err(unread)?
                    .into_iter()
                    .map(|d| d.target)
                    .collect();
                unsaved_by_ws.insert(task.workspace_id.clone(), drafts);
            }
        }
        drop(store);
        let empty_unsaved = HashSet::new();
        let mut manifests = ManifestCache::default();
        let mut results = Vec::with_capacity(tasks.len());
        for task in tasks {
            let plan = self.store()?.latest_plan(&task.id).map_err(unread)?;
            let facts = Facts::read(&self.store, &task.id, &task.workspace_id)?;
            let unsaved = unsaved_by_ws
                .get(&task.workspace_id)
                .unwrap_or(&empty_unsaved);
            let report = if task.active {
                None
            } else {
                plan.as_ref()
                    .map(|plan| {
                        self.report_with(
                            plan,
                            &facts,
                            &task.workspace_id,
                            &task.root,
                            unsaved,
                            &mut manifests,
                        )
                    })
                    .transpose()?
            };
            results.push(TaskResult {
                outcome: task_outcome(task.active, report.as_ref()),
                plan_version: plan.map(|p| p.version),
                ended_with_gaps: !facts.acceptances.is_empty(),
                task_id: task.id,
                created_at: task.created_at,
                run_count: task.runs,
                workspace_labels: (!task.workspace_labels.is_empty())
                    .then_some(task.workspace_labels),
            });
        }
        Ok(TaskResults {
            workspace_id: workspace_id.unwrap_or_default().to_owned(),
            project_id: project_id.map(str::to_owned),
            tasks: results,
            judged_at: now_millis(),
        })
    }

    fn store(&self) -> Result<crate::store::CoreStoreGuard<'_>, String> {
        CoreStore::lock(&self.store)
    }
}

/// 票 75：Task 的归类。有 Run 仍在受理或执行中时结论还会变，计为未完成；没有计划（因而没有判断）为缺 Verification。
fn task_outcome(active: bool, report: Option<&VerifyReport>) -> TaskOutcome {
    match (active, report.map(|r| r.conclusion)) {
        (true, _) => TaskOutcome::InProgress,
        (false, None) => TaskOutcome::NoPlan,
        (false, Some(Conclusion::Passed)) => TaskOutcome::Passed,
        (false, Some(Conclusion::Failed)) => TaskOutcome::Failed,
        (false, Some(Conclusion::Unverified)) => TaskOutcome::Unverified,
    }
}

/// 用户决定所针对的：计划、Workspace、根目录、是否有 Run 在进行。
type Decided = (VerificationPlan, String, RegisteredRoot, bool);

fn registered_root(
    store: &CoreStore,
    workspace_id: &str,
    path: &str,
) -> Result<RegisteredRoot, String> {
    let identity = store
        .workspace_root(workspace_id)
        .map_err(unread)?
        .filter(|(registered, _)| registered == path)
        .and_then(|(_, identity)| identity);
    Ok(RegisteredRoot {
        path: path.to_owned(),
        identity,
    })
}

fn refused(reason: &str) -> Result<DecisionOutcome, String> {
    Ok(DecisionOutcome::Refused {
        reason: reason.to_owned(),
    })
}

fn unread(e: rusqlite::Error) -> String {
    format!("读取 Verification 记录失败：{e}")
}

/// 每个 `(条目, 目标 Workspace)` 最近的一份证据，按最近一次检查的先后（票 148 跨根 Task 不互相覆盖）。
fn latest(checks: Vec<CheckEvidence>) -> Vec<CheckEvidence> {
    let mut latest: Vec<CheckEvidence> = Vec::new();
    for evidence in checks.into_iter().rev() {
        if !latest
            .iter()
            .any(|e| e.item_key == evidence.item_key && e.workspace_id == evidence.workspace_id)
        {
            latest.push(evidence);
        }
    }
    latest.reverse();
    latest
}

/// 最近一个 Run 的改动影响：持锁阶段只读出其批次的检查点行，释放锁后再做内存差异比较；有批次尚未收束或读不到时范围未确定。
fn read_impact_snapshots(
    store: &CoreStore,
    workspace_id: &str,
    run_id: &str,
) -> Result<Vec<crate::review::BatchSnapshot>, Impact> {
    let batches = store
        .review_batches(workspace_id)
        .map_err(|e| Impact::Unknown(format!("读取改动失败：{e}")))?;
    let mut snapshots = Vec::new();
    for batch in batches.iter().filter(|b| b.run_id == run_id) {
        match crate::review::read_batch_snapshot(store, batch) {
            Ok(Some(snapshot)) => snapshots.push(snapshot),
            Ok(None) => return Err(Impact::Unknown("写入者尚未收束".into())),
            Err(e) => return Err(Impact::Unknown(e)),
        }
    }
    Ok(snapshots)
}
