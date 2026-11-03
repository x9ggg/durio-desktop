# Review-2 补充：跨卷端到端 CLI 准备

本材料是独立报告交付后，协调者新增跨卷证据的联合核查准备；`spec-review.md` 保持原样。协调者给出的 `cross-volume/summary.json` 记录两份独立 exFAT 镜像不同 VolumeUUID，但生产平台接缝对两卷根均得到 `inode=5, born_ns=0`。本 reviewer 读取该新增证据，并提供冻结生产流程 CLI；没有操作镜像或执行 CLI。

## 编译产物

Binary：`frozen/target/debug/volume_probe`（以本文件目录为根）。

用法：

```text
volume_probe PERSISTENT_APP_DATA SYNTHETIC_HOME MOUNT_PATH
```

三个路径必须绝对；合成 HOME 和挂载点必须已存在，APP_DATA 可首次创建。协调者两轮须传入相同三个参数：挂载 A 后执行一次，退出并卸载 A，挂载 B 到相同位置后再执行一次，分别保存 stdout/stderr 与退出码。CLI 不挂载、不卸载、不访问模型或密钥；仅生产 CoreStore 写入指定 APP_DATA，读取 HOME／挂载目录元数据。

每次调用顺序：生产 Platform 读取挂载根 identity → 生产 AppDataArea/CoreStore 启动 → `Workbench.current()` 和只读 `registrations()` → `Workbench.open()` 指定挂载根 → 再查询 current/list。JSON 含 `observedDirectoryIdentity`、`observedDevice`、`recordedBefore`、`currentBefore`、`opened`（含 reused）、`currentAfter` 和前后登记列表。第一次 current 为空；第二次的 currentBefore 在重新打开之前已能核对卷替换是否误认。退出前调用生产 `exit_cleanly()`。

成功标准与结论应以协调者实际两次输出为准：若卷 B 在重开前显示原 A 的 Workspace 为 Available，重开 reused=true 且同 Workspace／Project，即构成同路径不同卷的端到端误继承。编译成功本身不证明此行为。

## 身份与限制

22 份固定生产源码仍与 `065b043b37c7e63af068e06289a5b0e5f1f55d1c` 字节相同，没有改产品逻辑；新增文件仅为 `reviewprobe/src/volume_probe.rs` 与该 probe package 的 bin 声明。未重跑全套检查。

首次 build 因新 harness 缺少 `use durio_platform::Platform`，产生 E0599，原 stdout/stderr 保留在 `volume-cli-build.*`，不算产品失败。仅补 trait import 后第二次 build exit 0，见 `volume-cli-build-2.*`；源码与二进制摘要在 `volume-cli-audit.json`。

本 reviewer 到此只准备和编译 CLI；没有实际启动 persistent AppDataArea、没有挂载／卸载／修改任何镜像。原独立 Spec 结论不因这一步自动增加已证缺陷；联合核查结果由协调者继续记录。
