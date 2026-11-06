# 72-A account 测试壳实际动作（待启动前核对）

新overlay `/Users/nineofour/.codex/worktrees/durio-p1-72-user-release/Durio-desktop/target/native72a-source-account-1`。`source-binding.json` / `test-shell.patch` 记录且只允许：native package/identifier、Host前data/cache/account守卫、NoCredentials+environmentNone，以及Platform::user_home固定到本轮BASE/account-home，seeder仅换新marker。产品161原输入不变，产品macos.rs未改。新guard4个逐名exact测试、launcher7项检查与no-sign构建均PASS。

实际绑定见 `../checks/native-bundle-account-prepared-1/binding.json`；guard/test二进制对应 `compiled-source-binding.json`。新app SHA `a28e3fe7f50f8f23290176dae19349e84ea109b5b39427db16f16ba00fb753dd`；overlay supervisor SHA `ceab3e528a391c897587ff847c9d0f8512cf923ff4605ede68429bd33c0fbcaf`。新marker `durio-t72a-native-20261106-1-v2-account`，accountHome固定 `/private/tmp/durio-t72-user-release-20261106-1/account-home`，区别于Tauri/Pi的合成HOME `/private/tmp/t72a1/home`。新account的Library/Keychains为空、自建、无链接且当前UID归属；launcher和Host前guard均核对固定marker/account归属。旧bundle/launcher/disabled marker和首次binding原字节保留，新v2不满足旧backend的v1守卫。

1. root核对新guard/Platform适配/launcher/绑定后取得GUI窗口，才运行从此overlay编译的热harness `/Users/nineofour/.codex/worktrees/durio-p1-72-user-release/Durio-desktop/target/debug/deps/durio_desktop_native72a-24281964719c33fc`，SHA `65e8211082590c3061a7774af7ef9e8c2029bd346f4fd02c766a7a1e442dd9f8`；单个完整名 `run_manager::tests::recovery::user_release::seed_a_synthetic_user_release_record_for_native_inspection --exact --ignored`。先实际--list确认恰1名，执行后集合也须恰1名。显式DATA/WORKSPACE只新BASE，marker/account路径预检后seed。不能使用旧6ff seeder。
2. `native-plan-account-1/control_native.py 1` 空调用者环境执行本轮bundle唯一launcher72a，记录PID/argv/开始时刻/hash并等待正常退出。实际data/cache/account日志须在Host前通过。只选择实际新bundle `/private/tmp/durio-t72-user-release-20261106-1/Durio72A.app` / identifier `app.durio.desktop.dev.native72a20261106`，不查询默认app。
3. 保留完整SupervisorHub::self_check。每次启动会执行受控synthetic commands：`cat <canary> && echo written > written.txt`（自建Workspace阳性）；`cat <隔离AppData/self-check/canary>`（阴性）；`ls -a <新account-home>`（阴性）；`exec 3<>/dev/tcp/127.0.0.1/<自建listener端口>`（loopback阴性）。目录、canary、端口由此新数据区/exec区创建并正常清理。没有模型或合成历史命令的重放；不能声称整轮无命令。不是对真实账户HOME隔离的验收。
4. UI选合成Run，保存AX/PNG，核对synthetic command; never executed、工作目录、历史线索与未知结局。解除面板先取消，确认未产生事实；再打开，核对未勾选/空说明禁提交；勾选并填“72-A 原生合成验证：此历史命令未启动，确认此合成对象相关进程已停止”，明确点确认。保存用户确认、未经核对、时刻/说明和原未知事实；不接受/恢复改动、不新Run、不配模型。
5. 正常Cmd-Q，自然wait/reap；退出后不再调用App查询。相同唯一入口 `control_native.py 2`、`3` 再开两次，观察持久用户事实和原未知结局，每次正常退出。只读新隔离库比较seed后与最终的Run/model_request/approval数量、原ToolCall和batch结果。native不另声称信号为零；zero-signal边界沿用独立已PASS的Host阳性/marker/lease证据。
6. 所有本轮已知App退出后将新v2 marker设disabled，空环境从唯一launcher重开须自然exit64并拒绝于app exec前。保存原marker/disabled字节、负例raw/退出，之后不重新启用、不查询退出App。释放GUI窗口。

默认应用数据区、真实账户home/Keychain均不读取/枚举/修复；无真实模型/凭证/签名/TCC操作。出现未知路径或前置guard不符即停止并保存失败，不自动修复或重开。
