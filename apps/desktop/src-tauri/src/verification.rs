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

mod inputs;
mod outcome;
mod plan;

pub use inputs::{Manifest, drift, manifest};
pub use outcome::{classify, conclusion, located};
pub use plan::{Impact, adjust, brief, discover, matching, select};

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use durio_protocol::verification::{
    AdjustOutcome, AdjustPlan, CheckEnvironment, CheckEvidence, CheckExecution, CheckResult,
    InputManifest, PlanItem, ProblemState, VerificationProblem, VerificationView,
};

use crate::blob_store::{BlobRef, BlobStore};
use crate::redact::Redactor;
use crate::shared::now_millis;
use crate::store::{CoreStore, NewCheck};

/// 受理一个 Turn 前的计划条目：该 Task 的需求（此前各 Turn 的输入与这次的输入）与上一版本（沿用用户调整）。
pub fn draft(
    store: &Mutex<CoreStore>,
    root: &Path,
    task_id: Option<&str>,
    input: &str,
    redactor: &Redactor,
) -> Result<Vec<PlanItem>, String> {
    let (inputs, previous) = match task_id {
        None => (Vec::new(), None),
        Some(task) => {
            let store = CoreStore::lock(store)?;
            let read = || -> rusqlite::Result<_> {
                Ok((store.task_turns(task)?, store.latest_plan(task)?))
            };
            let (turns, plan) = read().map_err(|e| format!("读取 Verification Plan 失败：{e}"))?;
            (turns.into_iter().map(|t| t.input).collect(), plan)
        }
    };
    let requirement: Vec<plan::Requirement> = inputs
        .into_iter()
        .chain(std::iter::once(input.to_owned()))
        .enumerate()
        .map(|(i, text)| (format!("Turn {} 输入", i + 1), text))
        .collect();
    let previous = previous.map(|p| p.items);
    Ok(discover(root, &requirement, previous.as_deref(), redactor))
}

/// 记下受理 `turn_id` 时发现的计划；记不下来时只报告（该 Turn 没有计划版本，界面显示为没有计划）。
pub fn save(store: &Mutex<CoreStore>, task_id: &str, turn_id: &str, items: &[PlanItem]) {
    let saved = CoreStore::lock(store).and_then(|mut s| {
        s.save_discovered_plan(task_id, turn_id, items)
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
    cwd: String,
    environment: CheckEnvironment,
    before: Manifest,
    inputs_blob: BlobRef,
    inputs: InputManifest,
    unsaved: Vec<String>,
    started_at: i64,
}

/// 命令是 Run 所属 Task 当前计划中某个条目的命令时，记下检查开端；否则为 None。计划读不到或清单存不下时也为
/// None 并报告：命令照常执行，只是没有证据。
pub fn start(
    store: &Mutex<CoreStore>,
    blobs: &BlobStore,
    run_id: &str,
    workspace_id: &str,
    root: &Path,
    command: &str,
    environment: CheckEnvironment,
) -> Option<Started> {
    let read = || -> Result<_, String> {
        let store = CoreStore::lock(store)?;
        let plan = store.plan_for_run(run_id).map_err(|e| e.to_string())?;
        let drafts = store.drafts(workspace_id).map_err(|e| e.to_string())?;
        Ok((plan, drafts))
    };
    let (plan, drafts) = read()
        .map_err(|e| eprintln!("[durio] 读取 Run {run_id} 的 Verification Plan 失败：{e}"))
        .ok()?;
    let plan = plan?;
    let item = matching(&plan.items, command)?.clone();
    let started_at = now_millis();
    let before = manifest(root);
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
                    .strip_prefix(root)
                    .ok()?
                    .to_string_lossy()
                    .into_owned(),
            )
        })
        .collect();
    Some(Started {
        plan_id: plan.plan_id,
        item,
        cwd: root.to_string_lossy().into_owned(),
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

/// 命令有结局之后：按执行事实与输出（已脱敏）分类，连同检查期间输入的变化记为该 ToolCall 的检查证据。
pub fn finish(
    store: &Mutex<CoreStore>,
    root: &Path,
    started: Started,
    tool_call_id: &str,
    execution: CheckExecution,
    output: Option<&str>,
) {
    let (changed_during, created_during) = drift(&started.before, &manifest(root));
    let item = &started.item;
    let outcome = classify(item.kind, item.necessity, &execution, output);
    let result = CheckResult {
        conclusion: conclusion(&outcome, &changed_during),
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
        cwd: &started.cwd,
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

/// 界面读取与调整计划的入口。
pub struct Verification {
    store: Arc<Mutex<CoreStore>>,
    blobs: Arc<BlobStore>,
}

impl Verification {
    pub fn new(store: Arc<Mutex<CoreStore>>, blobs: Arc<BlobStore>) -> Self {
        Self { store, blobs }
    }

    /// Workspace 最近一个 Run 所属 Task 的 Verification；还没有 Run 时为 None。
    pub fn view(&self, workspace_id: &str) -> Result<Option<VerificationView>, String> {
        let store = self.store()?;
        let Some((task_id, run_id, root)) = store.latest_run_in(workspace_id).map_err(unread)?
        else {
            return Ok(None);
        };
        let plan = store.latest_plan(&task_id).map_err(unread)?;
        let checks = store.checks(&task_id).map_err(unread)?;
        let impact = impact(&store, workspace_id, &run_id);
        let unsaved: HashSet<String> = store
            .drafts(workspace_id)
            .map_err(unread)?
            .into_iter()
            .map(|d| d.target)
            .collect();
        drop(store);
        let root = Path::new(&root);
        let selection = plan
            .as_ref()
            .map(|p| select(&p.items, &impact))
            .unwrap_or_default();
        let latest = latest(checks);
        let problems = latest
            .iter()
            .flat_map(|evidence| self.problems(evidence, plan.as_ref(), root, &unsaved))
            .collect();
        Ok(Some(VerificationView {
            task_id,
            run_id,
            plan,
            selection,
            latest,
            problems,
        }))
    }

    /// 一份证据中可定位的问题：被测版本取自它的输入清单，状态按此刻的磁盘与未保存缓冲。
    fn problems(
        &self,
        evidence: &CheckEvidence,
        plan: Option<&durio_protocol::verification::VerificationPlan>,
        root: &Path,
        unsaved: &HashSet<String>,
    ) -> Vec<VerificationProblem> {
        let tested: Manifest = self
            .blobs
            .get_verified(&evidence.inputs.blob_id)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        let kind = plan
            .and_then(|p| p.items.iter().find(|i| i.key == evidence.item_key))
            .map_or(durio_protocol::verification::CheckKind::Script, |i| i.kind);
        evidence
            .result
            .problems
            .iter()
            .map(|problem| {
                let version = tested.files.get(&problem.path).cloned();
                let path = root.join(&problem.path);
                let state = if unsaved.contains(path.to_string_lossy().as_ref()) {
                    ProblemState::Unsaved
                } else {
                    match std::fs::read(&path) {
                        Err(_) => ProblemState::Removed,
                        Ok(bytes) if Some(crate::editor::version(&bytes)) == version => {
                            ProblemState::Current
                        }
                        Ok(_) => ProblemState::Changed,
                    }
                };
                VerificationProblem {
                    problem: problem.clone(),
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

    fn store(&self) -> Result<MutexGuard<'_, CoreStore>, String> {
        CoreStore::lock(&self.store)
    }
}

fn unread(e: rusqlite::Error) -> String {
    format!("读取 Verification 记录失败：{e}")
}

/// 每个条目最近的一份证据，按条目最近一次检查的先后。
fn latest(checks: Vec<CheckEvidence>) -> Vec<CheckEvidence> {
    let mut latest: Vec<CheckEvidence> = Vec::new();
    for evidence in checks.into_iter().rev() {
        if !latest.iter().any(|e| e.item_key == evidence.item_key) {
            latest.push(evidence);
        }
    }
    latest.reverse();
    latest
}

/// 最近一个 Run 的改动影响：它的各批次在写入者收束后的改动路径；有批次尚未收束或读不到时范围未确定。
fn impact(store: &CoreStore, workspace_id: &str, run_id: &str) -> Impact {
    let batches = match store.review_batches(workspace_id) {
        Ok(batches) => batches,
        Err(e) => return Impact::Unknown(format!("读取改动失败：{e}")),
    };
    let mut paths = Vec::new();
    for batch in batches.iter().filter(|b| b.run_id == run_id) {
        match crate::review::batch_changes(store, batch) {
            Ok(Some((changes, _))) => paths.extend(changes.into_iter().map(|c| c.path)),
            Ok(None) => return Impact::Unknown("写入者尚未收束".into()),
            Err(e) => return Impact::Unknown(e),
        }
    }
    Impact::Changed(paths)
}
