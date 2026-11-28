# D-4 两个分支的补测

产品行为在 `07500875c` 里已经实现，这里只补用例。为取得有效 RED，临时改坏了 `RunManager::export_scan` 的两个分支，跑完 `red` 后用备份原样还原（`git diff` 为空），再跑 `green`：

- 停用／撤权分支：守卫改为 `withheld && false`，于是这两种状态落到通用分支；
- 读不出即停止分支：`(_, Err(reason)) => return Err(…)` 改为 `(_, Err(_)) => "本进程已知的凭证"`。

`red` 里两条都 TEST_FAILED：第一条没有在扫描处停下，导出一直走到「所选范围内没有 Run」才失败；第二条写出的覆盖说明不对。

用例（`run_manager/tests/trace_export.rs`，走 `RunManager::export_runs`，`Model::Keychain` 夹具，用 `FakeCredentials` 注入 `Denied`）：

- `an_export_whose_enabled_credential_cannot_be_read_stops_and_writes_nothing`
- `an_export_with_the_service_disabled_or_revoked_does_not_read_its_credential`：停用、撤权各跑一遍；切换状态后再让凭证读取失败，如果宿主去读就会失败。
