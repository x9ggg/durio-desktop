# 73 最小原生退出 RED

root 经已核对的独立短 ID、双路径守卫、NoCredentials 和无模型环境启动固定 App。实际 before-Host 日志只指向 /private/tmp/d73q1 的受控 data/cache/account-home；隔离自检通过，Gateway 精确版本握手成功。

CUA 在同一 PID 57866 打开本轮 workspace/exit-red.txt，在真实 Monaco 输入 `native73 unsaved before quit`，AX 与 JPEG 明确显示未保存；没有点击保存或任何退出确认。标记 quit-action 后实际按 Cmd-Q，工具返回 App quit，controller 自然 wait/reap exit 0 并禁用 marker。这违反「先保持打开并给可取消退出确认」；记录为 REQUIREMENT_FAILED，不冒充自动测试框架 TEST_FAILED。

退出后未再查询 App 状态，三个已登记 PID 的只读 proc_pidpath 均为空；空环境 launcher 拒绝 exit64，磁盘文件保持原内容。尚未把本次结果扩大为资源停止、恢复、force quit、400ms编辑或 Tier A 验收。原固定包、源码、依赖/guard、controller及准备检查另在 native-red-1；原生操作与本目录文件均保留。

截图首次保存因工具代码长度上限未执行，随后按原始 base64 分块保存同一 JPEG，未变换图像。打开目录第一次 Go-To Return 未采用路径，第二次通过可见候选双击再点 Open 成功；未读取目录中其他文件。
