# 72-A 原生合成验证方案（尚未执行）

目标：观察真实 Tauri Run 详情中命令、工作目录、已存进程线索、两步显式确认及「用户确认、未经核对」，重开后仍保留裁定与原未知结局。该观察与真实对象的人类接受、Tier A、签名/TCC/Keychain 均分开。

## 唯一实验对象

- 全新根目录 `/private/tmp/durio-t72-user-release-20261106-1`，短 HOME 别名 `/private/tmp/t72a1`。
- 唯一 bundle `Durio72A.app`，identifier `app.durio.desktop.dev.native72a20261106`，新 marker `durio-t72a-native-20261106-1-v1`。不启用既有 native72 bundle/marker。
- 数据/缓存固定在新根的 `home/Library/Application Support/<新identifier>` 与 `home/Library/Caches/<新identifier>`；Workspace 固定在根的 `workspace`。全部为新合成数据，没有任何默认数据区读取、枚举或修复。
- 只 seed 合成已交出但无身份的历史命令、完整基线和新文件。命令明确写 `synthetic; never executed`，不真的启动命令、假上游或模型。使用 `ModelSources::unconfigured()` 的等价无配置启动，不注入任何 DURIO_MODEL_* 或凭证值。

## 两层前置守卫

复用 `../native-1/` 已验证 launcher/guard 结构，以本轮固定新根、marker 与 identifier 生成新副本。受控 source overlay 仅修改 native package 名、Tauri identifier/productName、main setup 前置守卫和无配置模型源；保存补丁与源码 hash。

1. bundle 的唯一 `CFBundleExecutable` 为新的 fail-closed launcher；它从固定绝对路径读取 marker、验证 app/supervisor hash 和所有路径无链接逃逸，清空调用者环境后固定 HOME/PATH。拒绝参数覆盖；无模型端点或凭证。
2. 二进制在 `Host::launch`/`AppDataArea::acquire` 前检查 **Tauri 实际解析出的 data/cache 两个路径**。先做词法 allowlist，再检查允许根内链接与 marker；对默认或其他外部路径在任何 stat/canonicalize/读取之前拒绝。直接运行后端、UI 工具丢失 HOME 自动重开也必须被这一层拒绝。
3. 先跑无 GUI 负例：缺/错/disabled marker、空调用者环境、data 越界、cache 越界、data/cache/marker 链接逃逸、hash 错误、覆盖参数。只有预期拒绝且零 Host 启动才继续。

## 观察与停止顺序

1. 协调者核对本方案与守卫实际补丁后申请 GUI/构建串行窗口；按现有规则取 GUI 锁。
2. seed 仅新隔离库；固定源码、二进制/监督器 hash，保存 marker 与身份清单。空环境从唯一 bundle launcher 启动；首日志必须在 Host 前给出检查通过的实际双路径。
3. 选中合成 Run，保存 AX/PNG：原未知结局与命令/目录/线索、解除说明、勾选与必填原因门控。取消一次不产生裁定；再明确勾选/填写合成说明并确认，保存用户确认文案与原执行未知事实。
4. 正常退出后不调用会自动重开的 UI 状态查询。用启动器管理的已知 PID/开始时间/可执行 hash 确认退出；随后从同一空环境入口重开，观察裁定持久化、无模型/命令重放。至少再次重开，验证幂等。
5. 收尾关闭已知应用 PID 后禁用新 marker；空环境模拟 UI 自动重开须 exit 64 且不进入 Host。释放 GUI 锁，保存本轮已知 PID 与无重放/无 signal 证据。任何异常路径/默认路径/不明进程立即停止，不继续查询退出应用，不自动修复真实数据。

本方案尚未启动原生构建或 UI；资源与守卫核对未完成前只交付代码及自动合成测试。
