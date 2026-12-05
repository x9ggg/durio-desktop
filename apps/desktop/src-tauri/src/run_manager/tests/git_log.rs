//! 票 100：提交历史的 durio 标记与「操作记录」。真实脚本化 Run、真实面板 Git 与真实核心库。
use super::git_effects::repository;
use super::*;
use durio_protocol::git_effects::{GitCommitMark, GitLogEntry, GitOperationLog};
use durio_protocol::git_panel::GitPanelAction;

const GIT: &str = "/Library/Developer/CommandLineTools/usr/bin/git";

impl Fx {
    fn log(&self) -> GitOperationLog {
        self.panel.operation_log(&self.workspace_id).unwrap()
    }

    /// 另开一条核心库连接与一个新面板，模拟重开应用后读回。
    fn reopened_log(&self) -> GitOperationLog {
        let (supervisors, toolchain, blobs) = self.panel_parts.clone();
        let workbench = Arc::new(crate::workspace::Workbench::new(
            Arc::new(Mutex::new(CoreStore::open(self.area.clone()).unwrap().0)),
            crate::workspace::ProtectedDirs::new(
                &self.data.join("synthetic-account-home"),
                self.area.root(),
            ),
        ));
        let writes = crate::write_lease::WriteCoordinator::new();
        crate::git_panel::GitPanel::new(workbench, supervisors, toolchain, blobs, writes)
            .operation_log(&self.workspace_id)
            .unwrap()
    }

    async fn panel_commit(
        &self,
        file: &str,
        message: &str,
    ) -> durio_protocol::git_panel::GitPanelRecord {
        std::fs::write(self.workspace.join(file), format!("{message}\n")).unwrap();
        let staged = std::process::Command::new(GIT)
            .args(["add", file])
            .current_dir(&self.workspace)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_WORK_TREE")
            .status()
            .unwrap();
        assert!(staged.success());
        let record = self
            .panel
            .perform(
                &self.workspace_id,
                GitPanelAction::Commit {
                    message: message.into(),
                },
            )
            .await
            .unwrap();
        assert!(
            matches!(
                record.result.as_ref().map(|result| &result.execution),
                Some(durio_protocol::git_panel::GitPanelExecution::Finished {
                    exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 0 }),
                    ..
                })
            ),
            "the panel commit really succeeded: {record:?}"
        );
        record
    }
}

fn effect_ids(log: &GitOperationLog) -> Vec<(String, String)> {
    log.entries
        .iter()
        .filter_map(|entry| match entry {
            GitLogEntry::Effect {
                run_id,
                tool_call_id,
                ..
            } => Some((run_id.clone(), tool_call_id.clone())),
            GitLogEntry::Panel { .. } => None,
        })
        .collect()
}

#[tokio::test]
async fn run_commits_carry_durio_marks_back_to_their_tool_calls_and_the_log_merges_panel_operations()
 {
    let fx = fx_with_real_git().await;
    let before_git = shell_probe(&fx, "printf 'not yet a repository\\n' > early.txt").await;
    fx.finished(&before_git).await;
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let git = repository(&fx);
    std::fs::write(fx.workspace.join("durio-git.sh"), r#"set -e
git=/Library/Developer/CommandLineTools/usr/bin/git
case "$1" in
commit) printf 'new content\n' > tracked.txt; "$git" add tracked.txt; "$git" commit -qm during; "$git" rev-parse HEAD > commit.sha;;
switch) "$git" switch -qc feature;;
rewrite) "$git" commit --amend -qm rewritten;;
esac
printf 'GIT_STEP_DONE\n'
"#).unwrap();
    let run = fx.start("durio-fake:git-effects");
    let detail = fx.finished(&run.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let committed = std::fs::read_to_string(fx.workspace.join("commit.sha"))
        .unwrap()
        .trim()
        .to_owned();
    let rewritten = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    let quiet = shell_probe(&fx, "true").await;
    fx.finished(&quiet).await;
    std::fs::write(
        fx.workspace.join("panel-staged.txt"),
        "staged in the panel\n",
    )
    .unwrap();
    let staged = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Stage {
                path: "panel-staged.txt".into(),
            },
        )
        .await
        .unwrap();
    let hook = fx.workspace.join(".git/hooks/pre-commit");
    std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
    std::fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let refused = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Commit {
                message: "refused by the hook".into(),
            },
        )
        .await
        .unwrap();
    std::fs::remove_file(&hook).unwrap();
    assert_eq!(
        git.git_at(&fx.workspace, &["rev-parse", "HEAD"]),
        rewritten,
        "the hook really refused the commit: {refused:?}"
    );
    let panel = fx.panel_commit("panel.txt", "panel commit").await;
    let panel_sha = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    git.git_at(
        &fx.workspace,
        &["commit", "--allow-empty", "-qm", "outside any Run"],
    );
    let outside = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);

    let log = fx.log();
    let tools: Vec<_> = detail
        .tool_calls
        .iter()
        .map(|t| (run.id.clone(), t.id.clone()))
        .collect();
    assert_eq!(
        effect_ids(&log),
        tools,
        "each Git effect of the Run is listed against its own ToolCall: {log:?}"
    );
    for (entry, tool) in log.entries.iter().zip(&detail.tool_calls) {
        let GitLogEntry::Effect { observation, .. } = entry else {
            panic!("Run effects come before the later panel commit: {log:?}");
        };
        assert_eq!(Some(observation), tool.git_effects.as_ref());
    }
    assert_eq!(
        log.entries[3..],
        [
            GitLogEntry::Panel {
                record: staged.into(),
            },
            GitLogEntry::Panel {
                record: refused.into(),
            },
            GitLogEntry::Panel {
                record: panel.into(),
            },
        ],
        "panel operations, failed ones included, follow the Run with their results; an unchanged \
         ToolCall and the outside commit {outside} are not listed: {log:?}"
    );
    let mark = |sha: &str, tool: usize| GitCommitMark {
        sha: sha.to_owned(),
        run_id: run.id.clone(),
        tool_call_id: detail.tool_calls[tool].id.clone(),
        attribution_uncertain: false,
    };
    assert_eq!(
        log.marks,
        vec![mark(&committed, 0), mark(&rewritten, 2)],
        "only commits seen during a Run are marked; panel {panel_sha} and outside {outside} are not"
    );
    assert_eq!(
        fx.reopened_log(),
        log,
        "the log is read back from the existing records"
    );
    fx.shutdown().await;
}

async fn shell_probe(fx: &Fx, script: &str) -> String {
    fx.wait_workspace_idle(&fx.workspace_id).await;
    std::fs::write(
        fx.workspace.join("durio-probe.sh"),
        format!("{script}\nprintf 'DURIO_PROBE_DONE\\n'\n"),
    )
    .unwrap();
    fx.start("durio-fake:shell-probe").id
}

#[tokio::test]
async fn a_panel_commit_during_a_tool_call_makes_its_git_effects_uncertain_and_leaves_the_commit_unmarked()
 {
    let fx = fx_with_real_git().await;
    let git = repository(&fx);
    let run = shell_probe(
        &fx,
        &format!(
            "echo $$ > durio-shell.pid\nwhile [ ! -e durio-go ]; do sleep 0.02; done\n{GIT} branch during-run\n{GIT} commit --allow-empty -qm agent\n{GIT} rev-parse HEAD > agent.sha"
        ),
    )
    .await;
    fx.slow_command_running(&run).await;
    let panel = fx
        .panel_commit("panel.txt", "concurrent panel commit")
        .await;
    let panel_sha = git.git_at(&fx.workspace, &["rev-parse", "HEAD"]);
    std::fs::write(fx.workspace.join("durio-go"), "go").unwrap();
    let detail = fx.finished(&run).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let tool = &detail.tool_calls[0];
    let Some(durio_protocol::git_effects::ToolGitEffects::Changed {
        effects,
        attribution_uncertain,
        ..
    }) = &tool.git_effects
    else {
        panic!("the ToolCall saw the concurrent commit: {tool:?}");
    };
    assert!(
        effects.contains(&durio_protocol::git_effects::GitEffect::NewCommit {
            sha: panel_sha.clone()
        }),
        "{effects:?}"
    );
    assert!(
        *attribution_uncertain,
        "a panel operation inside the ToolCall window makes attribution uncertain: {effects:?}"
    );
    fx.wait_workspace_idle(&fx.workspace_id).await;
    let later = shell_probe(&fx, &format!("{GIT} branch later")).await;
    let later = fx.finished(&later).await;
    let log = fx.log();
    assert_eq!(
        log.entries[..2],
        [
            GitLogEntry::Effect {
                at: tool.requested_at,
                run_id: run.clone(),
                tool_call_id: tool.id.clone(),
                tool: tool.tool.clone(),
                observation: tool.git_effects.clone().unwrap(),
            },
            GitLogEntry::Panel {
                record: panel.into(),
            },
        ],
        "both the uncertain Git effect and the panel commit are listed in time order"
    );
    let Some(GitLogEntry::Effect { observation, .. }) = log.entries.get(2) else {
        panic!("the later ToolCall is listed: {log:?}");
    };
    assert!(
        matches!(
            observation,
            durio_protocol::git_effects::ToolGitEffects::Changed {
                attribution_uncertain: false,
                ..
            }
        ),
        "a ToolCall after the panel operation ended stays certain: {observation:?} {later:?}"
    );
    let agent = std::fs::read_to_string(fx.workspace.join("agent.sha")).unwrap();
    assert_eq!(
        log.marks,
        vec![GitCommitMark {
            sha: agent.trim().to_owned(),
            run_id: run.clone(),
            tool_call_id: tool.id.clone(),
            attribution_uncertain: true,
        }],
        "the Run's own commit is marked as uncertain; the user's panel commit {panel_sha} carries no mark"
    );
    fx.shutdown().await;
}

#[tokio::test]
async fn a_panel_operation_whose_result_was_never_recorded_keeps_later_git_effects_uncertain() {
    let fx = fx_with_real_git().await;
    let _git = repository(&fx);
    std::fs::create_dir_all(fx.data.join("blobs")).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let other = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(elsewhere.path().to_str().unwrap())
        .unwrap()
        .id;
    let frozen = fx.read_only_blobs();
    let other_unrecorded = fx.panel.perform(&other, GitPanelAction::Init).await;
    drop(frozen);
    assert!(
        other_unrecorded
            .as_ref()
            .is_err_and(|error| error.contains("结果没能记下")),
        "the other Workspace's result could not be recorded: {other_unrecorded:?}"
    );
    let reselected = fx
        .store
        .lock()
        .unwrap()
        .register_workspace(fx.workspace.to_str().unwrap())
        .unwrap()
        .id;
    assert_eq!(reselected, fx.workspace_id);
    let certain = shell_probe(&fx, &format!("{GIT} branch unaffected")).await;
    let certain = fx.finished(&certain).await;
    assert!(
        matches!(
            certain.tool_calls[0].git_effects,
            Some(durio_protocol::git_effects::ToolGitEffects::Changed {
                attribution_uncertain: false,
                ..
            })
        ),
        "another Workspace's panel operation does not touch this repository: {certain:?}"
    );
    std::fs::write(fx.workspace.join("staged.txt"), "staged\n").unwrap();
    let frozen = fx.read_only_blobs();
    let unrecorded = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Stage {
                path: "staged.txt".into(),
            },
        )
        .await;
    drop(frozen);
    assert!(
        unrecorded
            .as_ref()
            .is_err_and(|error| error.contains("结果没能记下")),
        "the result could not be recorded: {unrecorded:?}"
    );
    let run = shell_probe(&fx, &format!("{GIT} branch after-an-unknown-result")).await;
    let detail = fx.finished(&run).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let log = fx.log();
    let [
        GitLogEntry::Effect { .. },
        GitLogEntry::Panel { record },
        GitLogEntry::Effect { observation, .. },
    ] = &log.entries[..]
    else {
        panic!("the intent and the later Git effect are both listed: {log:?}");
    };
    assert_eq!(
        record.result, None,
        "an unrecorded result is not shown as finished"
    );
    assert!(
        matches!(
            observation,
            durio_protocol::git_effects::ToolGitEffects::Changed {
                attribution_uncertain: true,
                ..
            }
        ),
        "a panel operation without a recorded end may still be changing the repository: {observation:?}"
    );
    fx.shutdown().await;
}

/// 场景 8 经接缝 ②：真实脚本化 Run 的 bash 在 Workspace 里写入期间持有写入归属，面板的切换与中止被拒并说明原因；
/// Run 收束后两者都能执行。
#[tokio::test]
async fn a_scripted_run_writing_the_workspace_keeps_switching_and_aborting_unavailable_until_it_settles()
 {
    let fx = fx_with_real_git().await;
    let git = repository(&fx);
    let ws = fx.workspace.clone();
    std::fs::write(ws.join("shared.txt"), "base\n").unwrap();
    git.git_at(&ws, &["add", "shared.txt"]);
    git.git_at(&ws, &["commit", "-qm", "base"]);
    git.git_at(&ws, &["branch", "topic"]);
    git.git_at(&ws, &["switch", "-qc", "theirs"]);
    std::fs::write(ws.join("shared.txt"), "theirs\n").unwrap();
    git.git_at(&ws, &["commit", "-qam", "theirs"]);
    git.git_at(&ws, &["switch", "-q", "main"]);
    std::fs::write(ws.join("shared.txt"), "ours\n").unwrap();
    git.git_at(&ws, &["commit", "-qam", "ours"]);
    assert!(
        !git.command_at(&ws, &["merge", "theirs"]).status.success(),
        "the merge stops on a conflict"
    );
    let head = git.git_at(&ws, &["rev-parse", "HEAD"]);

    let run = shell_probe(
        &fx,
        "echo $$ > durio-shell.pid\nprintf 'agent wrote this\\n' > agent.txt\nwhile [ ! -e durio-go ]; do sleep 0.02; done",
    )
    .await;
    fx.slow_command_running(&run).await;
    let switch = || {
        fx.panel.perform(
            &fx.workspace_id,
            GitPanelAction::SwitchBranch {
                name: "topic".into(),
            },
        )
    };
    let picker = fx.panel.branches(&fx.workspace_id).unwrap().unavailable;
    assert!(
        picker
            .as_deref()
            .is_some_and(|why| why.contains("正在写入")),
        "BranchPicker says why switching is unavailable while the Run writes: {picker:?}"
    );
    let refused = switch()
        .await
        .expect_err("switching is refused while the Run writes");
    assert!(refused.contains("暂不能切换分支"), "{refused}");
    let abort = fx
        .panel
        .in_progress(&fx.workspace_id)
        .unwrap()
        .abort_unavailable;
    assert!(
        abort.as_deref().is_some_and(|why| why.contains("正在写入")),
        "the operation bar says why aborting is unavailable: {abort:?}"
    );
    let refused = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Abort)
        .await
        .expect_err("aborting is refused while the Run writes");
    assert!(refused.contains("暂不能中止"), "{refused}");
    assert_eq!(git.git_at(&ws, &["rev-parse", "HEAD"]), head);
    assert!(
        ws.join(".git/MERGE_HEAD").exists(),
        "the merge is still in progress"
    );
    assert!(
        fx.panel.records(&fx.workspace_id).unwrap().is_empty(),
        "refused operations are neither recorded nor dispatched"
    );

    std::fs::write(ws.join("durio-go"), "go").unwrap();
    let detail = fx.finished(&run).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    // 写入者收束：Run 结束后先记下批次结果，再释放写入归属（票 62）。归属在记下结果之后立刻释放，这里给它有界的时间。
    fx.settled(&fx.workspace_id).await;
    let mut abort = Some(String::new());
    for _ in 0..40 {
        abort = fx
            .panel
            .in_progress(&fx.workspace_id)
            .unwrap()
            .abort_unavailable;
        if abort.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(
        abort, None,
        "aborting is available once the Run has settled"
    );
    let aborted = fx
        .panel
        .perform(&fx.workspace_id, GitPanelAction::Abort)
        .await
        .unwrap();
    assert!(succeeded(&aborted), "{aborted:?}");
    assert!(!ws.join(".git/MERGE_HEAD").exists());
    assert_eq!(
        fx.panel.branches(&fx.workspace_id).unwrap().unavailable,
        None
    );
    let switched = switch().await.unwrap();
    assert!(succeeded(&switched), "{switched:?}");
    assert_eq!(git.git_at(&ws, &["branch", "--show-current"]), "topic");
    fx.shutdown().await;
}

fn succeeded(record: &durio_protocol::git_panel::GitPanelRecord) -> bool {
    matches!(
        record.result.as_ref().map(|result| &result.execution),
        Some(durio_protocol::git_panel::GitPanelExecution::Finished {
            exit: Some(durio_protocol::supervisor::ExecExit::Code { code: 0 }),
            ..
        })
    )
}

/// 票 86 §6：结果没能记下的面板操作只在发起它的那次应用运行里视作仍在进行；宿主重新启动时的核对（票 72）记下它随
/// 上次运行结束，之后的 Git 效果不再因它标「归属不确定」；「操作记录」里它仍是结果未记下，不冒称成功或失败。
#[tokio::test]
async fn a_panel_operation_left_unrecorded_by_the_last_app_run_no_longer_makes_later_git_effects_uncertain()
 {
    let fx = fx_with_real_git().await;
    let _git = repository(&fx);
    std::fs::create_dir_all(fx.data.join("blobs")).unwrap();
    std::fs::write(fx.workspace.join("staged.txt"), "staged\n").unwrap();
    let frozen = fx.read_only_blobs();
    let unrecorded = fx
        .panel
        .perform(
            &fx.workspace_id,
            GitPanelAction::Stage {
                path: "staged.txt".into(),
            },
        )
        .await;
    drop(frozen);
    assert!(
        unrecorded
            .as_ref()
            .is_err_and(|error| error.contains("结果没能记下")),
        "the result could not be recorded: {unrecorded:?}"
    );
    let same_run = shell_probe(&fx, &format!("{GIT} branch in-the-same-app-run")).await;
    let same_run = fx.finished(&same_run).await;
    assert!(
        matches!(
            same_run.tool_calls[0].git_effects,
            Some(durio_protocol::git_effects::ToolGitEffects::Changed {
                attribution_uncertain: true,
                ..
            })
        ),
        "within the app run that started it, the operation may still be running: {same_run:?}"
    );

    super::super::recovery::last_records(&fx.store).unwrap();
    let after_restart = shell_probe(&fx, &format!("{GIT} branch after-the-restart")).await;
    let after_restart = fx.finished(&after_restart).await;
    assert_eq!(
        after_restart.run.status,
        RunStatus::Completed,
        "{after_restart:?}"
    );
    assert!(
        matches!(
            after_restart.tool_calls[0].git_effects,
            Some(durio_protocol::git_effects::ToolGitEffects::Changed {
                attribution_uncertain: false,
                ..
            })
        ),
        "the operation ended with the app run that started it: {after_restart:?}"
    );
    let log = fx.reopened_log();
    let [
        GitLogEntry::Panel { record },
        GitLogEntry::Effect { .. },
        GitLogEntry::Effect { .. },
    ] = &log.entries[..]
    else {
        panic!("the orphan intent and both Git effects are listed: {log:?}");
    };
    assert_eq!(
        record.result, None,
        "the orphan is still listed as having no recorded result"
    );
    fx.shutdown().await;
}
