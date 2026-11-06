# 余62点：1122到fb985静态映射

只读准备，没有Rust编译、baseline、mutant或信号；没有FF。28个目标函数体字节相同，62个静态变异位置与token均匹配。最终候选和Rust窗口待协调者给出。

| 票 | 文件 | 1122行→fb985行 | 变异 | form | 安全分组 |
| --- | --- | --- | --- | --- | --- |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 151→151 | `== -> !=` | `seq_range` | PURE_DIRECT_FIXTURE_NEEDED |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 787→796 | `\|\| -> &&` | `start_run` | RUNMANAGER_FX_TEARDOWN_GATE |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 787→796 | `> -> >=` | `start_run` | RUNMANAGER_FX_TEARDOWN_GATE |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 812→821 | `true -> false` | `receipted` | RUNMANAGER_FX_TEARDOWN_GATE |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 926→935 | `false -> true` | `accept_new` | RUNMANAGER_FX_TEARDOWN_GATE |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1008→1017 | `delete !` | `prior_turn` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 1070→1079 | `0 -> 1` | `answer_approval` | RUNMANAGER_FX_TEARDOWN_GATE |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1335→1344 | `== -> !=` | `context_content` | RUNMANAGER_FX_TEARDOWN_GATE |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1342→1351 | `== -> !=` | `context_content` | RUNMANAGER_FX_TEARDOWN_GATE |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 1561→1576 | `true -> false` | `event_fault` | RUNMANAGER_FX_TEARDOWN_GATE |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 1563→1578 | `false -> true` | `event_fault` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1679→1694 | `> -> >=` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1679→1694 | `0 -> 1` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1683→1698 | `true -> false` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1685→1700 | `false -> true` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1691→1706 | `true -> false` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1692→1707 | `false -> true` | `receive_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 55 | `apps/desktop/src-tauri/src/run_manager.rs` | 2054→2071 | `0 -> 1` | `authorize_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2085→2102 | `delete !` | `authorize_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2086→2103 | `\|\| -> &&` | `authorize_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2086→2103 | `delete !` | `authorize_tool` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2174→2191 | `delete !` | `approve_access` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2193→2210 | `+ -> -` | `ask_user` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2220→2237 | `+ -> -` | `await_decision` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2226→2243 | `0 -> 1` | `await_decision` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2241→2258 | `0 -> 1` | `await_decision` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2242→2259 | `0 -> 1` | `await_decision` | RUNMANAGER_FX_TEARDOWN_GATE |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2255→2272 | `0 -> 1` | `decision` | RUNMANAGER_FX_TEARDOWN_GATE |
| 55 | `apps/desktop/src-tauri/src/run_manager.rs` | 2308→2325 | `!= -> ==` | `execution_basis` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 2930→3002 | `delete !` | `owns_output` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 2930→3002 | `== -> !=` | `owns_output` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 54→54 | `false -> true` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `\|\| -> &&` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `!= -> ==` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `+ -> -` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `1 -> 0` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 57→57 | `false -> true` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 62→62 | `true -> false` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 63→63 | `true -> false` | `take_step` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 102→102 | `== -> !=` | `drop` | PURE_DIRECT_FIXTURE_NEEDED |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 194→194 | `true -> false` | `track_file_call` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 278→278 | `0 -> 1` | `buffer_gate` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 279→279 | `0 -> 1` | `buffer_gate` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 309→309 | `0 -> 1` | `remember_read` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 313→313 | `&& -> \|\|` | `remember_read` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 329→329 | `delete !` | `hand_back` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 330→330 | `delete !` | `hand_back` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 334→334 | `0 -> 1` | `hand_back` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 342→342 | `false -> true` | `hand_back` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `0 -> 1` | `end_waiting_file_calls` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `== -> !=` | `end_waiting_file_calls` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `&& -> \|\|` | `end_waiting_file_calls` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `delete !` | `end_waiting_file_calls` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 236→236 | `delete !` | `until_result_may_go` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 236→236 | `0 -> 1` | `until_result_may_go` | RUNMANAGER_FX_TEARDOWN_GATE |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 240→240 | `0 -> 1` | `until_result_may_go` | RUNMANAGER_FX_TEARDOWN_GATE |
| 60 | `apps/desktop/src-tauri/src/store/runs.rs` | 586→588 | `true -> false` | `claim_key` | STATIC_COMPILE_INVALID_REUSE |
| 60 | `apps/desktop/src-tauri/src/store/runs.rs` | 587→589 | `false -> true` | `claim_key` | STATIC_COMPILE_INVALID_REUSE |
| 60 | `apps/desktop/src-tauri/src/store/turns.rs` | 176→176 | `true -> false` | `can_take_next_turn` | STATIC_COMPILE_INVALID_REUSE |
| 60 | `apps/desktop/src-tauri/src/store/turns.rs` | 177→177 | `false -> true` | `can_take_next_turn` | STATIC_COMPILE_INVALID_REUSE |
| 55 | `apps/desktop/src-tauri/src/supervisor.rs` | 218→220 | `true -> false` | `probe` | SUPERVISOR_PROBE_BLOCKED |
| 60 | `apps/desktop/src-tauri/src/turn_context.rs` | 281→281 | `1 -> 0` | `truncated` | PURE_TEMP_BLOB_TIMEOUT_INVALID |

fb985336仅为静态准备输入；59就绪补修与最终freeze尚未收到，75价格修复按具体函数/依赖评估，不自动让无关证据失效。不得以函数体未变推断Gateway/Fx依赖未变。
