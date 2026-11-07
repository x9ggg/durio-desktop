//! 被测输入清单：Workspace 中按快速打开同一规则列出的文件（Workspace 内的忽略规则与 `node_modules` 不在其中，
//! 票 52）及其磁盘版本。只读取，不写 Workspace。

use std::collections::BTreeMap;
use std::path::Path;

use durio_protocol::app::{FileVersion, ListFiles};
use serde::{Deserialize, Serialize};

use crate::editor::version;
use crate::project_files::{FILE_LIST_LIMIT, files};

/// 一次清单：路径（相对根目录）→ 磁盘版本，以及读不到的路径（清单超出上限时另有一条说明）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub files: BTreeMap<String, FileVersion>,
    pub unreadable: Vec<String>,
}

/// 此刻 `root` 的清单。
pub fn manifest(root: &Path) -> Manifest {
    let mut out = Manifest::default();
    let ListFiles::Listed {
        files: listed,
        truncated,
        unreadable,
    } = files(root, FILE_LIST_LIMIT)
    else {
        unreachable!("files 只列出，不拒绝");
    };
    out.unreadable = unreadable.into_iter().map(|u| u.path).collect();
    if truncated {
        out.unreadable
            .push(format!("（超过 {FILE_LIST_LIMIT} 个文件，其余未列入）"));
    }
    for path in listed {
        match std::fs::read(root.join(&path)) {
            Ok(bytes) => {
                out.files.insert(path, version(&bytes));
            }
            Err(_) => out.unreadable.push(path),
        }
    }
    out
}

/// 两次清单之间：内容改变或消失的路径，以及新出现的路径（各按路径排序）。
pub fn drift(before: &Manifest, after: &Manifest) -> (Vec<String>, Vec<String>) {
    let changed = before
        .files
        .iter()
        .filter(|(path, v)| after.files.get(*path) != Some(v))
        .map(|(path, _)| path.clone())
        .collect();
    let created = after
        .files
        .keys()
        .filter(|path| !before.files.contains_key(*path))
        .cloned()
        .collect();
    (changed, created)
}
