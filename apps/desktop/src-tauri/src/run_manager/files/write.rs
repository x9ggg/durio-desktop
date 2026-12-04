//! 文件写入的未保存门控与实际交出。最早的选择先于基线；最终的编辑器交接覆盖实际写入。

use std::{io, path::Path};

use durio_protocol::control::{FileOp, ToolExecResult};
use tokio::sync::MutexGuard;

use super::super::{
    HeldBatch, Parked, PreparedTool, ReadyTool, RunManager, RunScope, Settle, ToolKey, ToolRequest,
    Undispatched, WriteSlot,
};
use super::{Busy, FileStep};
use crate::baseline::Capture;
use crate::buffers::{EditorWrite, OverwriteFailure, OverwritePermit};
use crate::file_tools;
use crate::redact::Redactor;
use crate::shared::unpoisoned;
use crate::store::CoreStore;
use crate::supervisor::ExecOutcome;
use crate::write_lease::WriteScope;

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

/// 持有 Run 的写入槽，暂停恢复时仍为同一次准备。已有基线从不取出或重新封存。
struct Ownership<'a> {
    capturing: Option<Unsealed>,
    held: MutexGuard<'a, Option<HeldBatch>>,
    scope: WriteScope,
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
}

impl Drop for Unsealed {
    fn drop(&mut self) {
        let Some(pending) = self.0.take() else {
            return;
        };
        let ended = CoreStore::lock(&pending.store)
            .map_err(|e| (crate::storage_gate::StorageErrorKind::IoOther, e))
            .and_then(|mut s| {
                s.release_unsealed_capture(&pending.batch_id).map_err(|e| {
                    let kind = s.storage_full().observe_sqlite_error(
                        None,
                        &e,
                        "Change Batch 释放未封存状态写入失败",
                    );
                    (kind, e.to_string())
                })
            });
        match ended {
            Ok(_) => drop(pending.lease),
            Err((kind, error)) => {
                let problem = format!(
                    "Change Batch {} 未能记录未开始写入：{error}",
                    pending.batch_id
                );
                eprintln!("[durio] {problem}");
                pending.completion.record_problem(problem);
                if kind == crate::storage_gate::StorageErrorKind::DiskFull {
                    unpoisoned(&pending.unsettled_leases).push(pending.lease);
                } else {
                    drop(pending.lease);
                }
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
        let mut owner = self.file_ownership(&call, &prepared.write).await?;
        loop {
            self.until_resumed(key)
                .await
                .map_err(|why| call.refused(self, why))?;
            let Some(FileHandoff {
                capture,
                ready,
                editor,
                create_only,
            }) = self
                .plan_file_handoff(&call, &owner, prepared, &mut write)
                .await?
            else {
                continue;
            };
            // 对仍缺失的目标，Bash 拒绝截断交出后才出现的普通文件，包括另存的空占位。
            let guarded = create_only.then(|| format!("set -C\n{}", prepared.exec));
            let command = guarded.as_deref().unwrap_or(&prepared.exec);
            let Some(outcome) =
                self.dispatch_file(&call, &ready, command, &mut owner, capture.as_ref())?
            else {
                continue;
            };
            drop(owner);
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
            Err(Undispatched::Paused) => Ok(None),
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
        let scope = unpoisoned(&self.live)
            .get(&call.key.0)
            .map(|run| run.write_scope.clone());
        let scope = scope.ok_or_else(|| call.refused(self, "Run 不在执行中，命令未执行".into()))?;
        let held = tokio::select! {
            biased;
            why = self.until_halted(call.key) => return Err(call.refused(self, why)),
            held = slot.lock() => held,
        };
        let capturing = if held.is_none() {
            Some(self.begin_file_capture(call, &scope).await?)
        } else {
            None
        };
        Ok(Ownership {
            capturing,
            held,
            scope,
        })
    }

    async fn begin_file_capture(
        &self,
        call: &Call<'_>,
        scope: &WriteScope,
    ) -> Result<Unsealed, ToolExecResult> {
        self.preflight_run_volumes(Path::new(&scope.registered_root().path))
            .map_err(|why| call.refused(self, why))?;
        self.checkpoint_room()
            .await
            .map_err(|why| call.refused(self, why))?;
        let lease = tokio::select! {
            biased;
            why = self.until_halted(call.key) => return Err(call.refused(self, why)),
            lease = self.writes.acquire(scope.clone()) => lease,
        };
        // 动作点复检：新建 Change Batch 登记前再核验空间（票 171）。
        self.preflight_run_volumes(Path::new(&scope.registered_root().path))
            .map_err(|why| call.refused(self, why))?;
        let batch = self
            .store()
            .and_then(|mut store| {
                store
                    .begin_change_batch(&call.key.0)
                    .map_err(|e| e.to_string())
            })
            .map_err(|error| call.unrecorded(self, &format!("Change Batch 登记失败：{error}")))?;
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
            *owner.held = Some(HeldBatch(pending.0.take()));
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
