# 下一真实 Host 切片：首次确认与 cancel 后的新实例

169 份实际输入在 `source/`，`binding.json` SHA `6b0e306965300157e1578387262d275b1f07968072b404d3559a70c9eabcebc2`。相对已通过 12 GREEN 的 candidate1 只改 `host.rs` 与 `run_manager/tests/recovery/quit.rs`。尚未 Cargo、测试、full 或 native。

新增真实 Host API `confirm_quit` 的可编译骨架只转发已实现的 `Lifecycle.begin_stop`，封受理并返回 Stopping；**尚未实现 stop-owned**。这样先从实际 Host 入口得到行为 RED，而不是编译失败或只测 reducer。cfg(test) 一次性 oneshot 扣住确认的 continuation，测试取消后明确新开另一个实例，再放开旧 continuation。这个 seam 不替代任何执行 / 回收路径。

`plans/first-stop-{list,red}.json` 的唯一 FQN：

`run_manager::tests::recovery::quit::confirming_quit_stops_only_the_old_workspace_instances_and_cancel_keeps_the_host_usable`

真实流程为：显式自建 account-home/Keychains、实际 self_check/Gateway、Host 自己的 inspect/register、两个 Workspace 各一个有限 Pipes；捕获 Gateway / supervisor / command 的 pid+started_micros。确认停在 seam 后读两个原实例的 stop intent，cancel，再显式启动一个新的有限 Pipes；释放旧 continuation 后观察新实例没有被停止，同一个 Gateway 仍活着，marker 非空。随后向所有尚可交互实例输入 go，等实际结局/collection、正常 Host.shutdown，再按捕获身份只读核对，最后断言业务。

预期原始业务失败是两个旧实例没有 stop_requested_at。缺停止时原实例必须从 go 真实 exit7，新实例 exit0；超时 exit91 不算业务 RED。当前骨架也会返回早先 Stopping 的旧回复，GREEN 需要在 cancel 赢后返回当前真实状态，不回写旧请求。控制面若被提前 shutdown，新实例可能拒绝，测试保留该结果并先做正常清理再断言，不通过 setup unwrap 隐藏这项违约。没有 Fx Drop backstop、外部 PID/组信号或真实默认数据访问。

原 review 用例只把完全相同的合成工具链准备提取成 `register_host_tools`；全部旧条件保持。`plans/review-control-green.json` 是这一个受影响的直接对照，既有相同 FQN list 可复用，不重跑其余11项。

GREEN 的实现边界：Lifecycle 关闭受理、捕获原 targets、同步受理 stop 必须同锁完成，随后才可异步等待/进入 test seam。cancel 后不能重新扫描并停止新请求。首次确认只停 Run/Terminal/Job 等工作，不能调用最终 Host.shutdown 关闭 Gateway/relay/Hub 来伪造 ready。旧实例真实停止后不复活；返回保持文件/草稿与真实状态可用。完整资源投影、记录 Join、final/cancel 原子两序及实际晚到失败仍继续后续切片，不由本条外推。

申请范围为新 exact artifact list + 单项 RED（真实失败后最小 GREEN）+ 上述直接 control。执行时复核唯一 Rust owner、>=4GiB、新鲜源码/依赖/无注入及实际 Cargo artifacts；首个任何错误原件保留，编译/资源/到期为 INVALID。不自动 full/native。
