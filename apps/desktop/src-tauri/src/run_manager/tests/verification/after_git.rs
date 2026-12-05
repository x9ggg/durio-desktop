//! 票 118（父规格 114 §1，票 12 `12:105,131`）：分支切换、合并与接受「让 durio 解决」的改动批次之后，旧的检查证据
//! 是否仍适用只靠既有的磁盘清单比对；非 Node 项目的测试项如实为未验证。仓库是票 86 的真实临时仓库夹具，面板操作经
//! 真实执行监督器与系统 Git，证据来自真实 Pi 的检查运行。

use durio_protocol::app::{AcceptChanges, AcceptOutcome, AcceptScope};
use durio_protocol::git_panel::{GitPanelAction, GitPanelExecution, GitPanelRecord};
use durio_protocol::supervisor::ExecExit;

use super::super::git_effects::repository;
use super::*;
use crate::test_support::git::GitFixture;

/// 一个已提交的 npm 项目（main 上 src/a.js 为 `a = 1`）及一个从它分出、只改了 src/a.js 的 `theirs` 分支。
async fn project_with_theirs() -> (Fx, GitFixture) {
    let fx = fx_with_real_git().await;
    fx.put("package.json", NPM_PROJECT);
    fx.put("package-lock.json", "{}");
    fx.put("src/a.js", "export const a = 1;\n");
    fx.put("durio-check.sh", PASSING_TAP);
    let git = repository(&fx);
    git.git_at(&fx.workspace, &["switch", "-qc", "theirs"]);
    fx.put("src/a.js", "export const a = 2;\n");
    git.git_at(&fx.workspace, &["commit", "-qam", "theirs"]);
    git.git_at(&fx.workspace, &["switch", "-q", "main"]);
    (fx, git)
}

/// main 也改了 src/a.js，之后的 `git merge theirs` 会在它上面冲突。
fn diverge(fx: &Fx, git: &GitFixture) {
    fx.put("src/a.js", "export const a = 3;\n");
    git.git_at(&fx.workspace, &["commit", "-qam", "ours"]);
}

fn merge_conflicts(fx: &Fx, git: &GitFixture) {
    assert!(
        !git.command_at(&fx.workspace, &["merge", "theirs"])
            .status
            .success(),
        "the merge stops on src/a.js"
    );
    assert!(fx.workspace.join(".git/MERGE_HEAD").exists());
}

fn succeeded(record: &GitPanelRecord) -> bool {
    matches!(
        record.result.as_ref().map(|result| &result.execution),
        Some(GitPanelExecution::Finished {
            exit: Some(ExecExit::Code { code: 0 }),
            ..
        })
    )
}

impl Fx {
    /// 检查 Run 收束后（批次结果已记下、写入归属已释放）面板才可切换；给它有界的时间。
    async fn panel_available(&self) {
        self.settled(&self.workspace_id).await;
        for _ in 0..80 {
            if self
                .panel
                .branches(&self.workspace_id)
                .unwrap()
                .unavailable
                .is_none()
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("the panel never became available after the check Run settled");
    }

    async fn panel_ok(&self, action: GitPanelAction) {
        let record = self
            .panel
            .perform(&self.workspace_id, action)
            .await
            .unwrap();
        assert!(succeeded(&record), "{record:?}");
    }

    /// 测试项的证据因 src/a.js 改变而不再适用；Git 管理目录的变化不算被测输入。
    fn assert_stale_on_src(&self) {
        let test = self.judged("script:test");
        assert_eq!(
            (test.conclusion, test.evidence.as_deref()),
            (Conclusion::Unverified, None),
            "{test:?}"
        );
        assert!(
            test.stale
                .iter()
                .any(|r| r.contains("相关输入已变") && r.contains("src/a.js")),
            "{test:?}"
        );
        assert!(
            test.stale.iter().all(|r| !r.contains(".git")),
            "Git metadata is not a tested input: {test:?}"
        );
        let report = self.report();
        assert_eq!(report.conclusion, Conclusion::Unverified);
        assert!(
            report.gaps.contains(&"script:test".to_owned()),
            "{report:?}"
        );
    }
}

/// 面板切到 `theirs`：工作区的 src/a.js 换成该分支的版本，main 上取得的证据不再适用。
#[tokio::test]
async fn switching_to_a_branch_that_changes_a_checked_file_makes_the_evidence_stale() {
    let (fx, git) = project_with_theirs().await;
    fx.checked_run("durio-fake:verify-held").await;
    assert_eq!(fx.judged("script:test").conclusion, Conclusion::Passed);

    fx.panel_available().await;
    fx.panel_ok(GitPanelAction::SwitchBranch {
        name: "theirs".into(),
    })
    .await;
    assert_eq!(
        git.git_at(&fx.workspace, &["branch", "--show-current"]),
        "theirs"
    );
    fx.assert_stale_on_src();
    fx.shutdown().await;
}

/// 在 durio 之外完成的合并（终端里 `git merge`）把 src/a.js 带进工作区，证据不再适用。
#[tokio::test]
async fn a_merge_completed_outside_durio_that_changes_a_checked_file_makes_the_evidence_stale() {
    let (fx, git) = project_with_theirs().await;
    fx.checked_run("durio-fake:verify-held").await;
    assert_eq!(fx.judged("script:test").conclusion, Conclusion::Passed);

    fx.settled(&fx.workspace_id).await;
    git.git_at(&fx.workspace, &["merge", "-q", "--no-edit", "theirs"]);
    fx.assert_stale_on_src();
    fx.shutdown().await;
}

/// 合并在 src/a.js 上冲突，用户改好后在面板标记已解决，再经 CommitBox 提交完成合并（面板「继续」）：证据不再适用。
#[tokio::test]
async fn a_merge_continued_in_the_panel_that_changes_a_checked_file_makes_the_evidence_stale() {
    let (fx, git) = project_with_theirs().await;
    diverge(&fx, &git);
    fx.checked_run("durio-fake:verify-held").await;
    assert_eq!(fx.judged("script:test").conclusion, Conclusion::Passed);

    fx.panel_available().await;
    merge_conflicts(&fx, &git);
    fx.put("src/a.js", "export const a = 4;\n");
    fx.panel_ok(GitPanelAction::MarkResolved {
        path: "src/a.js".into(),
    })
    .await;
    fx.panel_ok(GitPanelAction::Commit {
        message: "Merge branch 'theirs'".into(),
    })
    .await;
    assert!(!fx.workspace.join(".git/MERGE_HEAD").exists());
    fx.assert_stale_on_src();
    fx.shutdown().await;
}

/// 「让 durio 解决」只把草稿填进同一会话；用户发出后，下一个 Turn 改写冲突的 src/a.js，用户接受这个改动批次。
/// 接受不改变磁盘，也不让冲突前取得的证据重新适用。
#[tokio::test]
async fn accepting_the_batch_of_a_durio_conflict_resolution_leaves_the_earlier_evidence_stale() {
    let (fx, git) = project_with_theirs().await;
    diverge(&fx, &git);
    let first = fx.checked_run("durio-fake:verify-held").await;
    assert_eq!(fx.judged("script:test").conclusion, Conclusion::Passed);

    fx.settled(&fx.workspace_id).await;
    merge_conflicts(&fx, &git);
    fx.put(
        "durio-probe.sh",
        "printf 'export const a = 4;\\n' > src/a.js\necho DURIO_PROBE_DONE\n",
    );
    let resolving = fx
        .next_turn(
            &first.task_id,
            "Resolve the merge conflict in src/a.js durio-fake:shell-probe",
        )
        .await;
    let detail = fx.finished(&resolving.id).await;
    assert_eq!(detail.run.status, RunStatus::Completed, "{detail:?}");
    let batches = fx.settled(&fx.workspace_id).await;
    let batch = batches
        .iter()
        .find(|b| b.run_id == resolving.id)
        .expect("the resolving Turn left a Change Batch");
    assert!(
        batch.files.iter().any(|f| f.path == "src/a.js"),
        "{batch:?}"
    );
    let accepted = fx
        .review()
        .accept(&AcceptChanges {
            batch_id: batch.batch_id.clone(),
            scope: AcceptScope::Batch,
            files: batch
                .files
                .iter()
                .map(crate::review::tests::shown_file)
                .collect(),
        })
        .unwrap();
    assert!(
        matches!(accepted, AcceptOutcome::Accepted { .. }),
        "{accepted:?}"
    );
    assert_eq!(
        std::fs::read_to_string(fx.workspace.join("src/a.js")).unwrap(),
        "export const a = 4;\n"
    );
    fx.assert_stale_on_src();
    fx.shutdown().await;
}

/// 没有 package.json 的 Python／uv 项目：不做其他生态的命令发现；测试项为未验证并写明原因，整体不判失败也不判通过。
#[tokio::test]
async fn a_python_project_without_package_json_leaves_the_test_item_unverified_with_its_reason() {
    let fx = fx().await;
    fx.put(
        "pyproject.toml",
        "[project]\nname = \"todo\"\nversion = \"0.1.0\"\n\n[dependency-groups]\ndev = [\"pytest\"]\n",
    );
    fx.put("uv.lock", "version = 1\n");
    fx.put("src/todo/__init__.py", "def add(a, b):\n    return a + b\n");
    fx.put(
        "tests/test_todo.py",
        "from todo import add\n\n\ndef test_add():\n    assert add(1, 2) == 3\n",
    );
    let run = fx.start("Keep the todo items durio-fake:reply-only");
    fx.finished(&run.id).await;

    let report = fx.report();
    let keys: Vec<&str> = report.items.iter().map(|i| i.item_key.as_str()).collect();
    assert_eq!(keys, ["requirement", "script:test"], "{report:#?}");
    let test = fx.judged("script:test");
    assert_eq!(
        (test.conclusion, test.evidence.as_deref()),
        (Conclusion::Unverified, None),
        "{test:?}"
    );
    assert!(test.basis.contains("没有 package.json"), "{test:?}");
    assert_eq!(report.conclusion, Conclusion::Unverified, "{report:#?}");
    assert!(report.gaps.contains(&"script:test".to_owned()));
    fx.shutdown().await;
}
