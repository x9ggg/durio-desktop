# 第12批后的剩余归属checkpoint

产品候选 `1122a57c2a84b2b304b2d9baa2090496240826bb`；原归属 `1d17fb81b577c2037f75a1b58d2f0882b292b362`。这里只扫描源码，没有执行mutant。共111行：55=3、56=5、57=11、60=10、61=33、64=49。64交fresh64，其余等待票72/Gateway修复后的候选。

仅相等源码行+当前静态mutator位点核对，规划用；不证明函数/依赖/测试未漂移。票72后重新核对候选与对应scope基线。原归属和序号不丢弃。

| 票 | 文件 | 原行→1122行 | 变异 | form | 状态／边界 |
| --- | --- | --- | --- | --- | --- |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 151→151 | `== -> !=` | `seq_range` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 787→787 | `\|\| -> &&` | `start_run` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 787→787 | `> -> >=` | `start_run` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 812→812 | `true -> false` | `receipted` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 926→926 | `false -> true` | `accept_new` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1008→1008 | `delete !` | `prior_turn` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 1070→1070 | `0 -> 1` | `answer_approval` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1335→1335 | `== -> !=` | `context_content` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/run_manager.rs` | 1342→1342 | `== -> !=` | `context_content` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 1561→1561 | `true -> false` | `event_fault` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 56 | `apps/desktop/src-tauri/src/run_manager.rs` | 1563→1563 | `false -> true` | `event_fault` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1679→1679 | `> -> >=` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1679→1679 | `0 -> 1` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1683→1683 | `true -> false` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1685→1685 | `false -> true` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1691→1691 | `true -> false` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 1692→1692 | `false -> true` | `receive_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 55 | `apps/desktop/src-tauri/src/run_manager.rs` | 2054→2054 | `0 -> 1` | `authorize_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2085→2085 | `delete !` | `authorize_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2086→2086 | `\|\| -> &&` | `authorize_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2086→2086 | `delete !` | `authorize_tool` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2174→2174 | `delete !` | `approve_access` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2193→2193 | `+ -> -` | `ask_user` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2220→2220 | `+ -> -` | `await_decision` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2226→2226 | `0 -> 1` | `await_decision` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2241→2241 | `0 -> 1` | `await_decision` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2242→2242 | `0 -> 1` | `await_decision` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 57 | `apps/desktop/src-tauri/src/run_manager.rs` | 2255→2255 | `0 -> 1` | `decision` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 55 | `apps/desktop/src-tauri/src/run_manager.rs` | 2308→2308 | `!= -> ==` | `execution_basis` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 2930→2930 | `delete !` | `owns_output` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager.rs` | 2930→2930 | `== -> !=` | `owns_output` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 54→54 | `false -> true` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `\|\| -> &&` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `!= -> ==` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `+ -> -` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 56→56 | `1 -> 0` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 57→57 | `false -> true` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 62→62 | `true -> false` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 63→63 | `true -> false` | `take_step` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 102→102 | `== -> !=` | `drop` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 194→194 | `true -> false` | `track_file_call` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 278→278 | `0 -> 1` | `buffer_gate` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 279→279 | `0 -> 1` | `buffer_gate` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 309→309 | `0 -> 1` | `remember_read` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 313→313 | `&& -> \|\|` | `remember_read` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 329→329 | `delete !` | `hand_back` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 330→330 | `delete !` | `hand_back` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 334→334 | `0 -> 1` | `hand_back` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 342→342 | `false -> true` | `hand_back` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `0 -> 1` | `end_waiting_file_calls` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `== -> !=` | `end_waiting_file_calls` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `&& -> \|\|` | `end_waiting_file_calls` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/files.rs` | 354→354 | `delete !` | `end_waiting_file_calls` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 236→236 | `delete !` | `until_result_may_go` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 236→236 | `0 -> 1` | `until_result_may_go` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 61 | `apps/desktop/src-tauri/src/run_manager/pause.rs` | 240→240 | `0 -> 1` | `until_result_may_go` | NOT_VALIDLY_MEASURED；等待票72/Gateway修复候选；先重做受影响scope基线，精确核对源码/依赖漂移，不能在1122重复旧受影响scope |
| 60 | `apps/desktop/src-tauri/src/store/runs.rs` | 586→586 | `true -> false` | `claim_key` | LEGACY_INVALID；旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K |
| 60 | `apps/desktop/src-tauri/src/store/runs.rs` | 587→587 | `false -> true` | `claim_key` | LEGACY_INVALID；旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K |
| 60 | `apps/desktop/src-tauri/src/store/turns.rs` | 176→176 | `true -> false` | `can_take_next_turn` | LEGACY_INVALID；旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K |
| 60 | `apps/desktop/src-tauri/src/store/turns.rs` | 177→177 | `false -> true` | `can_take_next_turn` | LEGACY_INVALID；旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K |
| 55 | `apps/desktop/src-tauri/src/supervisor.rs` | 218→218 | `true -> false` | `probe` | NOT_VALIDLY_MEASURED；probe的true→false取消nonblocking，accept可能阻塞；不得启动真实默认宿主/默认数据自检；需独立合成边界与监督 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 135→135 | `1 -> 0` | `push` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 138→138 | `> -> >=` | `push` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 253→253 | `+ -> -` | `settled` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 253→253 | `+ -> -` | `settled` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 518→518 | `delete !` | `resize` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 575→575 | `0 -> 1` | `output` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 666→666 | `false -> true` | `launch` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 718→718 | `true -> false` | `launch` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 798→798 | `&& -> \|\|` | `noted` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 900→900 | `delete !` | `widened` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 902→902 | `\|\| -> &&` | `widened` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 903→903 | `\|\| -> &&` | `widened` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 910→910 | `delete !` | `with_session` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 923→923 | `&& -> \|\|` | `settled` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `apps/desktop/src-tauri/src/terminal.rs` | 1023→1023 | `delete !` | `settle` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 60 | `apps/desktop/src-tauri/src/turn_context.rs` | 281→281 | `1 -> 0` | `truncated` | LEGACY_INVALID；旧INVALID须单列：4个bool-pattern编译错误先核对当前精确diff；1个纯covers超时只在有效baseline和逐PID监督下补，不追认旧K |
| 64 | `crates/platform/src/macos.rs` | 165→143 | `0 -> 1` | `session_members` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 167→145 | `== -> !=` | `session_members` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 168→146 | `&& -> \|\|` | `session_members` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 196→174 | `== -> !=` | `signal_process` | NOT_VALIDLY_MEASURED；仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号 |
| 64 | `crates/platform/src/macos.rs` | 196→174 | `0 -> 1` | `signal_process` | NOT_VALIDLY_MEASURED；仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号 |
| 64 | `crates/platform/src/macos.rs` | 197→175 | `true -> false` | `signal_process` | NOT_VALIDLY_MEASURED；仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号 |
| 64 | `crates/platform/src/macos.rs` | 200→178 | `== -> !=` | `signal_process` | NOT_VALIDLY_MEASURED；仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号 |
| 64 | `crates/platform/src/macos.rs` | 200→178 | `false -> true` | `signal_process` | NOT_VALIDLY_MEASURED；仅可在冻结exact diff证明pid/signal操作数未变后，对刚创建、身份钉住、有限寿命child用TERM；不使用枚举返回值清理；禁止KILL/组信号 |
| 64 | `crates/platform/src/macos.rs` | 376→401 | `0 -> 1` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 377→402 | `* -> /` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 380→405 | `< -> <=` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 380→405 | `0 -> 1` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 383→408 | `< -> <=` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 384→409 | `/ -> *` | `list_pids` | NOT_VALIDLY_MEASURED；未变异own-session基线RED：PID0特殊语义；9点未启动。fresh64修复后固定新candidate并通过对应只读基线，返回列表永不用于清理 |
| 64 | `crates/platform/src/macos.rs` | 507→532 | `delete !` | `take_terminal` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/platform/src/macos.rs` | 508→533 | `0 -> 1` | `take_terminal` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/platform/src/macos.rs` | 511→536 | `1 -> 0` | `take_terminal` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/platform/src/macos.rs` | 511→536 | `0 -> 1` | `take_terminal` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/platform/src/macos.rs` | 521→546 | `== -> !=` | `pass_fd` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/platform/src/macos.rs` | 522→547 | `0 -> 1` | `pass_fd` | NOT_VALIDLY_MEASURED；操作控制终端/fd/前台组；尚未证明可与全局信号/宿主隔离，不能直接跑原session.rs或全platform；需独立已验证进程边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 55→55 | `0 -> 1` | `handle` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 75→75 | `0 -> 1` | `handle` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 78→78 | `0 -> 1` | `handle` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 155→155 | `true -> false` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 160→160 | `> -> >=` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 160→160 | `0 -> 1` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 161→161 | `&& -> \|\|` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 161→161 | `delete !` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 161→161 | `&& -> \|\|` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 161→161 | `delete !` | `execute` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 264→264 | `0 -> 1` | `relay` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 265→265 | `1 -> 0` | `relay` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/interactive.rs` | 293→293 | `delete !` | `feed` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |
| 64 | `crates/supervisor/src/main.rs` | 346→348 | `false -> true` | `collect` | NOT_VALIDLY_MEASURED；未完成安全scope评估；优先纯函数/合成Platform/临时SQLite；不得直接全desktop或启动默认宿主，native launch/PTY须先证明独立边界 |

57审批23点和60其余43点保留旧具体失败依据；新candidate下先做精确复用审计，只因实际漂移补测。已完成1–12批不整体重跑。60表中4点为旧编译INVALID、1点为旧timeout，不能称为剩余5个行为存活。

危险边界：原platform/session.rs包含KILL清理，不执行；toolchain hung shell、platform/process_group ignoreTerminate、gateway两条ignoreTerminate夹具会产生失控fork，不执行。禁止全platform/full desktop。所有返回PID列表仅用于断言；teardown只等已知Child正常退出，必要回收仅对已证明归属的正PID逐个TERM。遗留durio-probe.sh不动，TERM不足保留现场报协调者。

原始材料、target和工作树全部保留。本阶段冻结后让出slot，等协调者唤回；没有修改tracker、产品或其他worktree。
