# 72-A 原生合成观察结果

v3-short-id受控native壳完成首轮确认和两次重开，三次正常Cmd-Q并由controller自然wait/reap，退出均0。新marker已disabled，空环境唯一bundle入口自然exit64，于app exec前拒绝；之后未查询退出App。实际GUI窗口已释放。此证据只对应本票新合成对象，未确认任何真实运行对象，也不是用户对真实对象的人工接受。

## 对象和来源

- bundle `/private/tmp/durio-t72-user-release-20261106-1/Durio72A.app`，ID app.durio.t72a1106，marker v3-short-id；新data/cache与保留v2失败区不同。
- app SHA f2764d6138cc33e563d9bcdc0f72510d4f321d313f7b3203f7bda24163c8f83b；supervisor ceab3e528a391c897587ff847c9d0f8512cf923ff4605ede68429bd33c0fbcaf。seed只用独立保存的acc40e热harness，单名实际--list/--exact/--ignored恰1 PASS。
- `native-plan-short-id-1`保存受控overlay补丁、guard、启动器、实际动作与编译来源。产品161原输入不变；测试壳替代Platform账户home为新BASE/account-home，Tauri/Pi HOME为SHORT/home；NoCredentials/environmentNone，不配置模型。
- 三次Host前实际data/cache/account守卫均通过，隔离自检均Passed。保留实际自检的4条synthetic commands（workspace cat/echo阳性、受控AppData cat阴性、空account-home ls阴性、受控loopback阴性）；不是整轮无命令，也不证明真实账户HOME隔离。

## 观察与核对

| 动作 | 可回读证据 |
| --- | --- |
| 原未知事实、命令、cwd、历史PID线索、有限来源说明 | 01-before-confirm.ax.txt/png |
| 未勾选/空说明禁提交；取消不产生确认 | 02-unchecked-empty、03-checked-empty、database-after-cancel.json/db |
| 明确勾选并填写完整合成说明再点击确认 | 04-ready-to-confirm、05-user-confirmed-unverified |
| 用户确认、未经核对；原ToolCall结果未知/原Pending保留；改动待审阅 | 05/06 AX+PNG、database-after-confirm.json/db |
| 两次重开，同ID/确认时刻/说明、恰一批次结果 | 07-first-reopen、08-second-reopen、database-reopen-2/3.json/db |
| 正常退出与全部已知链收尾；禁用入口拒绝 | identity/exit-1/2/3、known-chain-final.json、disabled-entry.*、marker.* |

以上文件均在 `checks/native72a-short-id-observation-1`。`verification.json`核对各阶段数据库与全部工件SHA：原ToolCall整行从确认前到最终相同，collection仍Pending；用户事实ID `01a1b109-8d4c-7769-a788-9d6b968391d4`，confirmedAt1793971755834保持不变，结果恰1。Run/ToolCall/model_request分别保持1，approval保持0，acceptance/restore未增加；seed中的1个model_request是合成历史占位，没有新模型请求或Attempt。原生未点击接受/恢复/新Run/模型设置。

controller保存的是启动时launcher的ps/同PID exec链与已固定app文件hash，未声称另有运行中OS可执行映像核对。没有控制器发送的停止信号；正常产品自检/退出会收束自己拥有的进程。确认操作的零信号结论来自独立 `signal-spy-receipt-darwin-1` 阳性→清log→确认marker至真实lease可用的测试，不外推到native整个生命周期或shutdown。

## 首次失败和限制

原v1尚未启动即发现账户元数据绕过HOME；v2适配后seed PASS，但App首次启动因111/108字节socket超过SUN_LEN而abort(-6)，未进UI/确认，立即禁用marker并保留失败库。v3短ID使SHORT两socket为90/87字节，BASE118/115及多字节超长在Host前拒绝；5 guard/8 launcher checks有效通过后才重新seed/launch。旧v1/v2包、源码、marker和binding均保留；1a43/65e native guard harness被后续同package编译覆盖的字节保留偏差详native-short-id-harness-preservation-1.json，不伪称旧binary仍在。

额外观察：确认前Run/ToolCall正确显示未决占用，但既有Trace的Change Batch state=released文案仍写“写入者已收束，写入归属已释放”。root核定为72必修：先保存现有describeChangeBatch用例的有效RED（一次deepEqual同时命中有/无baseline两条旧label），再仅将两处label改为“批次已结束”/“基线未建立，批次已结束”及修正注释，定向GREEN 1 PASS。新文字未在旧native包观察；其余确认控件、持久化及域输入不变，原生对应路径继续适用。旧源码/测试及原始截图/AX不改写。五项Rust mutation随后有效KILLED并恢复5 PASS；完整normal-hook-2随后PASS并提交产品93e596a949f8928774d907c101f8b15f53918a01；仍待独立merger，不能据native观察关票。
