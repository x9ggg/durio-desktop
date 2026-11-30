use crate::{git_read, store::CoreStore, workspace_files::RegisteredRoot};
use durio_protocol::git::{GitCapture, RestoreGitCheck};
use std::path::Path;

impl super::Restore {
    /// 恢复前只读比较捕获时与当前的 HEAD，不改变文件恢复的准入规则。
    pub fn precheck(&self, batch_id: &str) -> Result<RestoreGitCheck, String> {
        let (root, captured) = self.captured_git(batch_id)?;
        let Some(captured) = captured else {
            return Ok(RestoreGitCheck::Unrecorded);
        };
        Ok(match current_git(&root) {
            Ok(current) => compare(captured, current),
            Err(detail) => RestoreGitCheck::Unavailable { detail },
        })
    }

    fn captured_git(&self, batch_id: &str) -> Result<(RegisteredRoot, Option<GitCapture>), String> {
        let store = CoreStore::lock(&self.store)?;
        let batch = store
            .review_batch(batch_id)
            .map_err(|error| error.to_string())?
            .ok_or("批次不存在或不可审阅")?;
        if batch.workspace_removed {
            return Err("所属 Workspace 已移除，历史批次仅保留只读审阅，禁止恢复写入".into());
        }
        if batch.relocation_identity_broken {
            return Err(crate::review::RELOCATION_READ_ONLY_REASON.to_owned());
        }
        let captured = store
            .checkpoint_git_capture(&batch.baseline_id)
            .map_err(|error| error.to_string())?;
        Ok((batch.root, captured))
    }
}

fn current_git(root: &RegisteredRoot) -> Result<Option<GitCapture>, String> {
    root.open().map_err(|error| error.to_string())?;
    let current =
        git_read::capture_head(Path::new(&root.path)).map_err(|error| error.to_string())?;
    root.open().map_err(|error| error.to_string())?;
    Ok(current)
}

fn compare(captured: GitCapture, current: Option<GitCapture>) -> RestoreGitCheck {
    if current.as_ref() == Some(&captured) {
        RestoreGitCheck::Unchanged
    } else {
        RestoreGitCheck::Changed {
            head_changed: current.as_ref().is_none_or(|now| now.head != captured.head),
            captured,
            current,
        }
    }
}
