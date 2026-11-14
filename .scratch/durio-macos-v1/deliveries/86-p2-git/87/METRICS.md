# 87 逐函数 CRAP

## 第二次尝试的诊断修正

`a1f22f1856626d5c86436396ede982218e5c4ffe` 只修改 `apps/desktop/src-tauri/src/run_manager/tests/services.rs:341` 的 `Asking::output`。crapper 实测 CC 1、行覆盖率 100%、CRAP 1；dryer 无 ≥0.8 候选。mutator 实际调用按内建规则跳过测试文件，没有执行变异，不将工具 exit 0 报为变异通过。受控真实入口拒绝验证了缺输出时仍失败且原始状态／原因可见，详见 [第二次尝试](ATTEMPT-2.md)。产品函数均未变化，下面第一轮度量按原范围复用。

## 第一轮产品实现

原始 crapper 输出、EDN、LCOV 与结构化选择记录分别见外部证据目录的 `crapper.txt`、`crap.edn`、`coverage.lcov`、`changed-crap.json`。`changed-crap.py` 按与起点 `101da0f85` 的真实差异范围，从 crapper 自身解析与计分结果选择变更函数；未手算覆盖率。

全部被工具计入的变更函数 CRAP <10，最高 9.19。产品函数包括 Git 环境模块五个函数、SupervisorHub 的 authorize/probe/prepare_probe、RunManager::effective 与 Terminals::prepare。Host::start 是 cfg(test) 夹具；其他测试／test_support 行单独保留。crapper 内建跳过嵌入的 mod tests，未人为伪造其分数。SYSTEM_PROMPT 是常量变更，无函数分数，实际请求测试与行为变异另有证据。

LCOV 来自五项环境测试与补充的既有 shell 测试，未对没有命中的函数填造覆盖率。0% 表示本次仪器化样本没有命中；普通模型约定等实际 GREEN 见 mutation-baseline，完整常规检查见提交日志。

| 源文件与函数 | 行 | CC | 覆盖率 | CRAP |
| --- | ---: | ---: | ---: | ---: |
| `apps/desktop/src-tauri/src/host.rs` · `durio_desktop::host::Host::start` | 198 | 2 | 0.0% | 6.00 |
| `apps/desktop/src-tauri/src/run_manager.rs` · `durio_desktop::run_manager::RunManager::effective` | 2301 | 8 | 76.3% | 8.85 |
| `apps/desktop/src-tauri/src/run_manager/tests.rs` · `durio_desktop::run_manager::tests::pi_runs_a_shell_command_once_in_the_workspace_through_the_host_and_replies_from_its_result` | 1454 | 3 | 96.4% | 3.00 |
| `apps/desktop/src-tauri/src/run_manager/tests/git_environment.rs` · `durio_desktop::run_manager::tests::git_environment::git_environment_run_commits_as_the_user_without_exposing_private_configuration` | 5 | 1 | 100.0% | 1.00 |
| `apps/desktop/src-tauri/src/run_manager/tests/turns.rs` · `durio_desktop::run_manager::tests::turns::ordinary_runs_send_the_task_scoped_git_convention_to_the_model` | 10 | 1 | 0.0% | 2.00 |
| `apps/desktop/src-tauri/src/supervisor.rs` · `durio_desktop::supervisor::SupervisorHub::probe` | 375 | 8 | 90.6% | 8.05 |
| `apps/desktop/src-tauri/src/supervisor.rs` · `durio_desktop::supervisor::SupervisorHub::prepare_probe` | 409 | 4 | 100.0% | 4.00 |
| `apps/desktop/src-tauri/src/supervisor.rs` · `durio_desktop::supervisor::SupervisorHub::authorize` | 427 | 3 | 100.0% | 3.00 |
| `apps/desktop/src-tauri/src/supervisor/git_environment.rs` · `durio_desktop::supervisor::git_environment::prepare` | 8 | 1 | 100.0% | 1.00 |
| `apps/desktop/src-tauri/src/supervisor/git_environment.rs` · `durio_desktop::supervisor::git_environment::generate` | 13 | 5 | 100.0% | 5.00 |
| `apps/desktop/src-tauri/src/supervisor/git_environment.rs` · `durio_desktop::supervisor::git_environment::global` | 24 | 4 | 100.0% | 4.00 |
| `apps/desktop/src-tauri/src/supervisor/git_environment.rs` · `durio_desktop::supervisor::git_environment::write` | 31 | 5 | 100.0% | 5.00 |
| `apps/desktop/src-tauri/src/supervisor/git_environment.rs` · `durio_desktop::supervisor::git_environment::copy_identity` | 39 | 4 | 100.0% | 4.00 |
| `apps/desktop/src-tauri/src/terminal.rs` · `durio_desktop::terminal::Terminals::prepare` | 838 | 8 | 73.5% | 9.19 |
| `apps/desktop/src-tauri/src/terminal/tests.rs` · `durio_desktop::terminal::tests::fx_in_home` | 61 | 2 | 93.4% | 2.00 |
| `apps/desktop/src-tauri/src/terminal/tests.rs` · `durio_desktop::terminal::tests::a_terminal_runs_under_the_same_grant_and_boundary_as_a_run_command` | 743 | 1 | 0.0% | 2.00 |
| `apps/desktop/src-tauri/src/terminal/tests/git_environment.rs` · `durio_desktop::terminal::tests::git_environment::git_environment_live_terminals_keep_independent_configuration_snapshots` | 5 | 1 | 100.0% | 1.00 |
| `apps/desktop/src-tauri/src/terminal/tests/git_environment.rs` · `durio_desktop::terminal::tests::git_environment::git_environment_unwritable_execution_area_refuses_the_terminal` | 40 | 1 | 100.0% | 1.00 |
| `apps/desktop/src-tauri/src/terminal/tests/git_environment.rs` · `durio_desktop::terminal::tests::git_environment::git_environment_unreadable_or_invalid_identity_refuses_execution` | 60 | 3 | 97.0% | 3.00 |
| `apps/desktop/src-tauri/src/terminal/tests/git_environment.rs` · `durio_desktop::terminal::tests::git_environment::git_environment_terminal_uses_the_same_minimum_without_inventing_missing_identity` | 99 | 2 | 100.0% | 2.00 |
| `apps/desktop/src-tauri/src/test_support/git_environment.rs` · `durio_desktop::test_support::git_environment::account` | 8 | 1 | 100.0% | 1.00 |
| `apps/desktop/src-tauri/src/test_support/git_environment.rs` · `durio_desktop::test_support::git_environment::probe` | 33 | 2 | 100.0% | 2.00 |
| `apps/desktop/src-tauri/src/test_support/git_environment.rs` · `durio_desktop::test_support::git_environment::assert_visible` | 61 | 3 | 100.0% | 3.00 |
