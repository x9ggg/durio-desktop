| 函数 | 文件:行 | CC | 覆盖 | CRAP | d8b8edea 后提交（新→旧） | 归属 |
|---|---|---|---|---|---|---|
| durio_protocol::app::DirectoryProblem::from | crates/protocol/src/app.rs:354-365 | 5 | 0.0% | 30.0 | 4c60415c feat(editor): host opens, classifies and version-checks saves of workspace files | P1 新增 |
| durio_desktop::on_run_event | apps/desktop/src-tauri/src/main.rs:349-358 | 4 | 0.0% | 20.0 | — | 未改动 |
| durio_desktop::setup | apps/desktop/src-tauri/src/main.rs:298-331 | 4 | 0.0% | 20.0 | 5ddccae5 feat(host): persist model service settings and resolve the credential from the keychain | P1 修改 |
| durio_desktop::forward_status | apps/desktop/src-tauri/src/main.rs:338-346 | 3 | 0.0% | 12.0 | — | 未改动 |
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
