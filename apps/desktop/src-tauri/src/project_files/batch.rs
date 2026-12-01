//! 文件树批量移动与批量移到废纸篓（票 158）：
//! - 按路径分量、严格限定同一 Workspace 折叠已被选中父目录涵盖的冗余子项（若选中父目录失败，被折叠子项绝不记为成功）；
//! - 显式绑定来源与目标 Workspace 身份，宿主拒绝跨 Workspace 移动；
//! - 逐项在临发布前重新核对源 `object_id` 与目标目录身份，经 `begin_publication_for` 执行并按两段式写入 `file_operation` 表。

use std::collections::{HashMap, HashSet};
use std::path::{Component, PathBuf};

use durio_platform::DirectoryIdentity;
use durio_protocol::app::{
    BatchDeleteOutcome, BatchDeleteRequest, BatchDeletedItem, BatchFailedItem, BatchFileItem,
    BatchFoldedItem, BatchMoveOutcome, BatchMoveRequest, BatchMovedItem, FileOperation,
    FileOperationOutcome,
};

use super::{ProjectFiles, relative};

/// 经同 Workspace 折叠后需要实际执行的活动条目及其规范化匹配键。
struct ActiveItem {
    item: BatchFileItem,
    /// 与 `FoldedSpec.covered_by_key` 一致的匹配键（合法非空相对路径按 `Normal` 分量规范化，非法路径保留原串）。
    key_path: String,
}

/// 一项被同 Workspace 内已选祖先涵盖（或重复选择）的待折叠条目。
struct FoldedSpec {
    workspace_id: String,
    path: String,
    covered_by: String,
    covered_by_key: String,
}

impl ProjectFiles {
    /// 同一 Workspace 内的批量移动（票 158）。跨 Workspace 请求整批拒绝，不改动磁盘。
    pub fn batch_move(&self, request: &BatchMoveRequest) -> Result<BatchMoveOutcome, String> {
        self.batch_move_impl(request, |_, _| {})
    }

    /// 测试接缝：在每项进入 `begin_publication_for` 之前执行回调，以便确定性验证临发布复核。
    #[cfg(test)]
    pub(super) fn batch_move_with_hook(
        &self,
        request: &BatchMoveRequest,
        before_item: impl FnMut(usize, &BatchFileItem),
    ) -> Result<BatchMoveOutcome, String> {
        self.batch_move_impl(request, before_item)
    }

    fn batch_move_impl(
        &self,
        request: &BatchMoveRequest,
        mut before_item: impl FnMut(usize, &BatchFileItem),
    ) -> Result<BatchMoveOutcome, String> {
        if request.source_workspace_id != request.target_workspace_id {
            return Ok(BatchMoveOutcome::CrossWorkspace {
                source_workspace_id: request.source_workspace_id.clone(),
                target_workspace_id: request.target_workspace_id.clone(),
            });
        }
        if let Some(other) = request
            .items
            .iter()
            .find(|item| item.workspace_id != request.target_workspace_id)
        {
            return Ok(BatchMoveOutcome::CrossWorkspace {
                source_workspace_id: other.workspace_id.clone(),
                target_workspace_id: request.target_workspace_id.clone(),
            });
        }

        let (active, folded_specs) = fold_batch_items(&request.items);
        let (mut expected_target_object, mut expected_target_identity) =
            self.snapshot_initial_target(request, &active)?;

        let mut succeeded = Vec::new();
        let mut succeeded_keys: HashSet<(&str, &str)> = HashSet::new();
        let mut failed = Vec::new();
        for (index, entry) in active.iter().enumerate() {
            before_item(index, &entry.item);
            let outcome = self.move_one_in_batch(
                &entry.item,
                &request.target_dir,
                &mut expected_target_object,
                &mut expected_target_identity,
            )?;
            match outcome {
                Ok(moved) => {
                    succeeded_keys
                        .insert((entry.item.workspace_id.as_str(), entry.key_path.as_str()));
                    succeeded.push(moved);
                }
                Err(failure) => failed.push(failure),
            }
        }

        let folded = finish_folded(folded_specs, &succeeded_keys);

        Ok(BatchMoveOutcome::Completed {
            workspace_id: request.target_workspace_id.clone(),
            target_dir: request.target_dir.clone(),
            succeeded,
            failed,
            folded,
        })
    }

    /// 批次开始前为目标目录拍下初始身份基线：即使首项因源对象变化失败，后续项仍能检测目标目录被中途替换。
    fn snapshot_initial_target(
        &self,
        request: &BatchMoveRequest,
        active: &[ActiveItem],
    ) -> Result<(Option<String>, Option<DirectoryIdentity>), String> {
        let mut expected_object = request.target_dir_object.clone();
        let mut expected_identity = None;
        if active.is_empty() {
            return Ok((expected_object, expected_identity));
        }
        if let Ok(root) = self.workbench.root_of(&request.target_workspace_id)?
            && let Ok(verified) = self.resolve_target_dir(
                &root,
                &request.target_dir,
                expected_object.as_deref(),
                None,
            )
        {
            if expected_object.is_none() {
                expected_object = Some(verified.object);
            }
            expected_identity = verified.identity;
        }
        Ok((expected_object, expected_identity))
    }

    fn move_one_in_batch(
        &self,
        item: &BatchFileItem,
        target_dir: &str,
        expected_target_object: &mut Option<String>,
        expected_target_identity: &mut Option<DirectoryIdentity>,
    ) -> Result<Result<BatchMovedItem, BatchFailedItem>, String> {
        let (workspace, _publication) = match self
            .workbench
            .begin_publication_for(&item.workspace_id, &self.writes)?
        {
            Ok(writable) => writable,
            Err(reason) => {
                return Ok(Err(BatchFailedItem {
                    workspace_id: item.workspace_id.clone(),
                    path: item.path.clone(),
                    outcome: FileOperationOutcome::Refused { reason },
                }));
            }
        };
        let root = PathBuf::from(&workspace.root_path);
        let (planned, verified_target) = match self.plan_move(
            &workspace.id,
            &root,
            &item.path,
            &item.object,
            target_dir,
            expected_target_object.as_deref(),
            *expected_target_identity,
        )? {
            Ok(plan) => plan,
            Err(outcome) => {
                return Ok(Err(BatchFailedItem {
                    workspace_id: workspace.id,
                    path: item.path.clone(),
                    outcome,
                }));
            }
        };
        if expected_target_object.is_none() {
            *expected_target_object = Some(verified_target.object);
        }
        if expected_target_identity.is_none() {
            *expected_target_identity = verified_target.identity;
        }
        let op = FileOperation::Move {
            path: item.path.clone(),
            object: item.object.clone(),
            target_dir: target_dir.to_owned(),
        };
        let outcome = self.recorded(&workspace.id, &op, || self.execute(&root, planned));
        Ok(match outcome {
            FileOperationOutcome::Done {
                path: to_path,
                absolute: to_absolute,
                previous,
            } => Ok(BatchMovedItem {
                workspace_id: workspace.id,
                from_path: item.path.clone(),
                to_path,
                from_absolute: previous.unwrap_or_default(),
                to_absolute,
            }),
            other => Err(BatchFailedItem {
                workspace_id: workspace.id,
                path: item.path.clone(),
                outcome: other,
            }),
        })
    }

    /// 批量移到废纸篓（票 158）：按路径分量在同 Workspace 内折叠冗余子项，逐项临发布核对对象身份后移入废纸篓。
    pub fn batch_delete(&self, request: &BatchDeleteRequest) -> Result<BatchDeleteOutcome, String> {
        self.batch_delete_impl(request, |_, _| {})
    }

    /// 测试接缝：在每项进入 `begin_publication_for` 之前执行回调。
    #[cfg(test)]
    pub(super) fn batch_delete_with_hook(
        &self,
        request: &BatchDeleteRequest,
        before_item: impl FnMut(usize, &BatchFileItem),
    ) -> Result<BatchDeleteOutcome, String> {
        self.batch_delete_impl(request, before_item)
    }

    fn batch_delete_impl(
        &self,
        request: &BatchDeleteRequest,
        mut before_item: impl FnMut(usize, &BatchFileItem),
    ) -> Result<BatchDeleteOutcome, String> {
        let (active, folded_specs) = fold_batch_items(&request.items);
        let mut succeeded = Vec::new();
        let mut succeeded_keys: HashSet<(&str, &str)> = HashSet::new();
        let mut failed = Vec::new();
        for (index, entry) in active.iter().enumerate() {
            before_item(index, &entry.item);
            match self.delete_one_in_batch(&entry.item)? {
                Ok(deleted) => {
                    succeeded_keys
                        .insert((entry.item.workspace_id.as_str(), entry.key_path.as_str()));
                    succeeded.push(deleted);
                }
                Err(failure) => failed.push(failure),
            }
        }
        let folded = finish_folded(folded_specs, &succeeded_keys);
        Ok(BatchDeleteOutcome {
            succeeded,
            failed,
            folded,
        })
    }

    fn delete_one_in_batch(
        &self,
        item: &BatchFileItem,
    ) -> Result<Result<BatchDeletedItem, BatchFailedItem>, String> {
        let (workspace, _publication) = match self
            .workbench
            .begin_publication_for(&item.workspace_id, &self.writes)?
        {
            Ok(writable) => writable,
            Err(reason) => {
                return Ok(Err(BatchFailedItem {
                    workspace_id: item.workspace_id.clone(),
                    path: item.path.clone(),
                    outcome: FileOperationOutcome::Refused { reason },
                }));
            }
        };
        let root = PathBuf::from(&workspace.root_path);
        let planned = match self.plan_delete(&workspace.id, &root, &item.path, &item.object)? {
            Ok(planned) => planned,
            Err(outcome) => {
                return Ok(Err(BatchFailedItem {
                    workspace_id: workspace.id,
                    path: item.path.clone(),
                    outcome,
                }));
            }
        };
        let op = FileOperation::Delete {
            path: item.path.clone(),
            object: item.object.clone(),
        };
        let outcome = self.recorded(&workspace.id, &op, || self.execute(&root, planned));
        Ok(match outcome {
            FileOperationOutcome::Done { path, absolute, .. } => Ok(BatchDeletedItem {
                workspace_id: workspace.id,
                path,
                absolute,
            }),
            other => Err(BatchFailedItem {
                workspace_id: workspace.id,
                path: item.path.clone(),
                outcome: other,
            }),
        })
    }
}

/// 按路径分量且严格限定同一 Workspace 折叠冗余子项（与规范化后的重复项）：
/// - 只有合法的非空相对路径可以折叠同 Workspace 内以它为严格分量前缀的后代；
/// - 同一项（含重复出现的子项）存在多个已选祖先时，统一绑定到最浅层的活动祖先，确保 `ancestor_succeeded` 始终对应实际执行的祖先；
/// - 规范化 `Normal` 路径分量，使 `dir` 与 `dir/`、`a//b` 等等价路径按同一键去重与匹配；
/// - 跨 Workspace 同名路径绝不互相折叠；`dir` 绝不折叠 `dir-2/a.ts`。
fn fold_batch_items(items: &[BatchFileItem]) -> (Vec<ActiveItem>, Vec<FoldedSpec>) {
    // 1. 先按 Workspace 收集全部合法非空相对路径的规范化候选，去重并按分量深度从浅到深排序。
    let mut candidate_seen: HashSet<(&str, String)> = HashSet::new();
    let mut candidates_by_ws: HashMap<&str, Vec<(String, usize)>> = HashMap::new();
    for item in items {
        if let Some((norm, depth)) = normalized_relative(&item.path)
            && candidate_seen.insert((item.workspace_id.as_str(), norm.clone()))
        {
            candidates_by_ws
                .entry(item.workspace_id.as_str())
                .or_default()
                .push((norm, depth));
        }
    }
    for list in candidates_by_ws.values_mut() {
        list.sort_by_key(|(_, depth)| *depth);
    }

    // 2. 单遍扫描：优先绑定同 Workspace 最浅层的严格分量前缀活动祖先，再对活动项本身按规范键去重。
    let mut seen_active: HashSet<(String, String)> = HashSet::new();
    let mut active = Vec::with_capacity(items.len());
    let mut folded = Vec::new();
    for item in items {
        if let Some((norm, depth)) = normalized_relative(&item.path) {
            let covering = candidates_by_ws
                .get(item.workspace_id.as_str())
                .and_then(|list| {
                    list.iter()
                        .take_while(|(_, anc_depth)| *anc_depth < depth)
                        .find(|(anc, _)| is_strict_component_prefix(anc, &norm))
                        .map(|(anc, _)| anc.clone())
                });
            if let Some(covered_by) = covering {
                folded.push(FoldedSpec {
                    workspace_id: item.workspace_id.clone(),
                    path: item.path.clone(),
                    covered_by_key: covered_by.clone(),
                    covered_by,
                });
            } else if seen_active.insert((item.workspace_id.clone(), norm.clone())) {
                active.push(ActiveItem {
                    item: item.clone(),
                    key_path: norm,
                });
            } else {
                folded.push(FoldedSpec {
                    workspace_id: item.workspace_id.clone(),
                    path: item.path.clone(),
                    covered_by_key: norm.clone(),
                    covered_by: norm,
                });
            }
        } else if seen_active.insert((item.workspace_id.clone(), item.path.clone())) {
            active.push(ActiveItem {
                item: item.clone(),
                key_path: item.path.clone(),
            });
        } else {
            folded.push(FoldedSpec {
                workspace_id: item.workspace_id.clone(),
                path: item.path.clone(),
                covered_by: item.path.clone(),
                covered_by_key: item.path.clone(),
            });
        }
    }
    (active, folded)
}

/// 将 `relative(path)` 接受的非空相对路径规范化为 `/` 连接的 `Normal` 分量序列并返回深度。
fn normalized_relative(path: &str) -> Option<(String, usize)> {
    let rel = relative(path)?;
    let parts: Vec<&str> = rel
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        return None;
    }
    Some((parts.join("/"), parts.len()))
}

fn is_strict_component_prefix(ancestor: &str, descendant: &str) -> bool {
    descendant.len() > ancestor.len()
        && descendant.starts_with(ancestor)
        && descendant.as_bytes()[ancestor.len()] == b'/'
}

fn finish_folded(
    specs: Vec<FoldedSpec>,
    succeeded_keys: &HashSet<(&str, &str)>,
) -> Vec<BatchFoldedItem> {
    specs
        .into_iter()
        .map(|spec| {
            let ancestor_succeeded = succeeded_keys
                .contains(&(spec.workspace_id.as_str(), spec.covered_by_key.as_str()));
            BatchFoldedItem {
                workspace_id: spec.workspace_id,
                path: spec.path,
                covered_by: spec.covered_by,
                ancestor_succeeded,
            }
        })
        .collect()
}
