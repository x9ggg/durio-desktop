//! Run 列表的分页、选择与按 Task 读取（票 132）。

use durio_protocol::app::{RunSelection, RunSummary};

use super::{Fx, accept, binding, fx};
use crate::store::turns::{Continuation, TurnInput};
use crate::store::{CommandReceipt, NewRun};

/// 在另一个已登记的 Workspace 里受理一次输入。
fn accept_elsewhere(fx: &mut Fx, project: &tempfile::TempDir, run_id: &str) -> RunSummary {
    let workspace_id = fx
        .store
        .register_workspace(project.path().to_str().unwrap())
        .unwrap()
        .id;
    fx.store
        .accept_run(NewRun {
            run_id,
            workspace_id: &workspace_id,
            input: "elsewhere",
            binding: &binding(run_id),
        })
        .unwrap()
}

fn accepted_at(fx: &Fx, run_id: &str, at: i64) {
    fx.store
        .conn
        .execute(
            "UPDATE run SET accepted_at = ?2 WHERE id = ?1",
            (run_id, at),
        )
        .unwrap();
}

fn ids(runs: &[RunSummary]) -> Vec<&str> {
    runs.iter().map(|run| run.id.as_str()).collect()
}

#[test]
fn the_run_list_reads_pages_of_100_newest_first_and_a_run_accepted_while_paging_is_neither_repeated_nor_skipped()
 {
    let mut fx = fx();
    let other = tempfile::tempdir().unwrap();
    for i in 0..250 {
        accept(&mut fx, &format!("run-{i:03}"));
    }
    accept_elsewhere(&mut fx, &other, "elsewhere");
    let workspace = fx.workspace_id.clone();

    let first = fx.store.run_page(&workspace, None).unwrap();
    accept(&mut fx, "run-new");
    let second = fx.store.run_page(&workspace, first.next).unwrap();
    let third = fx.store.run_page(&workspace, second.next).unwrap();

    assert_eq!(
        [first.runs.len(), second.runs.len(), third.runs.len()],
        [100, 100, 50],
        "pages hold 100 runs of this workspace"
    );
    assert_eq!(third.next, None, "nothing older than the last page");
    let read: Vec<&str> = [&first, &second, &third]
        .iter()
        .flat_map(|page| ids(&page.runs))
        .collect();
    let expected: Vec<String> = (0..250).rev().map(|i| format!("run-{i:03}")).collect();
    assert_eq!(
        read, expected,
        "newest first, each run once, the run accepted while paging is not mixed into later pages"
    );
    let reread = fx.store.run_page(&workspace, None).unwrap();
    assert_eq!(ids(&reread.runs[..2]), ["run-new", "run-249"]);
}

#[test]
fn choosing_every_run_before_a_date_is_resolved_by_the_host_and_a_picked_set_keeps_only_runs_of_the_workspace()
 {
    let mut fx = fx();
    let other = tempfile::tempdir().unwrap();
    for id in ["old-1", "old-2", "new-1"] {
        accept(&mut fx, id);
    }
    accept_elsewhere(&mut fx, &other, "old-elsewhere");
    for (id, at) in [
        ("old-1", 1_000),
        ("old-2", 1_999),
        ("new-1", 2_000),
        ("old-elsewhere", 1_000),
    ] {
        accepted_at(&fx, id, at);
    }
    let workspace = fx.workspace_id.clone();

    let before = fx
        .store
        .selected_runs(&workspace, &RunSelection::Before { before: 2_000 })
        .unwrap();
    assert_eq!(before, ["old-2", "old-1"]);
    assert_eq!(
        fx.store
            .count_selected_runs(&workspace, &RunSelection::Before { before: 2_000 })
            .unwrap(),
        before.len(),
        "票 134: Before count matches selected_runs"
    );
    assert_eq!(
        fx.store
            .count_selected_runs(&workspace, &RunSelection::Before { before: 1_000 })
            .unwrap(),
        0,
        "票 134: boundary accepted_at < before is strict"
    );

    let picked = RunSelection::Runs {
        run_ids: vec![
            "new-1".into(),
            "new-1".into(),
            "old-elsewhere".into(),
            "missing".into(),
        ],
    };
    assert_eq!(
        fx.store.selected_runs(&workspace, &picked).unwrap(),
        ["new-1"]
    );
    assert_eq!(
        fx.store.count_selected_runs(&workspace, &picked).unwrap(),
        1,
        "票 134: Runs count deduplicates and filters by workspace"
    );
    assert_eq!(
        fx.store
            .count_selected_runs(&workspace, &RunSelection::Runs { run_ids: vec![] })
            .unwrap(),
        0,
        "票 134: empty selection counts zero"
    );
}

#[test]
fn the_runs_of_a_task_read_by_its_identity_newest_first() {
    let mut fx = fx();
    let first = accept(&mut fx, "first");
    accept(&mut fx, "unrelated");
    fx.store
        .finish_run("first", &durio_protocol::app::RunStatus::Completed, None)
        .unwrap();
    let workspace_id = fx.workspace_id.clone();
    fx.store
        .accept_run_once(
            NewRun {
                run_id: "second",
                workspace_id: &workspace_id,
                input: "again",
                binding: &binding("second"),
            },
            &TurnInput {
                task: Some(Continuation {
                    task_id: &first.task_id,
                    last_turn: &first.turn_id,
                }),
                ..TurnInput::default()
            },
            &CommandReceipt {
                scope: "startRun",
                key: "second",
                content_sha256: "second",
            },
        )
        .unwrap();

    let runs = fx.store.task_runs(&first.task_id).unwrap();
    let turns: Vec<(&str, i64)> = runs.iter().map(|r| (r.id.as_str(), r.turn_seq)).collect();
    assert_eq!(turns, [("second", 2), ("first", 1)]);
}

#[test]
fn upgrading_keeps_each_existing_run_at_its_turn_in_its_task() {
    let before = crate::store::MIGRATIONS
        .iter()
        .position(|sql| sql.contains("ALTER TABLE run ADD COLUMN turn_seq"))
        .expect("the turn migration exists");
    let fx = super::fx_with_schema(&crate::store::MIGRATIONS[..before]);
    let workspace = fx.workspace_id.clone();
    let project: String = fx
        .store
        .conn
        .query_row(
            "SELECT project_id FROM workspace WHERE id = ?1",
            [&workspace],
            |r| r.get(0),
        )
        .unwrap();
    fx.store
        .conn
        .execute_batch(&format!(
            "INSERT INTO session VALUES ('s1', '{project}', 1), ('s2', '{project}', 1);
             INSERT INTO task VALUES ('t1', '{project}', '{workspace}', 's1', 1),
                 ('t2', '{project}', '{workspace}', 's2', 1);
             INSERT INTO turn (id, session_id, input, accepted_at) VALUES
                 ('u1', 's1', 'first', 1), ('u2', 's2', 'other', 2), ('u3', 's1', 'again', 3);
             INSERT INTO agent_instance VALUES ('a1', 't1', 'pi-sdk', 1), ('a2', 't2', 'pi-sdk', 1);"
        ))
        .unwrap();
    for (run, task, turn, agent) in [
        ("r1", "t1", "u1", "a1"),
        ("r2", "t2", "u2", "a2"),
        ("r3", "t1", "u3", "a1"),
    ] {
        fx.store
            .conn
            .execute(
                "INSERT INTO run (id, task_id, turn_id, agent_instance_id, project_id, workspace_id, workspace_root,
                  agent_provider, sdk_package, sdk_version, adapter_version, model_service, model_id, protocol,
                  upstream_base_url, relay_endpoint, status, output, accepted_at, ended_at)
                  VALUES (?1, ?2, ?3, ?4, ?5, ?6, '/ws', 'pi-sdk', 'pkg', '1.4.0', '0.1.0', 'svc', 'm',
                  'openai-responses', 'http://x/v1', 'http://y/v1', 'completed', 'reply', 1, 9)",
                (run, task, turn, agent, &project, &workspace),
            )
            .unwrap();
    }
    let area = fx.store._area.clone();
    let (_data, _project) = (fx._data, fx._project);
    drop(fx.store);

    let (upgraded, _) = crate::store::CoreStore::open(area).unwrap();

    let page = upgraded.run_page(&workspace, None).unwrap();
    let turns: Vec<(&str, i64)> = page
        .runs
        .iter()
        .map(|r| (r.id.as_str(), r.turn_seq))
        .collect();
    assert_eq!(turns, [("r3", 2), ("r2", 1), ("r1", 1)]);
}

/// 票 148 Seam ①：`run_page_for_project` 复用 `run_project` 索引键集翻页，支持全部／单 Workspace 筛选，
/// 且软移除 Workspace 的历史 Run 仍按不可变根展示名称并带 `workspace_removed = true`。
#[test]
fn project_run_page_uses_run_project_index_filters_workspaces_and_marks_removed() {
    let mut fx = fx();
    let repo_b_dir = tempfile::tempdir().unwrap();
    let other_proj_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx.store.area().root());

    let project_id: String = fx
        .store
        .conn
        .query_row(
            "SELECT project_id FROM workspace WHERE id = ?1",
            [&fx.workspace_id],
            |r| r.get(0),
        )
        .unwrap();
    let root_b = crate::workspace::check(repo_b_dir.path(), &protected).unwrap();
    let crate::store::AddWorkspaceStored::Added {
        workspace: ws_b, ..
    } = fx
        .store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    else {
        panic!("repo B must be added to project");
    };
    let other_ws = fx
        .store
        .register_workspace(other_proj_dir.path().to_str().unwrap())
        .unwrap();

    // 验证 SQLite 查询计划走 run_project 索引（不扫描全表）。
    let plan: Vec<String> = fx
        .store
        .conn
        .prepare(
            "EXPLAIN QUERY PLAN SELECT r.id FROM run r WHERE r.project_id = ?1 AND r.rowid < ?2 ORDER BY r.rowid DESC LIMIT 101",
        )
        .unwrap()
        .query_map(rusqlite::params![&project_id, i64::MAX], |r| r.get(3))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert!(
        plan.iter().any(|line| line.contains("run_project")),
        "expected run_project index in query plan: {plan:?}"
    );

    // 交错写入 105 条本项目 Run（Repo A 与 Repo B）与 2 条其他项目 Run。
    for i in 1..=105 {
        let ws = if i % 2 == 0 {
            &ws_b.id
        } else {
            &fx.workspace_id
        };
        let run_id = format!("p-run-{i:03}");
        fx.store
            .accept_run(NewRun {
                run_id: &run_id,
                workspace_id: ws,
                input: "work",
                binding: &binding(&run_id),
            })
            .unwrap();
    }
    for i in 1..=2 {
        let run_id = format!("other-run-{i}");
        fx.store
            .accept_run(NewRun {
                run_id: &run_id,
                workspace_id: &other_ws.id,
                input: "elsewhere",
                binding: &binding(&run_id),
            })
            .unwrap();
    }

    // 软移除 Repo B，历史 Run 仍应在项目列表里出现且标记 workspace_removed = true。
    fx.store
        .conn
        .execute(
            "UPDATE workspace SET removed_at = 99999 WHERE id = ?1",
            [&ws_b.id],
        )
        .unwrap();

    // 全部工作目录键集翻页：第 1 页 100 条，第 2 页 5 条，无其他项目 Run 泄漏。
    let p1 = fx
        .store
        .run_page_for_project(&project_id, None, None)
        .unwrap();
    assert_eq!(p1.runs.len(), 100);
    assert!(p1.next.is_some());
    assert!(p1.runs.iter().all(|r| r.project_id == project_id));
    let p2 = fx
        .store
        .run_page_for_project(&project_id, None, p1.next)
        .unwrap();
    assert_eq!(p2.runs.len(), 5);
    assert_eq!(p2.next, None);
    let mut all_ids: Vec<String> = p1
        .runs
        .iter()
        .chain(&p2.runs)
        .map(|r| r.id.clone())
        .collect();
    assert_eq!(all_ids.len(), 105);
    assert_eq!(all_ids.first().map(String::as_str), Some("p-run-105"));
    assert_eq!(all_ids.last().map(String::as_str), Some("p-run-001"));
    all_ids.sort();
    all_ids.dedup();
    assert_eq!(all_ids.len(), 105, "no duplicates across keyset pages");

    // 检查已移除 Repo B 的标记与不可变标签。
    let b_run = p1.runs.iter().find(|r| r.workspace_id == ws_b.id).unwrap();
    assert!(b_run.workspace_removed);
    assert_eq!(
        b_run.workspace_label,
        crate::store::workspace_label(&ws_b.root_path)
    );
    let a_run = p1
        .runs
        .iter()
        .find(|r| r.workspace_id == fx.workspace_id)
        .unwrap();
    assert!(!a_run.workspace_removed);

    // 按单个 Workspace 筛选：仅返回 Repo B 的 52 条（偶数 2..=104）。
    let only_b = fx
        .store
        .run_page_for_project(&project_id, Some(&ws_b.id), None)
        .unwrap();
    assert_eq!(only_b.runs.len(), 52);
    assert!(
        only_b
            .runs
            .iter()
            .all(|r| r.workspace_id == ws_b.id && r.workspace_removed)
    );
}

#[test]
fn project_scope_selection_includes_sibling_and_removed_workspaces_without_bleeding_other_projects()
{
    let mut fx = fx();
    let project_id: String = fx
        .store
        .conn
        .query_row(
            "SELECT project_id FROM workspace WHERE id = ?1",
            [&fx.workspace_id],
            |r| r.get(0),
        )
        .unwrap();
    let dir_b = tempfile::tempdir().unwrap();
    let dir_c = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let protected = crate::workspace::ProtectedDirs::new(home.path(), fx._data.path());
    let root_b = crate::workspace::check(dir_b.path(), &protected).unwrap();
    let root_c = crate::workspace::check(dir_c.path(), &protected).unwrap();
    let ws_b = match fx
        .store
        .add_workspace_to_project(&project_id, &root_b)
        .unwrap()
    {
        crate::store::AddWorkspaceStored::Added { workspace, .. } => workspace.id,
        other => panic!("expected Added for ws_b, got {other:?}"),
    };
    let ws_c = match fx
        .store
        .add_workspace_to_project(&project_id, &root_c)
        .unwrap()
    {
        crate::store::AddWorkspaceStored::Added { workspace, .. } => workspace.id,
        other => panic!("expected Added for ws_c, got {other:?}"),
    };
    let other_project_dir = tempfile::tempdir().unwrap();

    accept(&mut fx, "run-a");
    for (ws_id, run_id) in [(&ws_b, "run-b"), (&ws_c, "run-c")] {
        fx.store
            .accept_run(NewRun {
                run_id,
                workspace_id: ws_id,
                input: "sibling",
                binding: &binding(run_id),
            })
            .unwrap();
    }
    accept_elsewhere(&mut fx, &other_project_dir, "run-other");
    for (id, at) in [
        ("run-a", 1_000),
        ("run-b", 1_500),
        ("run-c", 1_800),
        ("run-other", 1_000),
    ] {
        accepted_at(&fx, id, at);
    }

    // 软移除 ws_c 后，其历史 Run 仍必须被项目范围的选法包含。
    fx.store
        .conn
        .execute(
            "UPDATE workspace SET removed_at = 2000 WHERE id = ?1",
            [&ws_c],
        )
        .unwrap();

    let scope = crate::store::RunScope::parse(Some(&project_id), None).unwrap();
    assert!(crate::store::RunScope::parse(None, None).is_err());

    let by_date = RunSelection::Before { before: 1_900 };
    assert_eq!(
        fx.store.selected_runs_in(scope, &by_date).unwrap(),
        ["run-c", "run-b", "run-a"]
    );
    assert_eq!(fx.store.count_selected_runs_in(scope, &by_date).unwrap(), 3);

    let by_ids = RunSelection::Runs {
        run_ids: vec![
            "run-b".into(),
            "run-c".into(),
            "run-other".into(),
            "missing".into(),
        ],
    };
    assert_eq!(
        fx.store.selected_runs_in(scope, &by_ids).unwrap(),
        ["run-c", "run-b"]
    );
    assert_eq!(fx.store.count_selected_runs_in(scope, &by_ids).unwrap(), 2);

    // 单工作目录筛选仍然严格隔离。
    let only_b = crate::store::RunScope::parse(Some(&project_id), Some(&ws_b)).unwrap();
    assert_eq!(
        fx.store.selected_runs_in(only_b, &by_ids).unwrap(),
        ["run-b"]
    );
}
