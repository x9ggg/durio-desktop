# 72-A 本轮原生实际动作表（未启动）

guard/overlay：`target/native72a-source-ee478-1`，`native72a_guard.rs` SHA `6b611e4e518847f6b7fe202489abbf02fe36cd0c3a21fe9714c731c7462d3f21`。原161编译输入与新84前端输入在no-sign构建前后相同；guard3个逐名exact测试PASS。构建首轮缺overlay dist的失败保留，修正仅链接到本轮root产物。

具体绑定为 `../checks/native-bundle-prepared-1/binding.json`：全新 `/private/tmp/durio-t72-user-release-20261106-1`、短HOME `/private/tmp/t72a1`，identifier `app.durio.desktop.dev.native72a20261106`。bundle唯一入口 `Durio72A.app/Contents/MacOS/launcher72a` 固定执行新根内的 `fail_closed_launcher.py`；后者原字节等已审副本，清空调用者环境，只固定HOME/PATH。app/supervisor/launcher/Info/marker各SHA已保存。真实app SHA `a8b7ea82c436338cfa5bd10b60964219d4192c6d67372e72f82def5023790e57`，从no-sign bundle仅重命名为launcher要求的durio-desktop。原构建bundle不改。

1. root核对本表、绑定和实际launcher后取得GUI窗口。仅在此前置之后，用已绑定6ff热harness的 `seed_a_synthetic_user_release_record_for_native_inspection` 完整名 `--exact --ignored` 预置；先同参数 `--list`，核对恰1名，执行后集合也须恰1名。显式DATA/WORKSPACE仅新根。Seeder检查新marker/两个固定路径后创建合成Run和变更，不启动命令或模型。
2. `control_native.py 1` 以空环境执行固定唯一入口，保存PID/开始时刻/argv/hash并等待正常UI退出；实际data/cache双路径通过日志必须在Host启动前出现。UI工具只选择本轮新identifier/实际bundle，不查询默认app。
3. 选合成Run：保存AX/PNG，核对命令synthetic command; never executed、工作目录、历史已存线索与未知执行结局。打开解除面板后取消一次；确认尚无裁定。再打开，核对未勾选或空说明不能提交；勾选并填写“72-A 原生合成验证：无真实命令启动，确认此合成对象相关进程已停止”，明确点击确认。保存用户确认、未经核对与原未知结局。
4. 正常Cmd-Q后由controller自然wait/reap；不对已退出App调用可能自动launch的UI查询。仅从同一入口执行 `control_native.py 2`、然后 `3`，每次保存持久裁定/说明/时间、原未知collection/exit/output、合成Workspace；不点击New Run/接受/恢复/模型配置。每次用正常Cmd-Q收尾。
5. 只读新隔离库核对process_recovery恰1个确认、原ToolCall未知事实和批次结果；模型请求/授权/Run数量与seed后快照一致，不能据低CRAP或C探针代替UI证据。native不另声称信号零；该边界由已PASS的独立Host阳性/marker审计证明。
6. 全部本轮已知app退出后禁用本marker，空环境直接执行唯一launcher，须自然exit64且不出现Host前路径通过日志。保存disabled原字节、负例raw及退出状态，释放GUI窗口。实际关闭之后不再查询应用；不重新启用此marker。

范围仅上述新合成对象。无默认数据区读取/枚举/修复，无模型/真实命令/凭证库/签名/TCC操作。若出现未知路径、未知进程或guard未先通过，停止本轮并保存原始失败，不自动重开或修复。
