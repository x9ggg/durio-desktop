//! 项目工具链：经 [`Toolchain`] 走与界面相同的发现、确认、读取与使用前核对，在合成的主目录、
//! 合成的 Homebrew／nvm／官方安装目录、假的登录 shell 与临时应用数据区上验证。不运行、不安装、
//! 不改动本机真实的工具链。

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use durio_platform::Platform;
use durio_protocol::app::{
    CommandLineTools, LoginPathProbe, NotRegisteredReason, RegisterToolchain, ToolCandidate,
    ToolCheck, ToolKind, ToolProblem, ToolSource, ToolchainDiscovery, ToolchainView,
};

use super::*;
use crate::data_area::AppDataArea;
use crate::store::CoreStore;

struct Fx {
    _base: tempfile::TempDir,
    /// 合成目录的根（真实路径）。
    root: PathBuf,
    /// 合成的用户主目录。
    home: PathBuf,
    data: PathBuf,
    area: Arc<AppDataArea>,
    store: Arc<Mutex<CoreStore>>,
    /// 假登录 shell 报告的 PATH。
    login_path: Vec<PathBuf>,
}

fn fx() -> Fx {
    let base = tempfile::tempdir().unwrap();
    let root = base.path().canonicalize().unwrap();
    let home = root.join("home");
    std::fs::create_dir_all(home.join("Library/Keychains")).unwrap();
    let data = root.join("durio/durio-data");
    let area = Arc::new(AppDataArea::acquire(&data).unwrap());
    let store = Arc::new(Mutex::new(CoreStore::open(area.clone()).unwrap().0));
    Fx {
        _base: base,
        root,
        home,
        data,
        area,
        store,
        login_path: vec![],
    }
}

/// 可执行的假工具（只是一个脚本，测试从不运行它）。
fn tool(path: &Path) -> PathBuf {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_path_buf()
}

fn link(at: &Path, to: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    symlink(to, at).unwrap();
}

impl Fx {
    fn homebrew(&self) -> PathBuf {
        self.root.join("brew")
    }

    fn clt(&self) -> PathBuf {
        self.root.join("CommandLineTools")
    }

    fn exec_home(&self) -> PathBuf {
        self.root.join("exec/home")
    }

    fn bundled(&self) -> PathBuf {
        self.root.join("app/sidecars/node/bin/node")
    }

    /// Homebrew 布局：bin 下的链接指向 Cellar 与 lib/node_modules 里的实际文件。
    fn install_homebrew(&self) {
        let brew = self.homebrew();
        tool(&brew.join("Cellar/node/26.1.0/bin/node"));
        tool(&brew.join("lib/node_modules/npm/bin/npm-cli.js"));
        tool(&brew.join("lib/node_modules/pnpm/bin/pnpm.cjs"));
        link(&brew.join("bin/node"), "../Cellar/node/26.1.0/bin/node");
        link(
            &brew.join("bin/npm"),
            "../lib/node_modules/npm/bin/npm-cli.js",
        );
        link(
            &brew.join("bin/pnpm"),
            "../lib/node_modules/pnpm/bin/pnpm.cjs",
        );
    }

    /// nvm 的一个版本目录。
    fn install_nvm(&self, version: &str) -> PathBuf {
        let root = self.home.join(".nvm/versions/node").join(version);
        tool(&root.join("bin/node"));
        tool(&root.join("lib/node_modules/npm/bin/npm-cli.js"));
        link(
            &root.join("bin/npm"),
            "../lib/node_modules/npm/bin/npm-cli.js",
        );
        root
    }

    /// 随包 Node（控制侧运行时）与它带的 npm。
    fn install_bundled(&self) {
        let node = tool(&self.bundled());
        let root = node.parent().unwrap().parent().unwrap();
        tool(&root.join("lib/node_modules/npm/bin/npm-cli.js"));
        link(
            &root.join("bin/npm"),
            "../lib/node_modules/npm/bin/npm-cli.js",
        );
    }

    fn install_clt(&self) {
        tool(&self.clt().join("usr/bin/git"));
        std::fs::create_dir_all(self.clt().join("SDKs/MacOSX.sdk")).unwrap();
    }

    /// 假登录 shell：记录参数与环境，先输出无关内容，再执行宿主交给它的命令。
    fn login_shell(&self, body: &str) -> PathBuf {
        let path = self.root.join("bin/fake-login-shell");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let dirs: Vec<String> = self
            .login_path
            .iter()
            .map(|dir| dir.display().to_string())
            .chain(["relative/ignored".to_owned()])
            .collect();
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nenv > \"$0.env\"\necho 'Last login: noise from a profile'\n{body}\nPATH='{}'\neval \"$3\"\n",
            dirs.join(":")
        );
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    fn locations_with(&self, shell: Result<PathBuf, String>, timeout: Duration) -> Locations {
        Locations {
            home: self.home.clone(),
            homebrew: self.homebrew(),
            command_line_tools: self.clt(),
            bundled_node: self.bundled(),
            control: vec![self.data.clone(), self.home.join("Library/Keychains")],
            temp_roots: vec![self.root.join("tmp")],
            exec_home: self.exec_home(),
            login_shell: LoginShell {
                program: shell,
                timeout,
            },
        }
    }

    fn toolchain(&self) -> Toolchain {
        let shell = self.login_shell("");
        Toolchain::new(
            self.store.clone(),
            self.locations_with(Ok(shell), Duration::from_secs(10)),
        )
    }

    async fn discover(&self) -> ToolchainDiscovery {
        self.toolchain().discover().await
    }

    fn view(&self) -> ToolchainView {
        self.toolchain().view().unwrap()
    }

    fn rows(&self, table: &str) -> i64 {
        self.store.lock().unwrap().row_count_for_test(table)
    }

    /// 发现后按种类各取第一个候选（`kinds` 的顺序）确认登记。
    async fn register(&self, kinds: &[ToolKind]) -> ToolchainView {
        let found = self.discover().await;
        let chosen: Vec<ToolCandidate> = kinds.iter().map(|kind| first(&found, *kind)).collect();
        outcome(self.toolchain().register(&chosen)).unwrap()
    }
}

fn first(found: &ToolchainDiscovery, kind: ToolKind) -> ToolCandidate {
    found
        .candidates
        .iter()
        .find(|c| c.kind == kind)
        .unwrap_or_else(|| panic!("no {kind:?} candidate in {found:#?}"))
        .clone()
}

/// 确认登记的结果：登记后的视图，或没有登记的原因。
fn outcome(outcome: RegisterToolchain) -> Result<ToolchainView, NotRegisteredReason> {
    match outcome {
        RegisterToolchain::Registered { toolchain } => Ok(toolchain),
        RegisterToolchain::NotRegistered { reason } => Err(reason),
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn summary(c: &ToolCandidate) -> (ToolKind, String, String, ToolSource, Vec<String>) {
    (
        c.kind,
        c.command.clone(),
        c.real_path.clone(),
        c.source,
        c.resources.iter().map(|r| r.path.clone()).collect(),
    )
}

fn checks(view: &ToolchainView) -> Vec<(ToolKind, ToolCheck)> {
    view.tools
        .iter()
        .map(|t| (t.registered.kind, t.check.clone()))
        .collect()
}

// ---- 发现 ----

#[tokio::test]
async fn discovery_lists_tools_on_the_login_path_and_in_known_install_roots_with_their_real_files()
{
    let mut fx = fx();
    fx.install_homebrew();
    let nvm = fx.install_nvm("v24.11.0");
    let official = fx.root.join("usr-local");
    tool(&official.join("bin/node"));
    fx.login_path = vec![official.join("bin"), fx.homebrew().join("bin")];

    let found = fx.discover().await;

    let brew = fx.homebrew();
    let rows: Vec<_> = found.candidates.iter().map(summary).collect();
    assert_eq!(
        rows,
        vec![
            (
                ToolKind::Node,
                text(&official.join("bin/node")),
                text(&official.join("bin/node")),
                ToolSource::LoginPath,
                vec![text(&official)],
            ),
            (
                ToolKind::Node,
                text(&brew.join("bin/node")),
                text(&brew.join("Cellar/node/26.1.0/bin/node")),
                ToolSource::Homebrew,
                vec![text(&brew)],
            ),
            (
                ToolKind::Npm,
                text(&brew.join("bin/npm")),
                text(&brew.join("lib/node_modules/npm/bin/npm-cli.js")),
                ToolSource::Homebrew,
                vec![text(&brew)],
            ),
            (
                ToolKind::Pnpm,
                text(&brew.join("bin/pnpm")),
                text(&brew.join("lib/node_modules/pnpm/bin/pnpm.cjs")),
                ToolSource::Homebrew,
                vec![text(&brew)],
            ),
            (
                ToolKind::Node,
                text(&nvm.join("bin/node")),
                text(&nvm.join("bin/node")),
                ToolSource::Nvm,
                vec![text(&nvm)],
            ),
            (
                ToolKind::Npm,
                text(&nvm.join("bin/npm")),
                text(&nvm.join("lib/node_modules/npm/bin/npm-cli.js")),
                ToolSource::Nvm,
                vec![text(&nvm)],
            ),
        ],
        "login PATH first, Homebrew found once although it is also a known root, nvm last"
    );
    assert!(found.unusable.is_empty(), "{:?}", found.unusable);
    assert!(found.missing.is_empty());
    let real = brew.join("Cellar/node/26.1.0/bin/node");
    let modified = std::fs::metadata(&real)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let size = std::fs::metadata(&real).unwrap().len();
    assert!(
        found.candidates[1]
            .identity
            .ends_with(&format!(" size={size} mtime={modified}")),
        "the identity carries the file's size and modification time: {}",
        found.candidates[1].identity
    );
    assert_eq!(
        found.login_path,
        LoginPathProbe::Read {
            shell: text(&fx.root.join("bin/fake-login-shell")),
            entries: vec![text(&official.join("bin")), text(&brew.join("bin"))],
        },
        "relative entries are not searched"
    );
    assert!(
        found
            .candidates
            .iter()
            .all(|c| !c.identity.is_empty() && c.resources.iter().all(|r| !r.identity.is_empty()))
    );
}

#[tokio::test]
async fn a_command_reached_through_a_linked_directory_is_listed_once_at_its_real_directory() {
    let mut fx = fx();
    fx.install_homebrew();
    let alias = fx.root.join("alias-bin");
    symlink(fx.homebrew().join("bin"), &alias).unwrap();
    fx.login_path = vec![alias, fx.homebrew().join("bin")];

    let found = fx.discover().await;

    let nodes: Vec<_> = found
        .candidates
        .iter()
        .filter(|c| c.kind == ToolKind::Node)
        .map(|c| c.command.clone())
        .collect();
    assert_eq!(nodes, vec![text(&fx.homebrew().join("bin/node"))]);
}

#[tokio::test]
async fn the_bundled_node_and_its_npm_are_never_offered_as_the_project_toolchain() {
    let mut fx = fx();
    fx.install_bundled();
    fx.login_path = vec![fx.bundled().parent().unwrap().to_path_buf()];

    let found = fx.discover().await;

    let root = text(fx.bundled().parent().unwrap().parent().unwrap());
    assert!(found.candidates.is_empty(), "{:?}", found.candidates);
    assert_eq!(
        found
            .unusable
            .iter()
            .map(|u| (u.kind, u.problem.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                ToolKind::Node,
                ToolProblem::BundledRuntime { root: root.clone() }
            ),
            (ToolKind::Npm, ToolProblem::BundledRuntime { root }),
        ]
    );
    assert_eq!(
        found.missing,
        vec![ToolKind::Node, ToolKind::Npm, ToolKind::Pnpm]
    );
}

#[tokio::test]
async fn a_tool_that_would_need_the_whole_home_or_a_temporary_root_is_not_offered() {
    let mut fx = fx();
    tool(&fx.home.join("bin/node"));
    tool(&fx.root.join("tmp/bin/pnpm"));
    tool(&fx.data.join("bin/npm"));
    fx.login_path = vec![
        fx.home.join("bin"),
        fx.root.join("tmp/bin"),
        fx.data.join("bin"),
    ];

    let found = fx.discover().await;

    assert!(found.candidates.is_empty(), "{:?}", found.candidates);
    let problems: Vec<_> = found
        .unusable
        .iter()
        .map(|u| (u.kind, u.problem.clone()))
        .collect();
    assert_eq!(
        problems,
        vec![
            (
                ToolKind::Node,
                ToolProblem::BroadResource {
                    path: text(&fx.home)
                }
            ),
            (
                ToolKind::Pnpm,
                ToolProblem::BroadResource {
                    path: text(&fx.root.join("tmp"))
                }
            ),
            (
                ToolKind::Npm,
                ToolProblem::BroadResource {
                    path: text(&fx.data)
                }
            ),
        ]
    );
}

#[tokio::test]
async fn installation_resources_inside_or_containing_control_data_are_refused() {
    let mut fx = fx();
    fx.install_homebrew();
    let before = fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    let controls = [&fx.data, &fx.home.join("Library/Keychains")];
    let roots: Vec<_> = controls
        .into_iter()
        .flat_map(|control| {
            [
                control.parent().unwrap().to_path_buf(),
                control.join("project-tools"),
            ]
        })
        .collect();
    for root in &roots {
        tool(&root.join("bin/node"));
    }
    fx.login_path = roots.iter().map(|root| root.join("bin")).collect();
    let toolchain = fx.toolchain();

    let found = toolchain.discover().await;

    assert!(
        found
            .candidates
            .iter()
            .all(|c| c.source == ToolSource::Homebrew),
        "control data must not become a toolchain resource: {:?}",
        found.candidates
    );
    let node = first(&found, ToolKind::Node);
    let npm = first(&found, ToolKind::Npm);
    for root in roots {
        let command = text(&root.join("bin/node"));
        let problem = ToolProblem::BroadResource { path: text(&root) };
        assert!(
            found
                .unusable
                .iter()
                .any(|tool| { tool.command == command && tool.problem == problem }),
            "missing control data refusal for {command}: {:?}",
            found.unusable
        );
        // 即使确认请求直接交回这条路径，宿主也重新检查资源，不写入或替换已有登记。
        let mut chosen = node.clone();
        chosen.command = command.clone();
        assert_eq!(
            outcome(toolchain.register(&[chosen, npm.clone()])),
            Err(NotRegisteredReason::Unusable { command, problem }),
            "confirmation must refuse the control data resource"
        );
        assert_eq!(toolchain.view().unwrap(), before);
    }
}

#[tokio::test]
async fn a_file_that_is_not_executable_or_a_dangling_link_is_reported_not_offered() {
    let mut fx = fx();
    let dir = fx.root.join("odd/bin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("node"), "not executable").unwrap();
    link(&dir.join("npm"), "../lib/gone.js");
    fx.login_path = vec![dir.clone()];

    let found = fx.discover().await;

    assert!(found.candidates.is_empty());
    assert_eq!(found.unusable.len(), 2, "{:?}", found.unusable);
    assert_eq!(
        (&found.unusable[0].command, &found.unusable[0].problem),
        (&text(&dir.join("node")), &ToolProblem::NotExecutable)
    );
    assert!(matches!(
        &found.unusable[1].problem,
        ToolProblem::Missing { detail } if detail.contains("No such file")
    ));
}

#[tokio::test]
async fn kinds_without_a_candidate_are_missing_and_nothing_is_installed() {
    let fx = fx();
    let before = crate::test_support::all_file_bytes(&fx.root);

    let found = fx.discover().await;

    assert!(found.candidates.is_empty());
    assert_eq!(
        found.missing,
        vec![ToolKind::Node, ToolKind::Npm, ToolKind::Pnpm]
    );
    let after: Vec<_> = crate::test_support::all_file_bytes(&fx.root)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(&fx.data) && !path.starts_with(fx.root.join("bin")))
        .collect();
    let before: Vec<_> = before
        .into_iter()
        .filter(|(path, _)| !path.starts_with(&fx.data))
        .collect();
    assert_eq!(
        after, before,
        "discovery writes nothing outside its own fake shell records"
    );
    assert_eq!(fx.rows("toolchain_tool"), 0, "discovery registers nothing");
}

// ---- 登录 shell 探测 ----

async fn login_shell_exited(identity: durio_platform::ProcessIdentity) -> bool {
    let platform = durio_platform::current();
    tokio::time::timeout(Duration::from_secs(5), async {
        while platform
            .running_process(identity.pid)
            .expect("the owned login shell must be observable")
            .map(|process| process.identity)
            == Some(identity)
        {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .is_ok()
}

#[tokio::test]
async fn cancelling_discovery_reaps_the_single_login_shell_process() {
    let fx = fx();
    let pid_file = fx.root.join("cancelled-shell.pid");
    // exec 保持同一 PID，只有一个有界 sleep，无后代、fork 循环或忽略 TERM 的行为。
    let shell = fx.login_shell(&format!(
        "echo $$ > '{}'\nexec /bin/sleep 30",
        pid_file.display()
    ));
    let toolchain = Toolchain::new(
        fx.store.clone(),
        fx.locations_with(Ok(shell), Duration::from_secs(60)),
    );
    let discovery = tokio::spawn(async move { toolchain.discover().await });
    let pid: u32 = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            if let Ok(pid) = std::fs::read_to_string(&pid_file)
                && let Ok(pid) = pid.trim().parse()
            {
                break pid;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .expect("the login shell must start before discovery is cancelled");
    let platform = durio_platform::current();
    let identity = platform.running_process(pid).unwrap().unwrap().identity;

    discovery.abort();
    let cancelled = discovery.await;
    let exited = login_shell_exited(identity).await;

    // 即使变异移除了 drop 保护，也只清理这个已捕获身份的 PID，先收回夹具再报告断言。
    if !exited && platform.running_process(pid).unwrap().map(|p| p.identity) == Some(identity) {
        platform
            .signal_process(pid, durio_platform::GroupSignal::Terminate)
            .unwrap();
        assert!(login_shell_exited(identity).await, "fixture cleanup failed");
    }
    assert!(cancelled.unwrap_err().is_cancelled());
    assert!(exited, "cancelled discovery left its login shell running");
}

#[tokio::test]
async fn the_login_shell_is_asked_for_its_path_as_a_login_shell_without_the_host_environment() {
    let mut fx = fx();
    fx.login_path = vec![fx.root.join("x/bin")];
    let shell = fx.login_shell("");
    let toolchain = Toolchain::new(
        fx.store.clone(),
        fx.locations_with(Ok(shell.clone()), Duration::from_secs(10)),
    );

    let found = toolchain.discover().await;

    assert!(matches!(found.login_path, LoginPathProbe::Read { .. }));
    let args = std::fs::read_to_string(shell.with_extension("args")).unwrap();
    assert_eq!(args.lines().take(2).collect::<Vec<_>>(), ["-l", "-c"]);
    let env = std::fs::read_to_string(shell.with_extension("env")).unwrap();
    assert!(
        env.lines()
            .any(|l| l == format!("HOME={}", fx.home.display()))
    );
    assert!(
        env.lines()
            .any(|l| l == format!("SHELL={}", shell.display()))
    );
    assert!(
        !env.contains("CARGO_PKG_NAME") && !env.contains("RUST_TEST"),
        "the host environment is not passed on: {env}"
    );
}

#[tokio::test]
async fn a_login_shell_that_hangs_is_cut_off_with_its_children_and_known_roots_are_still_searched()
{
    let fx = fx();
    let nvm = fx.install_nvm("v22.0.0");
    let pid_file = fx.root.join("shell.pid");
    let shell = fx.login_shell(&format!(
        "echo $$ > '{}'\nsleep 30 &\nwait",
        pid_file.display()
    ));
    let toolchain = Toolchain::new(
        fx.store.clone(),
        // 时限要让假 shell 在高负载下也来得及写出进程号（0.5 s 时在变异测试负载下曾来不及写）。
        fx.locations_with(Ok(shell.clone()), Duration::from_millis(2500)),
    );
    let started = Instant::now();

    let found = toolchain.discover().await;

    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(
        found.login_path,
        LoginPathProbe::Failed {
            shell: text(&shell),
            detail: "登录 shell 2.5 s 内没有报告 PATH，已终止".into(),
        }
    );
    assert_eq!(
        first(&found, ToolKind::Node).command,
        text(&nvm.join("bin/node"))
    );
    assert_eq!(
        found.missing,
        vec![ToolKind::Pnpm],
        "nvm brings Node and npm, nothing brings pnpm"
    );
    let leader: u32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while durio_platform::current()
        .process_group_alive(leader)
        .unwrap_or(true)
    {
        assert!(
            Instant::now() < deadline,
            "the shell's process group is still alive"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

/// 票 59：到期未报告 PATH 的登录 shell 若有子进程正在 fork，一次 SIGKILL 会漏掉正在创建的子进程；收束要发到组里
/// 没有运行中的成员为止。漏网取决于真实的内核竞争（单次 SIGKILL 时本机约四分之一的轮次漏网），所以连做几轮。
#[tokio::test]
async fn a_hung_login_shell_whose_children_keep_forking_leaves_nothing_behind() {
    let fx = fx();
    let platform = durio_platform::current();
    for round in 0..4 {
        let pid_file = fx.root.join(format!("shell-{round}.pid"));
        let shell = fx.login_shell(&format!(
            "echo $$ > '{}'\ntrap '' TERM\nfor i in 1 2 3 4; do (while :; do sleep 30 & kill -9 $!; done) & done\nwait",
            pid_file.display()
        ));
        let toolchain = Toolchain::new(
            fx.store.clone(),
            fx.locations_with(Ok(shell.clone()), Duration::from_millis(1500)),
        );

        let found = toolchain.discover().await;

        assert!(matches!(found.login_path, LoginPathProbe::Failed { .. }));
        let leader: u32 = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut gone = false;
        while Instant::now() < deadline {
            if let Ok(false) = platform.process_group_alive(leader) {
                gone = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        // 测试自己收拾漏网的成员：反复强制终止，直到组消失。
        while !gone
            && platform
                .signal_process_group(leader, durio_platform::GroupSignal::Kill)
                .unwrap_or(false)
        {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert!(
            gone,
            "round {round}: a child forked during the kill outlived the shell"
        );
    }
}

#[tokio::test]
async fn a_login_shell_that_cannot_start_or_reports_no_path_is_a_diagnosed_failure() {
    let fx = fx();
    let silent = fx.login_shell("exit 3");
    let probe = |shell| async {
        Toolchain::new(
            fx.store.clone(),
            fx.locations_with(shell, Duration::from_secs(10)),
        )
        .discover()
        .await
        .login_path
    };

    let no_report = probe(Ok(silent.clone())).await;
    let absent = probe(Ok(fx.root.join("no/such/shell"))).await;
    let no_account = probe(Err("账户记录中没有当前用户的登录 shell".into())).await;

    assert_eq!(
        no_report,
        LoginPathProbe::Failed {
            shell: text(&silent),
            detail: "登录 shell 没有报告 PATH（exit status: 3）".into(),
        }
    );
    assert!(matches!(
        absent,
        LoginPathProbe::Failed { detail, .. } if detail.starts_with("无法启动登录 shell：")
    ));
    assert_eq!(
        no_account,
        LoginPathProbe::Failed {
            shell: String::new(),
            detail: "账户记录中没有当前用户的登录 shell".into(),
        }
    );
}

// ---- 确认登记与重开 ----

#[tokio::test]
async fn a_confirmed_selection_is_saved_with_its_identity_and_reads_back_after_a_restart() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    let found = fx.discover().await;
    let chosen = vec![first(&found, ToolKind::Node), first(&found, ToolKind::Pnpm)];

    let view = outcome(fx.toolchain().register(&chosen)).unwrap();

    let shown: Vec<_> = view.tools.iter().map(|t| t.registered.clone()).collect();
    assert_eq!(shown, chosen);
    assert_eq!(
        checks(&view),
        vec![
            (ToolKind::Node, ToolCheck::Matches),
            (ToolKind::Pnpm, ToolCheck::Matches)
        ]
    );
    // 重开：新的核心库连接与新的 Toolchain 从同一数据区读回，不经过发现。
    let fresh = Arc::new(Mutex::new(CoreStore::open(fx.area.clone()).unwrap().0));
    let reopened = Toolchain::new(
        fresh,
        fx.locations_with(Err("unused".into()), Duration::from_secs(1)),
    )
    .view()
    .unwrap();
    assert_eq!(reopened, view);
    let registered_at: Vec<_> = view.tools.iter().map(|t| t.registered_at).collect();
    assert!(registered_at.iter().all(|at| *at > 0));
}

#[tokio::test]
async fn confirming_again_replaces_the_whole_registration() {
    let mut fx = fx();
    fx.install_homebrew();
    let nvm = fx.install_nvm("v24.11.0");
    fx.login_path = vec![fx.homebrew().join("bin")];
    fx.register(&[ToolKind::Node, ToolKind::Npm, ToolKind::Pnpm])
        .await;
    let found = fx.discover().await;
    let nvm_node = found
        .candidates
        .iter()
        .find(|c| c.source == ToolSource::Nvm && c.kind == ToolKind::Node)
        .unwrap()
        .clone();
    let nvm_npm = found
        .candidates
        .iter()
        .find(|c| c.source == ToolSource::Nvm && c.kind == ToolKind::Npm)
        .unwrap()
        .clone();

    let view = outcome(fx.toolchain().register(&[nvm_npm, nvm_node])).unwrap();

    let commands: Vec<_> = view
        .tools
        .iter()
        .map(|t| (t.registered.kind, t.registered.command.clone()))
        .collect();
    assert_eq!(
        commands,
        vec![
            (ToolKind::Node, text(&nvm.join("bin/node"))),
            (ToolKind::Npm, text(&nvm.join("bin/npm")))
        ],
        "listed by kind; pnpm is no longer registered"
    );
    assert_eq!(fx.rows("toolchain_tool"), 2);
}

#[tokio::test]
async fn a_selection_without_node_or_a_package_manager_or_with_two_of_a_kind_is_refused() {
    let mut fx = fx();
    fx.install_homebrew();
    let nvm = fx.install_nvm("v24.11.0");
    fx.login_path = vec![fx.homebrew().join("bin")];
    let found = fx.discover().await;
    let brew_node = first(&found, ToolKind::Node);
    let npm = first(&found, ToolKind::Npm);
    let nvm_node = found
        .candidates
        .iter()
        .find(|c| c.command == text(&nvm.join("bin/node")))
        .unwrap()
        .clone();
    let toolchain = fx.toolchain();

    let reasons = [
        outcome(toolchain.register(std::slice::from_ref(&npm))).unwrap_err(),
        outcome(toolchain.register(std::slice::from_ref(&brew_node))).unwrap_err(),
        outcome(toolchain.register(&[brew_node, npm, nvm_node])).unwrap_err(),
        outcome(toolchain.register(&[])).unwrap_err(),
    ];

    assert_eq!(
        reasons,
        [
            NotRegisteredReason::NoNode,
            NotRegisteredReason::NoPackageManager,
            NotRegisteredReason::DuplicateKind {
                tool: ToolKind::Node
            },
            NotRegisteredReason::NoNode,
        ]
    );
    assert_eq!(fx.rows("toolchain_tool"), 0);
    assert!(fx.view().tools.is_empty());
}

#[tokio::test]
async fn a_candidate_that_changed_or_vanished_after_discovery_is_refused_and_nothing_changes() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    let found = fx.discover().await;
    let node = first(&found, ToolKind::Node);
    let npm = first(&found, ToolKind::Npm);
    let pnpm = first(&found, ToolKind::Pnpm);
    let brew = fx.homebrew();
    // 发现之后：node 升级（链接改指新版本），pnpm 被卸载。
    tool(&brew.join("Cellar/node/26.2.0/bin/node"));
    std::fs::remove_file(brew.join("bin/node")).unwrap();
    link(&brew.join("bin/node"), "../Cellar/node/26.2.0/bin/node");
    std::fs::remove_file(brew.join("lib/node_modules/pnpm/bin/pnpm.cjs")).unwrap();
    // UI 交回的候选被改写也一样：宿主按此刻读到的为准。
    let mut forged = npm.clone();
    forged.resources.clear();

    let toolchain = fx.toolchain();
    let changed = outcome(toolchain.register(&[node, npm.clone()])).unwrap_err();
    let forged =
        outcome(toolchain.register(&[first(&fx.discover().await, ToolKind::Node), forged]))
            .unwrap_err();
    let vanished =
        outcome(toolchain.register(&[first(&fx.discover().await, ToolKind::Node), pnpm.clone()]))
            .unwrap_err();

    assert_eq!(
        changed,
        NotRegisteredReason::Changed {
            command: text(&brew.join("bin/node"))
        }
    );
    assert_eq!(
        forged,
        NotRegisteredReason::Changed {
            command: npm.command.clone()
        }
    );
    assert!(matches!(
        vanished,
        NotRegisteredReason::Unusable { command, problem: ToolProblem::Missing { .. } }
            if command == pnpm.command
    ));
    assert_eq!(fx.rows("toolchain_tool"), 0);
}

#[tokio::test]
async fn a_failed_save_keeps_the_previous_registration() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    let before = fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    fx.store.lock().unwrap().inject_failure_for_test(
        "CREATE TRIGGER fail_toolchain BEFORE INSERT ON toolchain_tool
         BEGIN SELECT RAISE(ABORT, 'injected toolchain write failure'); END;",
    );
    let found = fx.discover().await;

    let reason = outcome(
        fx.toolchain()
            .register(&[first(&found, ToolKind::Node), first(&found, ToolKind::Pnpm)]),
    )
    .unwrap_err();

    assert!(matches!(
        reason,
        NotRegisteredReason::Store { detail } if detail.contains("injected toolchain write failure")
    ));
    assert_eq!(fx.view(), before);
}

// ---- 启动／使用前核对 ----

#[tokio::test]
async fn a_registered_tool_that_disappears_shows_missing_although_it_matched_before() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    let before = fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    assert!(before.tools.iter().all(|t| t.check == ToolCheck::Matches));

    std::fs::remove_file(fx.homebrew().join("Cellar/node/26.1.0/bin/node")).unwrap();
    let after = fx.view();

    assert!(matches!(
        &after.tools[0].check,
        ToolCheck::Problem { problem: ToolProblem::Missing { detail } } if detail.contains("No such file")
    ));
    assert_eq!(after.tools[1].check, ToolCheck::Matches);
    assert_eq!(
        after.tools[0].registered, before.tools[0].registered,
        "what was registered is kept as it was"
    );
}

#[tokio::test]
async fn a_registered_tool_that_can_no_longer_be_read_is_reported_with_the_error() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    let cellar = fx.homebrew().join("Cellar");
    std::fs::set_permissions(&cellar, std::fs::Permissions::from_mode(0o000)).unwrap();

    let view = fx.view();

    std::fs::set_permissions(&cellar, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        &view.tools[0].check,
        ToolCheck::Problem { problem: ToolProblem::Unreadable { detail } } if detail.contains("Permission denied")
    ));
    assert_eq!(view.tools[1].check, ToolCheck::Matches);
    assert_eq!(view.execution, None);
}

#[tokio::test]
async fn a_registered_command_that_now_leads_to_another_file_shows_where() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    let brew = fx.homebrew();
    tool(&brew.join("Cellar/node/26.2.0/bin/node"));
    std::fs::remove_file(brew.join("bin/node")).unwrap();
    link(&brew.join("bin/node"), "../Cellar/node/26.2.0/bin/node");

    let view = fx.view();

    assert_eq!(
        view.tools[0].check,
        ToolCheck::Problem {
            problem: ToolProblem::Moved {
                now_at: text(&brew.join("Cellar/node/26.2.0/bin/node"))
            }
        }
    );
}

#[tokio::test]
async fn a_tool_replaced_at_the_same_path_or_changed_in_place_is_reported() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    fx.register(&[ToolKind::Node, ToolKind::Npm, ToolKind::Pnpm])
        .await;
    let brew = fx.homebrew();
    // node：删除后在同一路径上新建（另一个文件对象）。
    let node = brew.join("Cellar/node/26.1.0/bin/node");
    std::fs::remove_file(&node).unwrap();
    tool(&node);
    // npm：同一个文件，内容被改写。
    std::fs::write(
        brew.join("lib/node_modules/npm/bin/npm-cli.js"),
        "#!/bin/sh\necho changed in place\n",
    )
    .unwrap();
    // pnpm：执行权限被去掉。
    std::fs::set_permissions(
        brew.join("lib/node_modules/pnpm/bin/pnpm.cjs"),
        std::fs::Permissions::from_mode(0o644),
    )
    .unwrap();

    let view = fx.view();

    assert_eq!(
        checks(&view),
        vec![
            (
                ToolKind::Node,
                ToolCheck::Problem {
                    problem: ToolProblem::Replaced
                }
            ),
            (
                ToolKind::Npm,
                ToolCheck::Problem {
                    problem: ToolProblem::Modified
                }
            ),
            (
                ToolKind::Pnpm,
                ToolCheck::Problem {
                    problem: ToolProblem::NotExecutable
                }
            ),
        ]
    );
}

#[tokio::test]
async fn a_registered_install_directory_that_was_replaced_is_reported() {
    let fx = fx();
    let nvm = fx.install_nvm("v24.11.0");
    fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    // 整个版本目录被换成另一个（例如卸载后重装），其中的文件被原样搬回原来的对象。
    let moved = fx.root.join("old-version");
    std::fs::rename(&nvm, &moved).unwrap();
    std::fs::create_dir_all(nvm.join("bin")).unwrap();
    std::fs::create_dir_all(nvm.join("lib")).unwrap();
    std::fs::rename(moved.join("bin/node"), nvm.join("bin/node")).unwrap();
    std::fs::rename(moved.join("bin/npm"), nvm.join("bin/npm")).unwrap();
    std::fs::rename(moved.join("lib/node_modules"), nvm.join("lib/node_modules")).unwrap();

    let view = fx.view();

    let expected = ToolCheck::Problem {
        problem: ToolProblem::ResourceReplaced { path: text(&nvm) },
    };
    assert_eq!(
        checks(&view),
        vec![
            (ToolKind::Node, expected.clone()),
            (ToolKind::Npm, expected)
        ]
    );
}

#[tokio::test]
async fn command_line_tools_are_reported_present_or_missing() {
    let fx = fx();
    let missing = fx.view().command_line_tools;
    fx.install_clt();
    let present = fx.view().command_line_tools;

    let root = text(&fx.clt());
    assert_eq!(missing, CommandLineTools::Missing { root: root.clone() });
    assert_eq!(present, CommandLineTools::Present { root });
}

// ---- 受限执行的依据（票 55 使用） ----

#[tokio::test]
async fn the_execution_basis_holds_only_the_registered_resources_command_line_tools_and_the_pnpm_lock()
 {
    let mut fx = fx();
    fx.install_homebrew();
    fx.install_clt();
    let nvm = fx.install_nvm("v24.11.0");
    fx.login_path = vec![fx.homebrew().join("bin")];
    let found = fx.discover().await;
    let nvm_node = found
        .candidates
        .iter()
        .find(|c| c.source == ToolSource::Nvm && c.kind == ToolKind::Node)
        .unwrap()
        .clone();
    outcome(
        fx.toolchain()
            .register(&[first(&found, ToolKind::Pnpm), nvm_node]),
    )
    .unwrap();
    let exec_home = fx.exec_home();

    let basis = fx.view().execution.unwrap();

    let brew = fx.homebrew();
    let clt = fx.clt();
    assert_eq!(
        basis.path,
        vec![
            text(&nvm.join("bin")),
            text(&brew.join("bin")),
            text(&clt.join("usr/bin")),
            "/usr/bin".to_owned(),
            "/bin".to_owned(),
            "/usr/sbin".to_owned(),
            "/sbin".to_owned(),
        ],
        "Node first, then the package manager, the real CLT binaries before the xcrun shims"
    );
    assert_eq!(basis.read_only, vec![text(&nvm), text(&brew), text(&clt)]);
    let uid = durio_platform::current().user_id();
    assert_eq!(
        basis.writable,
        vec![format!("/private/tmp/pnpm-store-operation-locks-{uid}")]
    );
    assert_eq!(
        basis.mach_services,
        vec!["com.apple.trustd.agent", "com.apple.FSEvents"]
    );
    assert_eq!(
        basis.env,
        vec![
            ("SDKROOT".to_owned(), text(&clt.join("SDKs/MacOSX.sdk"))),
            (
                "COREPACK_HOME".to_owned(),
                text(&exec_home.join(".cache/node/corepack"))
            ),
        ]
    );
    let everything: Vec<&Path> = basis
        .read_only
        .iter()
        .chain(&basis.writable)
        .map(Path::new)
        .collect();
    assert!(
        everything.iter().all(|p| !fx.home.starts_with(p)
            && !Path::new("/private/tmp").starts_with(p)
            && !Path::new("/private/var/folders").starts_with(p)),
        "neither the whole home nor a whole temporary directory: {everything:?}"
    );
    assert!(
        everything
            .iter()
            .all(|p| !p.starts_with(fx.bundled().parent().unwrap().parent().unwrap())),
        "the bundled runtime is not part of it"
    );
}

#[tokio::test]
async fn without_pnpm_or_command_line_tools_the_basis_grants_neither() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    let exec_home = fx.exec_home();

    let basis = fx.view().execution.unwrap();

    let brew = fx.homebrew();
    assert_eq!(
        basis.path,
        vec![
            text(&brew.join("bin")),
            "/usr/bin".to_owned(),
            "/bin".to_owned(),
            "/usr/sbin".to_owned(),
            "/sbin".to_owned(),
        ]
    );
    assert_eq!(basis.read_only, vec![text(&brew)]);
    assert!(basis.writable.is_empty());
    assert_eq!(
        basis.env,
        vec![(
            "COREPACK_HOME".to_owned(),
            text(&exec_home.join(".cache/node/corepack"))
        )]
    );
}

#[tokio::test]
async fn there_is_no_execution_basis_while_nothing_is_registered_or_a_tool_no_longer_matches() {
    let mut fx = fx();
    fx.install_homebrew();
    fx.login_path = vec![fx.homebrew().join("bin")];
    let nothing = fx.view();
    let registered = fx.register(&[ToolKind::Node, ToolKind::Npm]).await;
    assert!(registered.execution.is_some());

    std::fs::remove_file(fx.homebrew().join("lib/node_modules/npm/bin/npm-cli.js")).unwrap();
    let after = fx.view();

    assert_eq!(nothing.tools, vec![]);
    assert_eq!(nothing.execution, None);
    assert_eq!(
        after.execution, None,
        "an earlier match does not stand in for now"
    );
    assert!(matches!(
        &after.tools[1].check,
        ToolCheck::Problem {
            problem: ToolProblem::Missing { .. }
        }
    ));
}

#[test]
fn the_system_locations_guard_the_control_data_and_the_temporary_directories() {
    let platform = durio_platform::current();
    let home = PathBuf::from("/Users/someone");

    let locations = Locations::system(
        home.clone(),
        Path::new("/Users/someone/Library/Application Support/dev.durio"),
        PathBuf::from("/Applications/durio.app/Contents/Helpers/node/bin/node"),
        PathBuf::from("/Users/someone/Library/Caches/dev.durio/exec/home"),
    );

    assert_eq!(locations.home, home);
    assert_eq!(locations.homebrew, Path::new("/opt/homebrew"));
    assert_eq!(
        locations.command_line_tools,
        Path::new("/Library/Developer/CommandLineTools")
    );
    assert_eq!(
        locations.control,
        vec![
            PathBuf::from("/Users/someone/Library/Application Support/dev.durio"),
            PathBuf::from("/Users/someone/Library/Keychains"),
        ]
    );
    assert_eq!(
        locations.temp_roots,
        vec![
            PathBuf::from("/private/tmp"),
            PathBuf::from("/private/var/folders")
        ]
    );
    assert_eq!(
        locations.login_shell.program,
        platform.login_shell().map_err(|e| e.to_string())
    );
    assert_eq!(locations.login_shell.timeout, Duration::from_secs(10));
    assert_eq!(
        locations.exec_home,
        Path::new("/Users/someone/Library/Caches/dev.durio/exec/home")
    );
    assert_eq!(
        locations.bundled_node,
        Path::new("/Applications/durio.app/Contents/Helpers/node/bin/node")
    );
}
