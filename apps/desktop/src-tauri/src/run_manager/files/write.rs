//! 文件写入的未保存门控与实际交出。最早的选择先于基线；最终的编辑器交接覆盖实际写入。

use std::{io, path::Path};

use durio_protocol::control::{FileOp, ToolExecResult};
use tokio::sync::MutexGuard;

use super::super::{
    HeldBatch, Parked, PreparedTool, ReadyTool, RunManager, RunScope, Settle, ToolKey, ToolRequest,
    Undispatched, WriteSlot, WriteState,
};
use super::{Busy, FileStep};
use crate::baseline::Capture;
use crate::buffers::{EditorWrite, OverwriteFailure, OverwritePermit};
use crate::file_tools;
use crate::redact::Redactor;
use crate::shared::unpoisoned;
use crate::store::CoreStore;
use crate::supervisor::ExecOutcome;
use crate::write_lease::{WriteLease, WriteScope};

pub(in crate::run_manager) struct FileWrite {
    requested: String,
    targets: [String; 1],
    permit: OverwritePermit,
    _busy: Option<Busy>,
}

struct Call<'a> {
    key: &'a ToolKey,
    id: &'a str,
    redactor: &'a Redactor,
    scope: &'a RunScope,
}

impl Call<'_> {
    fn refused(&self, runs: &RunManager, why: String) -> ToolExecResult {
        runs.not_started(self.key, self.id, self.redactor, why)
    }

    fn unrecorded(&self, runs: &RunManager, why: &str) -> ToolExecResult {
        runs.not_started_for_gap(self.key, self.id, self.redactor, why)
    }
}

/// 持有 Run 的写入槽；进入 `until_resumed` 前必须释放（回滚未封存批次），避免与暂停边界结算互锁（票 172）。
struct Ownership<'a> {
    capturing: Option<Unsealed>,
    /// 本次捕获是否从暂停恢复后的裸 `WriteLease` 升级而来（回滚时归还为 `WriteState::Bare`）。
    from_bare: bool,
    held: MutexGuard<'a, WriteState>,
    scope: WriteScope,
}

impl Ownership<'_> {
    /// 交出前需要退回等待（例如命中暂停或缓冲重试）：先释放未封存批次，必要时把裸 `WriteLease` 放回槽内，再交还槽锁。
    fn rollback(mut self) {
        if let Some(pending) = self.capturing.take() {
            if self.from_bare {
                if let Some(lease) = pending.release_returning_lease() {
                    *self.held = WriteState::Bare(lease);
                }
            } else {
                drop(pending);
            }
        }
    }
}

struct FileHandoff<'a> {
    capture: Option<Capture>,
    ready: ReadyTool,
    editor: EditorWrite<'a>,
    create_only: bool,
}

struct Unsealed(Option<Settle>);

impl Unsealed {
    fn batch(&self) -> &Settle {
        self.0.as_ref().expect("还未封存")
    }

    /// 显式释放未封存批次记录，成功时把原 `WriteLease` 交回调用者（供裸租约回滚）；写库失败时保留于 `unsettled_leases`。
    fn release_returning_lease(mut self) -> Option<WriteLease> {
        let pending = self.0.take()?;
        let ended = CoreStore::lock(&pending.store).and_then(|mut s| {
            s.release_unsealed_capture(&pending.batch_id).map_err(|e| {
                s.observe_sqlite_error(&e, "Change Batch 释放未封存状态写入失败");
                e.to_string()
            })
        });
        let returned = match ended {
            Ok(_) => Some(pending.lease),
            Err(error) => {
                let problem = format!(
                    "Change Batch {} 未能记录未开始写入，已保留写入归属：{error}",
                    pending.batch_id
                );
                eprintln!("[durio] {problem}");
                pending.completion.record_problem(problem);
                unpoisoned(&pending.unsettled_leases).push(pending.lease);
                None
            }
        };
        (pending.notify)(super::super::UiEvent::RunChanged(
            durio_protocol::app::RunChanged {
                run_id: pending.run_id,
            },
        ));
        returned
    }
}

impl Drop for Unsealed {
    fn drop(&mut self) {
        let Some(pending) = self.0.take() else {
            return;
        };
        let ended = CoreStore::lock(&pending.store).and_then(|mut s| {
            s.release_unsealed_capture(&pending.batch_id).map_err(|e| {
                s.observe_sqlite_error(&e, "Change Batch 释放未封存状态写入失败");
                e.to_string()
            })
        });
        match ended {
            Ok(_) => drop(pending.lease),
            Err(error) => {
                let problem = format!(
                    "Change Batch {} 未能记录未开始写入，已保留写入归属：{error}",
                    pending.batch_id
                );
                eprintln!("[durio] {problem}");
                pending.completion.record_problem(problem);
                // 任意释放未封存失败均保留写入归属，绝不静默释放给排队者（票 171、票 172）。
                unpoisoned(&pending.unsettled_leases).push(pending.lease);
            }
        }
        (pending.notify)(super::super::UiEvent::RunChanged(
            durio_protocol::app::RunChanged {
                run_id: pending.run_id,
            },
        ));
    }
}

impl RunManager {
    pub(in crate::run_manager) async fn prepare_file_write(
        &self,
        request: &ToolRequest,
        step: &FileStep,
        tool_call_id: &str,
        redactor: &Redactor,
        scope: &RunScope,
    ) -> Result<(WriteSlot, Option<FileWrite>), ToolExecResult> {
        let slot = self.run_write_slot(&request.run_id)?;
        let FileOp::Write { path, .. } = &step.op else {
            return Ok((slot, None));
        };
        let key = (request.run_id.clone(), request.call_id.clone());
        let call = Call {
            key: &key,
            id: tool_call_id,
            redactor,
            scope,
        };
        let (target, rel) = file_tools::written(&step.op, Path::new(&scope.workspace_root.path))
            .expect("写入步有目标");
        let mut write = FileWrite {
            requested: path.clone(),
            targets: [target],
            permit: OverwritePermit::default(),
            _busy: rel.map(|rel| Busy::new(&self.busy, &self.notify, &scope.workspace_id, rel)),
        };
        drop(self.check_file_buffer(&call, &mut write).await?);
        Ok((slot, Some(write)))
    }

    pub(in crate::run_manager) async fn run_file_write(
        &self,
        key: &ToolKey,
        prepared: &PreparedTool,
        write: FileWrite,
    ) -> ToolExecResult {
        self.try_file_write(key, prepared, write)
            .await
            .unwrap_or_else(|result| result)
    }

    async fn try_file_write(
        &self,
        key: &ToolKey,
        prepared: &PreparedTool,
        mut write: FileWrite,
    ) -> Result<ToolExecResult, ToolExecResult> {
        let call = Call {
            key,
            id: &prepared.tool_call_id,
            redactor: &prepared.redactor,
            scope: &prepared.scope,
        };
        // 进入 `until_resumed` 前一律释放 `owner`（回滚未封存批次或归还裸租约），避免未开始写入仍占住
        // 写入槽锁与 `WriteLease` 而阻碍暂停边界释锁（票 172）。
        let mut owner: Option<Ownership<'_>> = None;
        loop {
            self.until_resumed(key)
                .await
                .map_err(|why| call.refused(self, why))?;
            self.until_power_awake(key)
                .await
                .map_err(|why| call.refused(self, why))?;
            if owner.is_none() {
                owner = Some(self.file_ownership(&call, &prepared.write).await?);
            }
            let current = owner.as_mut().expect("ownership initialized");
            let handoff = match self
                .plan_file_handoff(&call, current, prepared, &mut write)
                .await
            {
                Ok(Some(handoff)) => handoff,
                Ok(None) => {
                    if self.pause_holds(&key.0)
                        && let Some(owned) = owner.take()
                    {
                        owned.rollback();
                        self.refresh_pause_lease_after_unsealed_rollback(&key.0);
                    }
                    continue;
                }
                Err(err) => {
                    if let Some(owned) = owner.take() {
                        owned.rollback();
                    }
                    return Err(err);
                }
            };
            let FileHandoff {
                capture,
                ready,
                editor,
                create_only,
            } = handoff;
            // 对仍缺失的目标，Bash 拒绝截断交出后才出现的普通文件，包括另存的空占位。
            let guarded = create_only.then(|| format!("set -C\n{}", prepared.exec));
            let command = guarded.as_deref().unwrap_or(&prepared.exec);
            let outcome =
                match self.dispatch_file(&call, &ready, command, current, capture.as_ref()) {
                    Ok(Some(outcome)) => outcome,
                    Ok(None) => {
                        drop(editor);
                        if let Some(owned) = owner.take() {
                            owned.rollback();
                            self.refresh_pause_lease_after_unsealed_rollback(&key.0);
                        }
                        continue;
                    }
                    Err(err) => {
                        drop(editor);
                        if let Some(owned) = owner.take() {
                            owned.rollback();
                        }
                        return Err(err);
                    }
                };
            drop(owner.take());
            self.changed(&key.0);
            let result = self.finish_dispatched(key, &ready, None, outcome).await;
            drop(editor);
            return Ok(result);
        }
    }

    fn dispatch_file(
        &self,
        call: &Call<'_>,
        ready: &ReadyTool,
        command: &str,
        owner: &mut Ownership<'_>,
        capture: Option<&Capture>,
    ) -> Result<Option<impl Future<Output = ExecOutcome> + use<>>, ToolExecResult> {
        match self.dispatch_after_record(call.key, ready, command, &mut || {
            self.record_file_handoff(ready, owner, capture)
        }) {
            Ok(Ok(outcome)) => Ok(Some(outcome)),
            Ok(Err(problem)) => Err(call.unrecorded(self, &problem)),
            Err(Undispatched::Halted(why)) => Err(call.refused(self, why)),
            Err(Undispatched::Paused | Undispatched::PowerGated) => Ok(None),
        }
    }

    async fn plan_file_handoff<'a>(
        &'a self,
        call: &Call<'_>,
        owner: &Ownership<'_>,
        prepared: &PreparedTool,
        write: &mut FileWrite,
    ) -> Result<Option<FileHandoff<'a>>, ToolExecResult> {
        let ready = self.ready_tool(call.key, prepared).await?;
        let was_missing = write.target_missing();
        let Some(editor) = self.check_file_buffer(call, write).await? else {
            return Ok(None);
        };
        // 先完成目标交接，再等待重叠 Workspace 中已开始的用户磁盘发布。
        let capture = match &owner.capturing {
            Some(pending) => Some(
                self.capture_file_baseline(call, &owner.scope, pending)
                    .await?,
            ),
            None => None,
        };
        #[cfg(test)]
        if let (Some(seam), Some(captured)) = (self.file_baseline_captured.get(), &capture) {
            seam(captured);
        }
        let create_only = write
            .dispatch_mode(was_missing, &editor)
            .map_err(|why| call.refused(self, why))?;
        Ok(Some(FileHandoff {
            capture,
            ready,
            editor,
            create_only,
        }))
    }

    async fn file_ownership<'a>(
        &self,
        call: &Call<'_>,
        slot: &'a WriteSlot,
    ) -> Result<Ownership<'a>, ToolExecResult> {
        self.until_resumed(call.key)
            .await
            .map_err(|why| call.refused(self, why))?;
        if self.pause_epoch_frozen(&call.key.0) {
            return Err(call.refused(
                self,
                "Run 已在安全边界暂停，派发代次已冻结，命令未执行".into(),
            ));
        }
        let scope = unpoisoned(&self.live)
            .get(&call.key.0)
            .map(|run| run.write_scope.clone());
        let scope = scope.ok_or_else(|| call.refused(self, "Run 不在执行中，命令未执行".into()))?;
        let mut held = tokio::select! {
            biased;
            why = self.until_halted(call.key) => return Err(call.refused(self, why)),
            held = slot.lock() => held,
        };
        let (capturing, from_bare) = match &mut *held {
            WriteState::Open(_) => (None, false),
            WriteState::SettleFailed {
                batch_id, detail, ..
            } => {
                let why = format!(
                    "上一改动批次 {batch_id} 结算失败，写入归属保持锁定，命令未执行：{detail}"
                );
                return Err(call.refused(self, why));
            }
            WriteState::Bare(_) => {
                let WriteState::Bare(lease) = std::mem::replace(&mut *held, WriteState::None)
                else {
                    unreachable!();
                };
                match self.begin_file_capture(call, &scope, Some(lease)).await {
                    Ok(unsealed) => (Some(unsealed), true),
                    Err((err, returned)) => {
                        if let Some(lease) = returned {
                            *held = WriteState::Bare(lease);
                        }
                        return Err(err);
                    }
                }
            }
            WriteState::None => match self.begin_file_capture(call, &scope, None).await {
                Ok(unsealed) => (Some(unsealed), false),
                Err((err, _)) => return Err(err),
            },
        };
        Ok(Ownership {
            capturing,
            from_bare,
            held,
            scope,
        })
    }

    async fn begin_file_capture(
        &self,
        call: &Call<'_>,
        scope: &WriteScope,
        existing_lease: Option<WriteLease>,
    ) -> Result<Unsealed, (ToolExecResult, Option<WriteLease>)> {
        let keep_bare = existing_lease.is_some();
        if let Err(why) = self.preflight_run_volumes(Path::new(&scope.registered_root().path)) {
            return Err((call.refused(self, why), existing_lease));
        }
        if let Err(why) = self.checkpoint_room().await {
            return Err((call.refused(self, why), existing_lease));
        }
        let lease = match existing_lease {
            Some(lease) => lease,
            None => tokio::select! {
                biased;
                why = self.until_halted(call.key) => return Err((call.refused(self, why), None)),
                lease = self.writes.acquire(scope.clone()) => lease,
            },
        };
        // 动作点复检：新建 Change Batch 登记前再核验空间（票 171）。
        if let Err(why) = self.preflight_run_volumes(Path::new(&scope.registered_root().path)) {
            return Err((call.refused(self, why), keep_bare.then_some(lease)));
        }
        let batch = match self.store().and_then(|mut store| {
            store
                .begin_change_batch(&call.key.0)
                .map_err(|e| e.to_string())
        }) {
            Ok(batch) => batch,
            Err(error) => {
                return Err((
                    call.unrecorded(self, &format!("Change Batch 登记失败：{error}")),
                    None,
                ));
            }
        };
        self.changed(&call.key.0);
        Ok(Unsealed(Some(self.batch_owner(
            &call.key.0,
            batch,
            call.redactor,
            lease,
        ))))
    }

    async fn capture_file_baseline(
        &self,
        call: &Call<'_>,
        scope: &WriteScope,
        pending: &Unsealed,
    ) -> Result<Capture, ToolExecResult> {
        let scan = self
            .wait_for_baseline_scan(call.key, scope)
            .await
            .map_err(|why| call.refused(self, why))?;
        let capture = self
            .capture_baseline(scope, call.redactor, scan)
            .await
            .map_err(|e| {
                self.storage_full.observe_io_error(
                    &e,
                    self.area.root(),
                    durio_protocol::app::StorageVolumeRole::AppData,
                    "写入前基线内容保存失败",
                );
                call.unrecorded(self, &format!("写入前基线内容保存失败：{e}"))
            })?;
        if capture.complete() {
            return Ok(capture);
        }
        self.store()
            .and_then(|mut store| {
                store
                    .record_baseline(
                        &pending.batch().batch_id,
                        &scope.registered_root().path,
                        &capture,
                    )
                    .map_err(|e| e.to_string())
            })
            .map_err(|e| call.unrecorded(self, &format!("写入前基线写入失败：{e}")))?;
        Err(call.refused(
            self,
            format!(
                "写入前基线不完整（{} 项未能保护），未开始写入，命令未执行",
                capture.gaps.len()
            ),
        ))
    }

    /// 在暂停／停止的最终锁内执行：先一起封存首次基线和交出记录，再排入监督器。
    fn record_file_handoff(
        &self,
        ready: &ReadyTool,
        owner: &mut Ownership<'_>,
        capture: Option<&Capture>,
    ) -> Result<(), String> {
        let mut store = self.store()?;
        if let Some(pending) = &mut owner.capturing {
            store
                .record_baseline_for_handoff(
                    &pending.batch().batch_id,
                    &owner.scope.registered_root().path,
                    capture.expect("首次交出持有这次基线"),
                    &ready.tool_call_id,
                )
                .map_err(|error| format!("写入前基线或交出记录没能写入核心库：{error}"))?;
            *owner.held = WriteState::Open(HeldBatch(pending.0.take()));
            return Ok(());
        }
        store
            .mark_tool_handed_over(&ready.tool_call_id, true)
            .map_err(|error| format!("交出记录没能写入核心库：{error}"))
    }

    async fn check_file_buffer<'a>(
        &'a self,
        call: &Call<'_>,
        write: &mut FileWrite,
    ) -> Result<Option<EditorWrite<'a>>, ToolExecResult> {
        write
            .verify_target()
            .map_err(|why| call.refused(self, why))?;
        let _parked = Parked::new(self, call.key);
        tokio::select! {
            biased;
            why = self.until_halted(call.key) => Err(call.refused(self, why)),
            chosen = self.buffers.prepare_overwrite(
                &call.scope.workspace_id, Some(&call.key.0), &write.targets, &mut write.permit,
            ) => chosen.map_err(|error| match error {
                OverwriteFailure::Refused(why) => call.refused(self, format!("{why}，没有写入")),
                OverwriteFailure::Unrecorded(why) => call.unrecorded(self, &format!("{why}，没有写入")),
            })
        }
    }
}

impl FileWrite {
    fn target_missing(&self) -> bool {
        Path::new(&self.targets[0])
            .symlink_metadata()
            .is_err_and(|error| error.kind() == io::ErrorKind::NotFound)
    }

    fn dispatch_mode(&self, was_missing: bool, editor: &EditorWrite<'_>) -> Result<bool, String> {
        self.verify_target()?;
        // 先查此刻是否缺失，再查清理前发布的事实，避免接受刚刚移除的空占位。
        let create_only = self.target_missing();
        if (was_missing && !create_only) || editor.saw_provisional_target() {
            return Err("文件目标在写入准备期间曾被创建，没有写入，请重试".into());
        }
        Ok(create_only)
    }

    fn verify_target(&self) -> Result<(), String> {
        let requested = Path::new(&self.requested);
        let actual =
            file_tools::real_location(requested).unwrap_or_else(|| requested.to_path_buf());
        if actual == Path::new(&self.targets[0]) {
            return Ok(());
        }
        Err("文件的真实目标在等待期间已变化，没有写入".into())
    }
}
