//! 项目工具链（票 54；票 21「项目工具链」、票 25 HOME 替换与工具链资源）：一次性发现 Node 与包管理器的
//! 候选，用户明确确认后登记到核心库；每次读取与每次使用前按文件系统现状核对登记的路径与身份。
//!
//! - 发现：登录 shell 报告的 PATH，加已知安装根（Homebrew、nvm、fnm、volta、mise、asdf）。只读文件系统，
//!   不运行任何工具，不安装、不改动工具链。随包 Node 只供 durio 自身使用，从不作为候选。
//! - 登记：宿主按此刻读到的重新核对用户所选，与确认时看到的一致才整体替换登记（一个事务）。
//! - 核对：不保存「核对通过」：可用与否每次按现状判断，旧结果不会掩盖此刻的缺失或变化。只核对路径与身份，
//!   能否实际运行由首次受限执行确认。
//! - [`Toolchain::view`] 的 `execution`：受限执行（票 55）构造环境与 Seatbelt profile 的依据，
//!   只在登记的工具此刻都与登记时一致时给出。

use std::collections::BTreeSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::AsyncReadExt;

use durio_platform::{
    AccessFailure, DirectoryIdentity, GroupStop, Identified, Leader, Platform, StopPlan, stop_group,
};
use durio_protocol::app::{
    CommandLineTools, ExecutionBasis, LoginPathProbe, NotRegisteredReason, RegisterToolchain,
    RegisteredTool, ToolCandidate, ToolCheck, ToolKind, ToolProblem, ToolResource, ToolSource,
    ToolchainDiscovery, ToolchainView, UnusableTool,
};

use crate::store::CoreStore;
use crate::supervisor::EXEC_PATH;

/// 发现的种类与命令名，也是登记后的排列顺序。
const KINDS: [(ToolKind, &str); 3] = [
    (ToolKind::Node, "node"),
    (ToolKind::Npm, "npm"),
    (ToolKind::Pnpm, "pnpm"),
];

/// 登录 shell 输出中 PATH 所在行的前缀；rc 文件可能向标准输出打印其他内容。
const PATH_MARKER: &str = "__DURIO_LOGIN_PATH__=";

/// 工具链需要的平台服务（mach-lookup）例外（票 25：TLS 信任评估与 `fs.watch` 所需；凭证类不在其中）。
const PLATFORM_SERVICES: [&str; 2] = ["com.apple.trustd.agent", "com.apple.FSEvents"];

/// pnpm 12 的原生 store 把操作锁目录写死在这个前缀加用户 ID 上，不认 TMPDIR（票 25 按字面路径授予）。
const PNPM_LOCKS: &str = "/private/tmp/pnpm-store-operation-locks-";

/// 发现与核对用到的位置。
pub struct Locations {
    /// 账户记录中的主目录：nvm、fnm、volta、mise、asdf 的安装根在其下；只读目录不能是它或它的上级。
    pub home: PathBuf,
    /// Homebrew 前缀。
    pub homebrew: PathBuf,
    pub command_line_tools: PathBuf,
    /// 随包 Node 可执行文件：它的安装目录不提供候选。
    pub bundled_node: PathBuf,
    /// durio 的控制数据（应用数据区、系统凭证库）：只读目录不能与它们互相包含。
    pub control: Vec<PathBuf>,
    /// 临时目录：只读目录不能是它们或其上级。
    pub temp_roots: Vec<PathBuf>,
    /// 执行侧数据区里的替代 home（票 25）：corepack 的目录放在其下。
    pub exec_home: PathBuf,
    pub login_shell: LoginShell,
}

pub struct LoginShell {
    /// 账户记录中的登录 shell；读不到时为原因。
    pub program: Result<PathBuf, String>,
    /// 等待登录 shell 报告 PATH 的时限；rc 文件卡住时到期终止。
    pub timeout: Duration,
}

impl Locations {
    /// 本机的位置：Apple Silicon 的 Homebrew、系统的 Command Line Tools 与临时目录。
    pub fn system(
        home: PathBuf,
        data_area: &Path,
        bundled_node: PathBuf,
        exec_home: PathBuf,
    ) -> Self {
        let platform = durio_platform::current();
        let credentials = platform.credential_store(&home);
        Self {
            control: vec![data_area.to_path_buf(), credentials],
            home,
            homebrew: PathBuf::from("/opt/homebrew"),
            command_line_tools: PathBuf::from("/Library/Developer/CommandLineTools"),
            bundled_node,
            temp_roots: vec![
                PathBuf::from("/private/tmp"),
                PathBuf::from("/private/var/folders"),
            ],
            exec_home,
            login_shell: LoginShell {
                program: platform.login_shell().map_err(|e| e.to_string()),
                timeout: Duration::from_secs(10),
            },
        }
    }

    /// 已知安装根：(来源, 位置, 每个版本一个子目录时版本目录内的 bin)。
    fn known_roots(&self) -> [(ToolSource, PathBuf, Option<&'static str>); 7] {
        let home = |sub: &str| self.home.join(sub);
        [
            (ToolSource::Homebrew, self.homebrew.clone(), None),
            (ToolSource::Nvm, home(".nvm/versions/node"), Some("bin")),
            (
                ToolSource::Fnm,
                home(".local/share/fnm/node-versions"),
                Some("installation/bin"),
            ),
            (
                ToolSource::Fnm,
                home("Library/Application Support/fnm/node-versions"),
                Some("installation/bin"),
            ),
            (ToolSource::Volta, home(".volta"), None),
            (
                ToolSource::Mise,
                home(".local/share/mise/installs/node"),
                Some("bin"),
            ),
            (ToolSource::Asdf, home(".asdf/installs/nodejs"), Some("bin")),
        ]
    }

    /// 已知安装根下可能放着命令的目录。
    fn known_bin_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![];
        for (_, base, versions) in self.known_roots() {
            let Some(bin) = versions else {
                dirs.push(base.join("bin"));
                continue;
            };
            let mut children: Vec<PathBuf> = std::fs::read_dir(&base)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            children.sort();
            dirs.extend(children.into_iter().map(|child| child.join(bin)));
        }
        dirs
    }

    /// `real` 所在的安装目录及其来源：已知安装根，否则为 `bin` 上一级（只在 PATH 上找到）。
    fn install_root(&self, real: &Path) -> (ToolSource, PathBuf) {
        for (source, base, versions) in self.known_roots() {
            let Ok(rest) = real.strip_prefix(&base) else {
                continue;
            };
            let version = rest.components().next().filter(|_| versions.is_some());
            return (source, version.map_or(base.clone(), |v| base.join(v)));
        }
        (ToolSource::LoginPath, prefix_of(real))
    }

    /// 只读访问 `dir` 是否过宽。
    fn too_broad(&self, dir: &Path) -> bool {
        self.home.starts_with(dir)
            || self.temp_roots.iter().any(|temp| temp.starts_with(dir))
            || self
                .control
                .iter()
                .any(|control| control.starts_with(dir) || dir.starts_with(control))
    }
}

/// 命令所在安装前缀：最近的 `bin` 目录的上一级；没有 `bin` 时为所在目录。
fn prefix_of(real: &Path) -> PathBuf {
    let dir = real.parent().unwrap_or(real);
    dir.ancestors()
        .find(|a| a.file_name().is_some_and(|name| name == "bin"))
        .and_then(Path::parent)
        .unwrap_or(dir)
        .to_path_buf()
}

/// 文件对象的身份与内容指纹：同一对象被原地改写时大小或修改时间改变。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileIdentity {
    pub object: DirectoryIdentity,
    pub size: u64,
    pub modified_ns: i64,
}

fn object_text(object: &DirectoryIdentity) -> String {
    let volume: String = object.volume.iter().map(|b| format!("{b:02x}")).collect();
    format!("{volume}/{}", object.object)
}

impl FileIdentity {
    fn text(&self) -> String {
        format!(
            "{} size={} mtime={}",
            object_text(&self.object),
            self.size,
            self.modified_ns
        )
    }
}

/// 宿主读到的一个工具：候选的全部事实，连同可比较的身份。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub kind: ToolKind,
    pub command: String,
    pub real_path: String,
    pub source: ToolSource,
    pub file: FileIdentity,
    pub resources: Vec<(String, DirectoryIdentity)>,
}

impl Inspected {
    pub fn candidate(&self) -> ToolCandidate {
        ToolCandidate {
            kind: self.kind,
            command: self.command.clone(),
            real_path: self.real_path.clone(),
            identity: self.file.text(),
            source: self.source,
            resources: self
                .resources
                .iter()
                .map(|(path, object)| ToolResource {
                    path: path.clone(),
                    identity: object_text(object),
                })
                .collect(),
        }
    }

    fn command_dir(&self) -> PathBuf {
        Path::new(&self.command)
            .parent()
            .expect("命令路径是目录加命令名")
            .to_path_buf()
    }
}

fn problem(error: &std::io::Error) -> ToolProblem {
    let detail = error.to_string();
    match durio_platform::current().access_failure(error) {
        AccessFailure::Missing => ToolProblem::Missing { detail },
        _ => ToolProblem::Unreadable { detail },
    }
}

/// `path` 上对象的身份；`metadata` 是刚从它读到的元数据。
fn identify(path: &Path, metadata: &std::fs::Metadata) -> Result<DirectoryIdentity, ToolProblem> {
    match durio_platform::current()
        .directory_identity(path, metadata)
        .map_err(|e| problem(&e))?
    {
        Identified::Directory(identity) => Ok(identity),
        Identified::Unidentifiable { file_system } => {
            Err(ToolProblem::UnidentifiableVolume { file_system })
        }
    }
}

fn identify_dir(dir: &Path) -> Result<DirectoryIdentity, ToolProblem> {
    let metadata = std::fs::metadata(dir).map_err(|e| problem(&e))?;
    identify(dir, &metadata)
}

/// 命令所在目录解析链接后的真实路径加命令名；目录解析不了时原样。
fn normalized(command: &Path) -> PathBuf {
    let name = command.file_name().unwrap_or_default();
    command
        .parent()
        .and_then(|dir| dir.canonicalize().ok())
        .map_or(command.to_path_buf(), |dir| dir.join(name))
}

/// 读取 `command`：解析链接、确认是可执行的普通文件、定出安装目录与只读资源并取得各自的身份。
fn inspect(
    kind: ToolKind,
    command: &Path,
    locations: &Locations,
) -> Result<Inspected, ToolProblem> {
    let command = normalized(command);
    let real = command.canonicalize().map_err(|e| problem(&e))?;
    let metadata = std::fs::metadata(&real).map_err(|e| problem(&e))?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
        return Err(ToolProblem::NotExecutable);
    }
    let object = identify(&real, &metadata)?;
    let bundled_node = normalized(&locations.bundled_node);
    let bundled = prefix_of(&bundled_node.canonicalize().unwrap_or(bundled_node));
    if real.starts_with(&bundled) {
        return Err(ToolProblem::BundledRuntime {
            root: bundled.display().to_string(),
        });
    }
    let (source, root) = locations.install_root(&real);
    let resources = resources(&root, command.parent().expect("命令有所在目录"), locations)?;
    use std::os::unix::fs::MetadataExt;
    Ok(Inspected {
        kind,
        command: command.display().to_string(),
        real_path: real.display().to_string(),
        source,
        file: FileIdentity {
            object,
            size: metadata.size(),
            modified_ns: metadata.mtime() * 1_000_000_000 + metadata.mtime_nsec(),
        },
        resources,
    })
}

/// 安装目录，以及不在其中时命令所在的目录；各自核对不过宽并取得身份。
fn resources(
    root: &Path,
    command_dir: &Path,
    locations: &Locations,
) -> Result<Vec<(String, DirectoryIdentity)>, ToolProblem> {
    let dirs = if command_dir.starts_with(root) {
        vec![root]
    } else {
        vec![root, command_dir]
    };
    dirs.into_iter()
        .map(|dir| {
            if locations.too_broad(dir) {
                return Err(ToolProblem::BroadResource {
                    path: dir.display().to_string(),
                });
            }
            Ok((dir.display().to_string(), identify_dir(dir)?))
        })
        .collect()
}

/// 已登记工具此刻的核对结果。
fn check(registered: &Inspected, locations: &Locations) -> ToolCheck {
    let found = match inspect(registered.kind, Path::new(&registered.command), locations) {
        Ok(found) => found,
        Err(problem) => return ToolCheck::Problem { problem },
    };
    let problem = if found.real_path != registered.real_path {
        Some(ToolProblem::Moved {
            now_at: found.real_path,
        })
    } else if found.file.object != registered.file.object {
        Some(ToolProblem::Replaced)
    } else if found.file != registered.file {
        Some(ToolProblem::Modified)
    } else {
        // 此刻的只读目录由上面的读取得出：实际文件未变时路径相同，只有身份可能不同。目录不存在时
        // 上面的读取已经失败。
        registered
            .resources
            .iter()
            .find(|resource| !found.resources.contains(resource))
            .map(|(path, _)| ToolProblem::ResourceReplaced { path: path.clone() })
    };
    problem.map_or(ToolCheck::Matches, |problem| ToolCheck::Problem { problem })
}

/// 读完登录 shell 的标准输出并等它退出。
async fn report_of(
    child: &mut tokio::process::Child,
) -> std::io::Result<(Vec<u8>, std::process::ExitStatus)> {
    let mut stdout = child.stdout.take().expect("stdout 已设为 piped");
    let mut bytes = Vec::new();
    stdout.read_to_end(&mut bytes).await?;
    child.wait().await.map(|status| (bytes, status))
}

/// 到期未报告的登录 shell：收束它的整个进程组（票 59，[`stop_group`]），组里没有运行中的成员之后才回收它。
/// 返回收束结果的说明。
async fn cut_off(child: &mut tokio::process::Child, leader: u32) -> String {
    let plan = StopPlan {
        grace: Duration::ZERO,
        kill_wait: crate::supervisor::KILL_WAIT,
    };
    let stopped = stop_group(&durio_platform::current(), leader, Leader::Owned, plan).await;
    let _ = child.try_wait();
    match stopped {
        GroupStop::Collected { .. } => "已终止".to_owned(),
        other => format!("已强制终止，但收束未能确认：{other:?}"),
    }
}

/// 运行登录 shell（不继承宿主环境），取它报告的 PATH。到期未报告时终止它的整个进程组。
async fn probe_login_path(shell: &LoginShell, home: &Path) -> LoginPathProbe {
    let program = match &shell.program {
        Ok(program) => program,
        Err(detail) => {
            return LoginPathProbe::Failed {
                shell: String::new(),
                detail: detail.clone(),
            };
        }
    };
    let failed = |detail| LoginPathProbe::Failed {
        shell: program.display().to_string(),
        detail,
    };
    let platform = durio_platform::current();
    let mut command = tokio::process::Command::new(program);
    command
        .args([
            "-l",
            "-c",
            &format!("printf '\\n{PATH_MARKER}%s\\n' \"$PATH\""),
        ])
        .env_clear()
        .env("HOME", home)
        .env("SHELL", program)
        .env("PATH", EXEC_PATH)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    platform.own_process_group(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(e) => return failed(format!("无法启动登录 shell：{e}")),
    };
    let leader = child.id().expect("刚拉起的子进程有 pid");
    let reported = tokio::time::timeout(shell.timeout, report_of(&mut child)).await;
    let Ok(output) = reported else {
        let collected = cut_off(&mut child, leader).await;
        return failed(format!(
            "登录 shell {} s 内没有报告 PATH，{collected}",
            shell.timeout.as_secs_f64()
        ));
    };
    let (output, status) = match output {
        Ok(output) => output,
        Err(e) => return failed(format!("读取登录 shell 输出失败：{e}")),
    };
    let stdout = String::from_utf8_lossy(&output);
    match stdout
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix(PATH_MARKER))
    {
        Some(path) => LoginPathProbe::Read {
            shell: program.display().to_string(),
            entries: path
                .split(':')
                .filter(|entry| entry.starts_with('/'))
                .map(str::to_owned)
                .collect(),
        },
        None => failed(format!("登录 shell 没有报告 PATH（{status}）")),
    }
}

/// 在 `dirs` 里按顺序找各种工具；同一命令只列一次。
fn scan(dirs: &[PathBuf], locations: &Locations) -> (Vec<ToolCandidate>, Vec<UnusableTool>) {
    let mut seen = BTreeSet::new();
    let (mut candidates, mut unusable) = (vec![], vec![]);
    for dir in dirs {
        for (kind, name) in KINDS {
            let command = dir.join(name);
            if std::fs::symlink_metadata(&command).is_err() || !seen.insert(normalized(&command)) {
                continue;
            }
            match inspect(kind, &command, locations) {
                Ok(found) => candidates.push(found.candidate()),
                Err(problem) => unusable.push(UnusableTool {
                    kind,
                    command: normalized(&command).display().to_string(),
                    problem,
                }),
            }
        }
    }
    (candidates, unusable)
}

/// 项目工具链的发现、登记与核对。
pub struct Toolchain {
    store: Arc<Mutex<CoreStore>>,
    locations: Arc<Locations>,
}

impl Toolchain {
    /// 夹具只提供自己创建的确切命令路径；仍由实际消费者的位置分类／核对，再走正常 register。
    #[cfg(test)]
    pub(crate) fn candidate_for_test(
        &self,
        kind: ToolKind,
        command: &Path,
    ) -> Result<ToolCandidate, ToolProblem> {
        inspect(kind, command, &self.locations).map(|tool| tool.candidate())
    }

    pub fn new(store: Arc<Mutex<CoreStore>>, locations: Locations) -> Self {
        Self {
            store,
            locations: Arc::new(locations),
        }
    }

    /// 一次发现：先问登录 shell 的 PATH，再在其中与已知安装根下找。不登记任何东西。
    pub async fn discover(&self) -> ToolchainDiscovery {
        let locations = self.locations.clone();
        let login_path = probe_login_path(&locations.login_shell, &locations.home).await;
        tokio::task::spawn_blocking(move || {
            let mut dirs: Vec<PathBuf> = match &login_path {
                LoginPathProbe::Read { entries, .. } => entries.iter().map(PathBuf::from).collect(),
                LoginPathProbe::Failed { .. } => vec![],
            };
            dirs.extend(locations.known_bin_dirs());
            let (candidates, unusable) = scan(&dirs, &locations);
            let missing = KINDS
                .iter()
                .map(|(kind, _)| *kind)
                .filter(|kind| !candidates.iter().any(|c| c.kind == *kind))
                .collect();
            ToolchainDiscovery {
                login_path,
                candidates,
                unusable,
                missing,
            }
        })
        .await
        .expect("发现工具链的任务不会 panic")
    }

    /// 用户确认的选择：按此刻读到的重新核对，与确认时看到的完全一致才整体替换登记。读文件系统，
    /// 调用方不要在异步运行时的工作线程上直接调用。
    pub fn register(&self, selection: &[ToolCandidate]) -> RegisterToolchain {
        let reason = match self.confirm(selection) {
            Err(reason) => reason,
            Ok(tools) => match self.save(&tools).and_then(|()| self.view()) {
                Ok(toolchain) => return RegisterToolchain::Registered { toolchain },
                Err(detail) => NotRegisteredReason::Store { detail },
            },
        };
        RegisterToolchain::NotRegistered { reason }
    }

    /// 整体替换登记。保存成功但读回失败时同样报告核心库失败：以之后重新读取到的登记为准。
    fn save(&self, tools: &[Inspected]) -> Result<(), String> {
        CoreStore::lock(&self.store)?
            .replace_toolchain(tools)
            .map_err(|e| format!("保存工具链登记失败：{e}"))
    }

    fn confirm(&self, selection: &[ToolCandidate]) -> Result<Vec<Inspected>, NotRegisteredReason> {
        let mut kinds = BTreeSet::new();
        if let Some(twice) = selection.iter().find(|c| !kinds.insert(c.kind)) {
            return Err(NotRegisteredReason::DuplicateKind { tool: twice.kind });
        }
        if !kinds.contains(&ToolKind::Node) {
            return Err(NotRegisteredReason::NoNode);
        }
        if !kinds.contains(&ToolKind::Npm) && !kinds.contains(&ToolKind::Pnpm) {
            return Err(NotRegisteredReason::NoPackageManager);
        }
        selection
            .iter()
            .map(|chosen| {
                let unusable = |problem| NotRegisteredReason::Unusable {
                    command: chosen.command.clone(),
                    problem,
                };
                let now = inspect(chosen.kind, Path::new(&chosen.command), &self.locations)
                    .map_err(unusable)?;
                if now.candidate() != *chosen {
                    return Err(NotRegisteredReason::Changed {
                        command: chosen.command.clone(),
                    });
                }
                Ok(now)
            })
            .collect()
    }

    /// 已登记的工具（按种类）与此刻的核对结果，以及都一致时受限执行的依据；读文件系统。
    /// 也是使用前的核对：受限执行（票 55）在启动项目命令前读取，`execution` 为 None 时不执行，
    /// 原因见各工具的 `check`（没有登记时 `tools` 为空）。
    pub fn view(&self) -> Result<ToolchainView, String> {
        let registered = CoreStore::lock(&self.store)?
            .toolchain()
            .map_err(|e| format!("读取工具链登记失败：{e}"))?;
        let tools: Vec<RegisteredTool> = registered
            .iter()
            .map(|(tool, registered_at)| RegisteredTool {
                registered: tool.candidate(),
                registered_at: *registered_at,
                check: check(tool, &self.locations),
            })
            .collect();
        let usable = !tools.is_empty() && tools.iter().all(|t| t.check == ToolCheck::Matches);
        let clt = &self.locations.command_line_tools;
        let root = clt.display().to_string();
        Ok(ToolchainView {
            execution: usable.then(|| self.basis(&registered)),
            tools,
            command_line_tools: if clt.join("usr/bin").is_dir() {
                CommandLineTools::Present { root }
            } else {
                CommandLineTools::Missing { root }
            },
        })
    }

    /// 同一次当前核对的执行依据及工具身份。只查询文件身份，不运行或发现新工具。
    pub(crate) fn checked_execution(&self) -> Result<(ExecutionBasis, Vec<ToolCandidate>), String> {
        let view = self.view()?;
        if let Some(basis) = view.execution {
            return Ok((
                basis,
                view.tools.into_iter().map(|t| t.registered).collect(),
            ));
        }
        if view.tools.is_empty() {
            return Err("项目工具链未登记（需要 Node 与包管理器）".into());
        }
        let problems: Vec<String> = view
            .tools
            .iter()
            .filter(|tool| tool.check != ToolCheck::Matches)
            .map(|tool| format!("{}：{:?}", tool.registered.command, tool.check))
            .collect();
        Err(format!("项目工具链与登记不一致（{}）", problems.join("；")))
    }

    /// 使用已纳入执行依据的 CLT 实际二进制，避免 /usr/bin/git shim 触发安装或额外的 Xcode 访问。
    pub(crate) fn git_program(&self) -> Result<String, String> {
        let path = self.locations.command_line_tools.join("usr/bin/git");
        if !path.is_file() {
            return Err("未安装系统 Git，请安装 Command Line Tools 后重试".into());
        }
        Ok(path.display().to_string())
    }

    fn basis(&self, registered: &[(Inspected, i64)]) -> ExecutionBasis {
        let text = |path: &Path| path.display().to_string();
        let mut path: Vec<String> = vec![];
        let mut read_only: Vec<String> = vec![];
        for (tool, _) in registered {
            push_new(&mut path, text(&tool.command_dir()));
            for (dir, _) in &tool.resources {
                push_new(&mut read_only, dir.clone());
            }
        }
        let mut env = vec![];
        let clt = &self.locations.command_line_tools;
        if clt.join("usr/bin").is_dir() {
            path.push(text(&clt.join("usr/bin")));
            read_only.push(text(clt));
            let sdk = clt.join("SDKs/MacOSX.sdk");
            if sdk.is_dir() {
                env.push(("SDKROOT".to_owned(), text(&sdk)));
            }
        }
        path.extend(EXEC_PATH.split(':').map(str::to_owned));
        env.push((
            "COREPACK_HOME".to_owned(),
            text(&self.locations.exec_home.join(".cache/node/corepack")),
        ));
        let pnpm = registered
            .iter()
            .any(|(tool, _)| tool.kind == ToolKind::Pnpm);
        let uid = durio_platform::current().user_id();
        ExecutionBasis {
            path,
            read_only,
            writable: pnpm
                .then(|| format!("{PNPM_LOCKS}{uid}"))
                .into_iter()
                .collect(),
            mach_services: PLATFORM_SERVICES.map(str::to_owned).to_vec(),
            env,
        }
    }
}

fn push_new(list: &mut Vec<String>, item: String) {
    if !list.contains(&item) {
        list.push(item);
    }
}

#[cfg(test)]
mod tests;
