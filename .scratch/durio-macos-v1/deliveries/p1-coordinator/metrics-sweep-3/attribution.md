# P1 Rust CRAP 扫描归属表（worktree durio-p1-sweep，HEAD b6e17a36，基线 d8b8edea）

提交→票号：4c60415c=50，5a57ba8f=51，ce7e289b/c5ba33d2=52，b5510963=53，be9c1279/fda4e8d0=54，14e5c6ea/f05d322b=55，5ddccae5=69；05e78313/2924af5c 为集成 merge。
归属判定：git log -L<起,止>:<文件>（HEAD 行区间）；d8b8edea..HEAD 有提交且该区间最早提交不是基线祖先＝P1 新增，否则＝P1 修改；无提交＝未改动。

## CRAP ≥ 10，非测试（4 个）

| 函数 | 文件:行 | CC | 覆盖 | CRAP | d8b8edea 后提交（新→旧） | 归属 |
|---|---|---|---|---|---|---|
| durio_protocol::app::DirectoryProblem::from | crates/protocol/src/app.rs:354-365 | 5 | 0.0% | 30.0 | 4c60415c feat(editor): host opens, classifies and version-checks saves of workspace files | P1 新增 |
| durio_desktop::on_run_event | apps/desktop/src-tauri/src/main.rs:349-358 | 4 | 0.0% | 20.0 | — | 未改动 |
| durio_desktop::setup | apps/desktop/src-tauri/src/main.rs:298-331 | 4 | 0.0% | 20.0 | 5ddccae5 feat(host): persist model service settings and resolve the credential from the keychain | P1 修改 |
| durio_desktop::forward_status | apps/desktop/src-tauri/src/main.rs:338-346 | 3 | 0.0% | 12.0 | — | 未改动 |

注：DirectoryProblem::from 在 crates/protocol 内，按惯例只用 protocol 自身测试计覆盖 → 0%。补充的 cargo llvm-cov --workspace 联合覆盖（lcov-workspace.info）中它被 desktop 测试执行，仅 OsDenied、Other 两臂（app.rs:358、362）未覆盖，按约 75% 估算 CRAP≈5.4。main.rs 三个函数是 Tauri 入口，desktop 测试不运行。

## CRAP 8–10（<10），非测试（36 个；其中 d8b8edea 后新增/修改 21 个（新增 15、修改 6））

| 函数 | 文件:行 | CC | 覆盖 | CRAP | d8b8edea 后提交（新→旧） | 归属 |
|---|---|---|---|---|---|---|
| durio_desktop::workspace::check | apps/desktop/src-tauri/src/workspace.rs:101-128 | 9 | 80.0% | 9.6 | — | 未改动 |
| durio_desktop::editor::Editor::create | apps/desktop/src-tauri/src/editor.rs:271-301 | 9 | 80.8% | 9.6 | 5a57ba8f feat(51): protect dirty buffers from external changes, watch gaps and forced exits | P1 新增 |
| durio_supervisor::execute | crates/supervisor/src/main.rs:213-248 | 7 | 64.5% | 9.2 | f05d322b refactor(exec): keep the boundary code under CRAP 10 and close mutation gaps<br>14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant | P1 修改 |
| durio_desktop::supervisor::SupervisorHub::probe | apps/desktop/src-tauri/src/supervisor.rs:158-192 | 9 | 91.4% | 9.1 | f05d322b refactor(exec): keep the boundary code under CRAP 10 and close mutation gaps<br>14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant | P1 新增 |
| durio_desktop::store::runs::CoreStore::begin_attempt | apps/desktop/src-tauri/src/store/runs.rs:132-168 | 9 | 97.2% | 9.0 | — | 未改动 |
| durio_desktop::project_files::search::run | apps/desktop/src-tauri/src/project_files/search.rs:25-71 | 9 | 97.7% | 9.0 | ce7e289b feat(files): host file tree, user file operations, quick-open list and project search | P1 新增 |
| durio_desktop::toolchain::probe_login_path | apps/desktop/src-tauri/src/toolchain.rs:361-424 | 9 | 98.2% | 9.0 | be9c1279 feat(toolchain): discover, confirm, persist and check the project toolchain | P1 新增 |
| durio_desktop::baseline::Walk::file | apps/desktop/src-tauri/src/baseline.rs:185-211 | 9 | 100.0% | 9.0 | b5510963 feat(host): take write ownership and a pre-write baseline before a Run's first write | P1 新增 |
| durio_desktop::editor::classify | apps/desktop/src-tauri/src/editor.rs:487-516 | 9 | 100.0% | 9.0 | 4c60415c feat(editor): host opens, classifies and version-checks saves of workspace files | P1 新增 |
| durio_desktop::project_files::ProjectFiles::plan | apps/desktop/src-tauri/src/project_files.rs:129-148 | 9 | 100.0% | 9.0 | c5ba33d2 feat(ui): file tree, project search and quick open in the workbench<br>ce7e289b feat(files): host file tree, user file operations, quick-open list and project search | P1 新增 |
| durio_desktop::store::batches::batch_row | apps/desktop/src-tauri/src/store/batches.rs:278-289 | 9 | 100.0% | 9.0 | b5510963 feat(host): take write ownership and a pre-write baseline before a Run's first write | P1 新增 |
| durio_desktop::store::buffers::draft_content | apps/desktop/src-tauri/src/store/buffers.rs:219-229 | 9 | 100.0% | 9.0 | 5a57ba8f feat(51): protect dirty buffers from external changes, watch gaps and forced exits | P1 新增 |
| durio_desktop::store::runs::attempt_row | apps/desktop/src-tauri/src/store/runs.rs:316-336 | 9 | 100.0% | 9.0 | — | 未改动 |
| durio_desktop::store::startup::inspect | apps/desktop/src-tauri/src/store/startup.rs:106-138 | 9 | 100.0% | 9.0 | — | 未改动 |
| durio_desktop::store::startup::save_snapshot | apps/desktop/src-tauri/src/store/startup.rs:158-187 | 9 | 100.0% | 9.0 | — | 未改动 |
| durio_desktop::store::toolchain::tool_row | apps/desktop/src-tauri/src/store/toolchain.rs:110-120 | 9 | 100.0% | 9.0 | fda4e8d0 refactor(toolchain): remove duplicates and an unreachable problem; split tool_row<br>be9c1279 feat(toolchain): discover, confirm, persist and check the project toolchain | P1 新增 |
| durio_desktop::store::runs::parse_status | apps/desktop/src-tauri/src/store/runs.rs:527-548 | 8 | 82.4% | 8.4 | — | 未改动 |
| durio_supervisor::serve | crates/supervisor/src/main.rs:142-180 | 8 | 82.9% | 8.3 | 14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant | P1 修改 |
| durio_desktop::run_manager::RunManager::start_run | apps/desktop/src-tauri/src/run_manager.rs:338-415 | 8 | 88.0% | 8.1 | 05e78313 merge: integrate codex/p1-remaining into ticket 55<br>2924af5c merge: integrate codex/p1-remaining into ticket 69<br>5ddccae5 feat(host): persist model service settings and resolve the credential from the keychain<br>f05d322b refactor(exec): keep the boundary code under CRAP 10 and close mutation gaps<br>14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant<br>b5510963 feat(host): take write ownership and a pre-write baseline before a Run's first write | P1 修改 |
| durio_desktop::run_manager::RunManager::attempt_records | apps/desktop/src-tauri/src/run_manager.rs:469-482 | 8 | 90.9% | 8.0 | — | 未改动 |
| durio_desktop::data_area::AppDataArea::acquire | apps/desktop/src-tauri/src/data_area.rs:26-53 | 8 | 96.0% | 8.0 | — | 未改动 |
| durio_desktop::run_manager::RunManager::prepare_tool | apps/desktop/src-tauri/src/run_manager.rs:775-809 | 8 | 97.1% | 8.0 | f05d322b refactor(exec): keep the boundary code under CRAP 10 and close mutation gaps<br>14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant<br>b5510963 feat(host): take write ownership and a pre-write baseline before a Run's first write | P1 修改 |
| durio_desktop::blob_store::BlobStore::put | apps/desktop/src-tauri/src/blob_store.rs:73-97 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::model_settings::ModelConfig::write | apps/desktop/src-tauri/src/model_settings.rs:77-108 | 8 | 100.0% | 8.0 | 5ddccae5 feat(host): persist model service settings and resolve the credential from the keychain | P1 新增 |
| durio_desktop::project_files::ProjectFiles::execute | apps/desktop/src-tauri/src/project_files.rs:255-280 | 8 | 100.0% | 8.0 | ce7e289b feat(files): host file tree, user file operations, quick-open list and project search | P1 新增 |
| durio_desktop::run_manager::RunManager::on_frame | apps/desktop/src-tauri/src/run_manager.rs:581-615 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::store::CoreStore::open_workspace | apps/desktop/src-tauri/src/store.rs:499-522 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::store::batches::entry_object | apps/desktop/src-tauri/src/store/batches.rs:245-255 | 8 | 100.0% | 8.0 | b5510963 feat(host): take write ownership and a pre-write baseline before a Run's first write | P1 新增 |
| durio_desktop::store::buffers::CoreStore::drafts | apps/desktop/src-tauri/src/store/buffers.rs:86-106 | 8 | 100.0% | 8.0 | 5a57ba8f feat(51): protect dirty buffers from external changes, watch gaps and forced exits | P1 新增 |
| durio_desktop::store::runs::binding_row | apps/desktop/src-tauri/src/store/runs.rs:451-465 | 8 | 100.0% | 8.0 | 5ddccae5 feat(host): persist model service settings and resolve the credential from the keychain | P1 修改 |
| durio_desktop::store::runs::summary_row | apps/desktop/src-tauri/src/store/runs.rs:288-302 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::store::runs::usage_columns | apps/desktop/src-tauri/src/store/runs.rs:351-364 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::store::tools::tool_call_row | apps/desktop/src-tauri/src/store/tools.rs:240-264 | 8 | 100.0% | 8.0 | 14e5c6ea feat(exec): run project commands only inside a per-command Seatbelt grant | P1 修改 |
| durio_desktop::store::tools::CoreStore::register_tool_call | apps/desktop/src-tauri/src/store/tools.rs:88-127 | 8 | 100.0% | 8.0 | — | 未改动 |
| durio_desktop::toolchain::inspect | apps/desktop/src-tauri/src/toolchain.rs:275-309 | 8 | 100.0% | 8.0 | be9c1279 feat(toolchain): discover, confirm, persist and check the project toolchain | P1 新增 |
| durio_desktop::workspace::Workbench::open | apps/desktop/src-tauri/src/workspace.rs:228-265 | 8 | 100.0% | 8.0 | — | 未改动 |

## CRAP ≥ 10 的测试代码（工具口径，单列不计，共 63 个，含 tests 模块内的 Fx 夹具与 helper）

```
fx_supervised                                    durio_desktop::run_manager::tests                    15   0.0%    240.0
fail_through_relay_and_finish                    durio_desktop::run_manager::tests::RelayGapProbe      6   0.0%     42.0
a_proposed_tool_call_is_recorded_and_its_result_is_not_forwarded_until_recorded durio_desktop::relay::tests                           5   0.0%     30.0
a_stop_racing_the_dispatch                       durio_desktop::run_manager::tests                     5   0.0%     30.0
answers_that_do_not_belong_to_a_host_write_are_refused_and_it_keeps_waiting durio_desktop::buffers::tests                         4   0.0%     20.0
wait                                             durio_desktop::file_watch::tests                      4   0.0%     20.0
names_and_paths_that_would_leave_the_folder_or_the_workspace_are_refused durio_desktop::project_files::tests                   4   0.0%     20.0
when_the_host_cannot_record_run_status_it_shows_the_gap_and_stops_the_run durio_desktop::run_manager::tests                     4   0.0%     20.0
when_the_trace_cannot_be_recorded_the_run_stops_and_shows_the_gap durio_desktop::run_manager::tests                     4   0.0%     20.0
finished                                         durio_desktop::run_manager::tests::Fx                 4   0.0%     20.0
start                                            durio_desktop::run_manager::tests::RelayGapProbe      4   0.0%     20.0
marker_update_child_process                      durio_desktop::store::startup::tests                  4   0.0%     20.0
stop_file_growth                                 durio_desktop::store::startup::tests                  4   0.0%     20.0
tree                                             durio_desktop::workspace::tests                       4   0.0%     20.0
content                                          durio_desktop::baseline::tests::Fx                    3   0.0%     12.0
a_recovered_draft_shows_a_newer_or_deleted_disk_and_never_overwrites_it durio_desktop::buffers::tests                         3   0.0%     12.0
damaged_recovery_material_is_reported_and_its_content_is_not_restored durio_desktop::buffers::tests                         3   0.0%     12.0
intact                                           durio_desktop::buffers::tests                         3   0.0%     12.0
text_of                                          durio_desktop::buffers::tests                         3   0.0%     12.0
opened                                           durio_desktop::buffers::tests::Fx                     3   0.0%     12.0
saved                                            durio_desktop::editor::tests                          3   0.0%     12.0
text                                             durio_desktop::editor::tests                          3   0.0%     12.0
opened                                           durio_desktop::editor::tests::Fx                      3   0.0%     12.0
refused                                          durio_desktop::editor::tests::Fx                      3   0.0%     12.0
files_listed                                     durio_desktop::project_files::tests::Fx               3   0.0%     12.0
listed                                           durio_desktop::project_files::tests::Fx               3   0.0%     12.0
not_listed                                       durio_desktop::project_files::tests::Fx               3   0.0%     12.0
search_within                                    durio_desktop::project_files::tests::Fx               3   0.0%     12.0
a_response_that_cannot_be_recorded_leaves_a_gap_and_stops_further_requests durio_desktop::relay::tests                           3   0.0%     12.0
a_tool_call_proposed_by_a_response_that_could_not_be_saved_is_not_registered durio_desktop::relay::tests                           3   0.0%     12.0
classification_covers_whole_json_bodies_failed_streams_and_unreachable_upstreams durio_desktop::relay::tests                           3   0.0%     12.0
known_secrets_never_reach_the_core_store_blobs_or_error_summaries durio_desktop::relay::tests                           3   0.0%     12.0
settled                                          durio_desktop::relay::tests::Fx                       3   0.0%     12.0
trace_gaps                                       durio_desktop::relay::tests::Fx                       3   0.0%     12.0
a_trace_gap_asks_the_gateway_to_stop_the_run     durio_desktop::run_manager::tests                     3   0.0%     12.0
gone                                             durio_desktop::run_manager::tests                     3   0.0%     12.0
once_a_run_has_ended_its_relay_token_no_longer_works durio_desktop::run_manager::tests                     3   0.0%     12.0
pi_runs_a_shell_command_once_in_the_workspace_through_the_host_and_replies_from_its_result durio_desktop::run_manager::tests                     3   0.0%     12.0
removed                                          durio_desktop::run_manager::tests                     3   0.0%     12.0
the_gateway_never_receives_the_upstream_credential_and_shown_metadata_is_redacted durio_desktop::run_manager::tests                     3   0.0%     12.0
the_read_seam_hands_out_only_a_recorded_output_of_that_call_while_the_run_may_read durio_desktop::run_manager::tests                     3   0.0%     12.0
zombie                                           durio_desktop::run_manager::tests                     3   0.0%     12.0
appears                                          durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
gateway_instance                                 durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
gateway_pid                                      durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
slow_command_running                             durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
tool_ended                                       durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
tool_registered                                  durio_desktop::run_manager::tests::Fx                 3   0.0%     12.0
a_new_data_area_has_nothing_to_protect_and_reports_the_check_it_actually_ran durio_desktop::store::startup::tests                  3   0.0%     12.0
after_an_abnormal_exit_a_store_whose_version_cannot_be_read_keeps_the_passed_check durio_desktop::store::startup::tests                  3   0.0%     12.0
assert_cut_short_marker_updates_keep_the_abnormal_exit durio_desktop::store::startup::tests                  3   0.0%     12.0
file_digests                                     durio_desktop::store::startup::tests                  3   0.0%     12.0
p0_store                                         durio_desktop::store::startup::tests                  3   0.0%     12.0
reopen_after_a_cut_short_marker_update           durio_desktop::store::startup::tests                  3   0.0%     12.0
upgraded_snapshot                                durio_desktop::store::startup::tests                  3   0.0%     12.0
walk                                             durio_desktop::store::startup::tests                  3   0.0%     12.0
confirming_again_replaces_the_whole_registration durio_desktop::toolchain::tests                       3   0.0%     12.0
outcome                                          durio_desktop::toolchain::tests                       3   0.0%     12.0
a_folder_on_a_volume_without_stable_object_ids_is_not_opened durio_desktop::workspace::tests                       3   0.0%     12.0
not_opened                                       durio_desktop::workspace::tests                       3   0.0%     12.0
opened                                           durio_desktop::workspace::tests                       3   0.0%     12.0
problem                                          durio_desktop::workspace::tests                       3   0.0%     12.0
unavailable                                      durio_desktop::workspace::tests                       3   0.0%     12.0
```
