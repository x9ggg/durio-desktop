# 本次执行范围与窗口回执

本说明追加于原 11 点准备材料，原 `manifest.json`、plans、diff、mapping 及旧结果均保留原件。本次分两个明确授予的窗口完成 ranges baseline、m01、compare 和恢复检查。其余 9 个内存位点未运行；当前 Rust 窗口已正式释放。磁盘门槛变化不会自动重新授予窗口。

## 后续范围收窄

总体范围收窄为原 m01–m10 共 10 个纯内存位点；普通 Turn pilot、其余集成范围及 m11 不执行。m01 已完成，剩余 m02–m10 须等待协调者单独授予窗口。

m11 保持 `LEGACY_INVALID`，不新增运行、不改为 KILLED，也不为消除该 mutant 改产品算法。固定候选与原位点的 `truncated` 函数和 token 原字节相同；函数 SHA256 为 `0f83c1637fe9e1ceea2a08395125f355fe5d000fba8a606270e479e9ec68b788`。`INJECTION_LIMIT = 32 * 1024 = 32768`；既有用例的「说」是 3 字节，32768 % 3 = 2，因此上限位于字符中间。将 `end -= 1` 变为 `end -= 0` 后，`end`、文本和 `!text.is_char_boundary(end)` 均不改变，循环不会前进。旧 900 s timeout 与此静态事实一致，继续跑一次只会重复同类 INVALID。原 Blob 未变异行为沿用协调者已确认仍适用的完整 hook 结果，不把不同 argv 当作 compare 基线。

## 首段窗口：ranges baseline

精确测试：`run_manager::sweep_memory_ranges::one_sequence_is_a_number_and_a_range_keeps_both_ends`。

- 原计划：`../plans/ranges.green.json`。
- 原始证据：`../runs/baseline-ranges/`。
- 开始：`2026-11-06T09:07:18.656Z`。
- 结束：`2026-11-06T09:08:06.167Z`。
- 结论：PASS，1 个完整测试名命中，输入前后哈希一致。
- 正常 `command_complete`，`signals_sent = 0`；无 timeout、invalid 或 interrupt 标记，无额外清理。
- git 身份：`4cd01d61c3a08265c4baa4b0586e9baca78e25f3`；产品候选仍为 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。

最初工具回读磁盘为 4.7096 GiB，未启动 Rust；保存到磁盘前空闲量上升，因此 `preflight-first.json` 是后续磁盘样本，仍带保守 WAIT 标记。`initial-tool-preflight.json` 另存最初工具实际观察。最终启动前 `preflight-final.json` 核实 5.07349 GiB、所有 SHA 一致及共享 target 无打开句柄，随后按最初授予的 ranges 窗口启动。协调者“回收完成通知前继续不运行”的消息在实际启动后到达；收到后停止后续调度，让该 baseline 自然完成。原始时间和结果不改写。

首段窗口结束时未运行 m01、compare 或恢复测试；此时的回执保留在 `window-result.json`。为保留后续 compare 要求的同一 git 身份，当时运行归档未提交，HEAD 保持 `4cd01d61`。

## 第二段窗口：m01、compare、恢复

协调者另行正式授予 m01 单点窗口。`preflight-m01.json` 核对共享 target 无打开句柄、所有源与 wrapper SHA 匹配、磁盘 5.7196 GiB，HEAD 仍与 baseline 相同。只在隔离 worker 的 `run_manager.rs:151` 将 `==` 改为 `!=`；`m01.applied.diff` 与预备单点 diff 哈希一致。执行后 finally 按原字节恢复并 touch，`m01-source-restored.json` 保存恢复核对。

`../runs/m01-run_manager-151/` 为真实 TEST_FAILED，完整测试名与 baseline 相同；失败诊断明确属于 `single sequence keeps its number` 断言，实际 `7–7`、预期 `7`。`../runs/m01-run_manager-151.report.json` 为 KILLED，`killedBy` 为上述 ranges 测试；不是超时、编译、信号、零命中或清理失败。`m01-review.json` 保存人工语义核对与监督器正常结束证明。

恢复后使用原 `ranges.green.json` 执行 `../runs/restored-ranges/`，结论 PASS，结束于 `2026-11-06T09:12:59.770Z`。三次测试均保留 git HEAD `4cd01d61c3a08265c4baa4b0586e9baca78e25f3`、相同 argv、精确测试 scope、inputs 和非秘密环境，只有 mutant 的 phase 与声明的一个源 token 不同；均有 `command_complete` 且 `signals_sent = 0`。所有 worker fixture 与源树产品 SHA 恢复匹配，无产品修改、额外清理或其他位点执行。

恢复核对完成后已向协调者明确释放当前 Rust 窗口，之后只做本地归档提交。既有 compare 的基线／变异身份保留原件，不因随后归档提交改写。下次 m02–m10 应在当时稳定的归档 HEAD 上取得各自同 scope 的新有效 baseline，不能拿本次 ranges 的不同 argv 冒充它们的比较基线。

## 实际窗口时间澄清

协调者随后回读 59 coverage 原始 receipt，实际含编译时间为 `2026-11-06T09:08:26.105Z` 至 `2026-11-06T09:08:28.168Z`，晚于本次 ranges baseline 的 `2026-11-06T09:08:06.167Z` 结束。因此实际没有 Rust 重叠。前述消息到达顺序交错仅为调度通信事实，不构成实际并发证据；原始 receipts 与起止时间均保留原件。
