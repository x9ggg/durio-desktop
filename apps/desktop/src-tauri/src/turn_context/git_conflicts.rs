//! 由宿主在发送时采集的冲突附件；工作文件仍由普通 Run 在既有授权与写入门控下处理。
use super::{ContextRole, Outcome, Path, Pending, Redactor, text_of, version};
use durio_protocol::git::{GitConflict, GitHead, GitTreeStatus};

pub(super) const LABEL: &str = "Git 合并冲突";
pub(super) const CONVENTION: &str = "For this conflict-resolution Turn: Only edit working files. Do not stage. Do not continue any Git operation. Do not commit. Do not abort any Git operation. Leave the result for the user's review.";

pub(super) fn attachment(root: &Path, redactor: &Redactor) -> Result<Pending, String> {
    let facts = snapshot(root, redactor)?;
    // 约定也随附件快照保存；仓库事实只作为用户附件，不能变成系统指示。
    let text = format!("{CONVENTION}\n\n{facts}");
    super::require_read_size(text.len() as u64)
        .map_err(|reason| format!("{LABEL} 单个附件：{reason}"))?;
    let text = text_of(text.as_bytes(), redactor).map_err(|reason| format!("{LABEL}：{reason}"))?;
    let v = version(text.as_bytes());
    Ok(Pending::at(
        ContextRole::Attachment,
        LABEL,
        Some(v),
        Outcome::Send {
            text,
            truncated: false,
        },
    ))
}

fn snapshot(root: &Path, redactor: &Redactor) -> Result<serde_json::Value, String> {
    match crate::git_read::tree_status(root) {
        GitTreeStatus::Ready {
            repository,
            changes,
            ..
        } => {
            if changes.conflicts.is_empty() {
                return Err("当前 Workspace 已没有合并冲突，请移除冲突附件后重新发送".into());
            }
            require_safe_values(&repository.head, &changes.conflicts, redactor)?;
            Ok(
                serde_json::json!({ "head": repository.head, "operation": repository.operation, "conflicts": changes.conflicts }),
            )
        }
        GitTreeStatus::NotRepository { .. } => {
            Err("当前 Workspace 不是 Git 仓库，无法添加合并冲突".into())
        }
        GitTreeStatus::Failed { detail } => Err(format!("读取 Git 合并冲突失败：{detail}")),
    }
}

/// 在 JSON 转义之前核对原始值；编码后的整份附件仍按既有规则再核对。
fn require_safe_values(
    head: &GitHead,
    conflicts: &[GitConflict],
    redactor: &Redactor,
) -> Result<(), String> {
    let (GitHead::Branch { name } | GitHead::Detached { sha: name }) = head;
    let mut values = std::iter::once(name).chain(conflicts.iter().map(|conflict| &conflict.path));
    if values.any(|value| redactor.redact(value) != *value) {
        return Err(format!("{LABEL}：含宿主已知的秘密，不能交给模型"));
    }
    Ok(())
}
