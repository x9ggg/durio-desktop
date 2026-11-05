//! 越界访问的资源核对（票 08「资源与动作矩阵」「执行授权与生命周期」、票 25、票 57）。
//!
//! - 命令声明需要的资源（[`RequestedAccess`]）只是请求：宿主把它解析为实际路径与对象身份，与禁区重叠的一律拒绝，
//!   不经审批开放；超出有效授权的部分须用户批准。
//! - 批准作用于解析出的那个对象：执行前声明的路径仍须解析到同一实际路径、同一对象（[`still_same`]），
//!   否则视为资源已变化，原操作不执行。
//! - 保存的 Workspace 规则作用于保存时的实际路径：使用前重验它仍解析到自己、与禁区不重叠（[`rule_problem`]）。
//! - 监听例外（票 65，`listen`）的资源不是路径，是一个 loopback 端口，写作 `localhost:<端口>`：不碰文件系统，对象就是
//!   端口本身，只由放行了同一端口的授权覆盖（[`ExecutionGrant::listen`]）。

use std::path::Path;

use durio_protocol::control::{AccessAction, RequestedAccess};
use durio_protocol::supervisor::ExecutionGrant;
use serde::{Deserialize, Serialize};

/// 一项声明的资源经宿主解析后的事实。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    /// 命令声明的路径（相对路径按 Workspace 根）。
    pub requested: String,
    /// 解析时的实际路径（已解析链接）。
    pub resolved: String,
    pub action: AccessAction,
    /// 解析时实际对象的身份（卷 UUID 与卷内对象编号）。
    pub identity: String,
}

/// 解析命令声明的资源：相对路径按 Workspace 根；必须存在、与禁区不重叠，且所在卷能可靠识别对象。
/// 任一项不满足即返回原因（原操作不执行，也不发起审批）。
pub fn resolve(
    requested: &[RequestedAccess],
    workspace_root: &Path,
    denied: &[String],
) -> Result<Vec<Resource>, String> {
    requested
        .iter()
        .map(|access| {
            if access.action == AccessAction::Listen {
                return listened(access);
            }
            let real = real_path(&workspace_root.join(&access.path))
                .map_err(|why| format!("{}：{why}", access.path))?;
            if let Some(zone) = overlapping(&real, denied) {
                return Err(format!(
                    "{} 与禁区 {zone} 重叠，不能经审批开放",
                    access.path
                ));
            }
            let identity = identity(&real).map_err(|why| format!("{}：{why}", access.path))?;
            Ok(Resource {
                requested: access.path.clone(),
                resolved: real,
                action: access.action,
                identity,
            })
        })
        .collect()
}

/// 监听例外的端口：`localhost:<1–65535>`。
pub fn listen_port(path: &str) -> Option<u16> {
    path.strip_prefix("localhost:")?
        .parse()
        .ok()
        .filter(|port| *port > 0)
}

fn listened(access: &RequestedAccess) -> Result<Resource, String> {
    let port = listen_port(&access.path)
        .ok_or_else(|| format!("{}：监听例外须写作 localhost:<1–65535 的端口>", access.path))?;
    Ok(Resource {
        requested: access.path.clone(),
        resolved: access.path.clone(),
        action: AccessAction::Listen,
        identity: format!("tcp:{port}"),
    })
}

fn real_path(path: &Path) -> Result<String, String> {
    path.canonicalize()
        .map(|real| real.display().to_string())
        .map_err(|e| format!("无法核对实际位置（{e}）"))
}

/// 实际路径上对象的身份（卷 UUID 与卷内对象编号）。
fn identity(real: &str) -> Result<String, String> {
    use durio_platform::{Identified, Platform};
    let real = Path::new(real);
    let identified = std::fs::metadata(real)
        .and_then(|metadata| durio_platform::current().directory_identity(real, &metadata))
        .map_err(|e| format!("无法读取对象身份（{e}）"))?;
    match identified {
        Identified::Directory(id) => Ok(format!(
            "{}:{}",
            crate::blob_store::hex(&id.volume),
            id.object
        )),
        Identified::Unidentifiable { file_system } => Err(format!(
            "所在卷（{file_system}）不能可靠识别对象，无法核对之后是否仍是同一资源"
        )),
    }
}

/// 与 `path` 重叠（相同、在其内或包含它）的第一个禁区。
fn overlapping<'a>(path: &str, denied: &'a [String]) -> Option<&'a str> {
    denied
        .iter()
        .find(|zone| within(path, zone) || within(zone, path))
        .map(String::as_str)
}

/// `path` 是 `root` 本身或在其下（按路径分量比较，不是字符串前缀）。
fn within(path: &str, root: &str) -> bool {
    Path::new(path).starts_with(root)
}

/// 资源此刻仍是解析时的那个对象：声明的路径仍解析到同一实际路径，对象身份相同。
pub fn still_same(resource: &Resource, workspace_root: &Path) -> bool {
    if matches!(resource.action, AccessAction::Listen | AccessAction::Keep) {
        return true;
    }
    real_path(&workspace_root.join(&resource.requested)).is_ok_and(|real| {
        real == resource.resolved && identity(&real).is_ok_and(|id| id == resource.identity)
    })
}

/// 授权是否覆盖该资源：`write` 只由读写范围覆盖，`read` 由读写或只读范围覆盖，`listen` 只由放行了同一端口的授权覆盖；
/// `keep`（票 66 裁定 Q1）不被任何授权或规则覆盖，每次都要用户批准。
pub fn covered(grant: &ExecutionGrant, resource: &Resource) -> bool {
    if resource.action == AccessAction::Keep {
        return false;
    }
    if resource.action == AccessAction::Listen {
        return listen_port(&resource.resolved).is_some_and(|port| grant.listen.contains(&port));
    }
    let inside = |roots: &[String]| roots.iter().any(|root| within(&resource.resolved, root));
    inside(&grant.read_write) || (resource.action == AccessAction::Read && inside(&grant.read_only))
}

/// 把一项补充授权加入授权：`write` 入读写范围，`read` 入只读＋执行范围，`listen` 只放行该端口。
pub fn extend(grant: &mut ExecutionGrant, path: &str, action: AccessAction) {
    let roots = match action {
        AccessAction::Write => &mut grant.read_write,
        AccessAction::Read => &mut grant.read_only,
        AccessAction::Listen => {
            grant.listen.extend(listen_port(path));
            return;
        }
        AccessAction::Keep => return,
    };
    roots.push(path.to_owned());
}

/// 保存的规则此刻能否生效：保存时的实际路径仍解析到它自己（没有被换成指向别处的链接）且与禁区不重叠。
/// 能生效为 None，否则为原因。监听规则（`localhost:<端口>`）按端口重验。
pub fn rule_problem(path: &str, denied: &[String]) -> Option<String> {
    if path.starts_with("localhost:") {
        return listen_port(path)
            .is_none()
            .then(|| format!("{path} 不是有效的监听端口"));
    }
    match Path::new(path).canonicalize() {
        Err(e) => Some(format!("路径不可用（{e}）")),
        Ok(real) if real != Path::new(path) => Some(format!("路径现在解析到 {}", real.display())),
        Ok(_) => overlapping(path, denied).map(|zone| format!("与禁区 {zone} 重叠")),
    }
}

#[cfg(test)]
mod tests;
