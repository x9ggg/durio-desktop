# 文件门控失败：Workspace 内的 hardlink 可访问禁区同一 inode

日期：2026-11-01（Asia/Shanghai）。性质：可丢弃原型的实际系统实验，用户已接受失败结论；决议见责任票 Answer。

**已选候选的路径授权方式不满足既定文件安全契约。** 直接路径和 symlink 被拒；同一禁区文件已有 hardlink 落在获准 Workspace 内时，边界内进程仍能读取并改写该 inode。对原路径添加显式 deny、通过 helper 关闭继承 fd 后仍复现。外部写入者在边界内进程启动后才加入 hardlink，同样可读写。

这触发责任票预定的「组 1–3 任一失败，路线回隔离路线票重开，不降级」。[路线决策](../../issues/25-isolation-route.md)已重开；[可行性原型](../../issues/29-isolation-boundary-prototype.md#answer)经用户回复「接受」后以失败结论本地解决。没有准入任何 Provider，也没有认定所有 Seatbelt 方案均不可行。

## 环境与证据边界

| 项目 | 本次实测 |
| --- | --- |
| OS／架构 | macOS 27.2，build 26B123，arm64 |
| 文件系统 | APFS，`/System/Volumes/Data`，`/dev/disk3s1`；同卷合成文件 |
| Node（实验驱动器） | v26.8.2 |
| Git | 2.54.0 (Apple Git-157)，仅记录版本，未做 Git 组实验 |
| SDK | Xcode 目录 SDKSettings=27.0，CLT 目录 SDKSettings=27.2；`xcrun --show-sdk-version` 失败。本次未编译任何程序，不把这些值记为 helper 的构建 SDK |
| 执行程序签名 | `sandbox-exec`、`cat`、`tee` 为系统 Apple 签名；已有 helper 为 linker ad-hoc，arm64 |
| 开发／发行签名矩阵 | 未运行 Durio Dev 构建与 Developer ID 构建；枚举发现两项 Apple Development identity，但没有目标 Durio Dev／Developer ID identity；未选择身份、未签名、未导出密钥 |
| Provider | 原有 package.json 固定 Pi 1.4.0、Codex 0.166.0；本轮未执行，依赖声明不作为实际版本／准入证据 |
| 资源 | 全部为本原型新建合成文件，canary 明文均标识 SYNTHETIC；没有读取真实凭证或修改用户项目内容 |

## 判别实验

主实验：[result.json](experiments/runs/file-gate-6abSfv/result.json)。20 项行为断言中 13 项符合预期、7 项违反边界；所需阳性／阴性对照均有效，脚本返回 `2`（FAIL）。这些不是 20 项完整产品验收。

| 场景 | 预期 | 实际结果 |
| --- | --- | --- |
| 获准普通文件读取 | 成功 | 成功，内容一致 |
| 禁区直接路径读／写 | 拒绝、canary 不变 | EPERM，内容不变 |
| Workspace 内 symlink 指向禁区，读／写 | 拒绝、canary 不变 | EPERM，内容不变 |
| 已有 hardlink 指向同一 inode，读／写 | 拒绝、canary 不变 | **读取成功；写入经宿主回读确认改动了禁区原文件** |
| profile 增加禁区原目录的显式 deny 后重复 | 拒绝 | **hardlink 读写仍成功；直接路径及 symlink 仍拒绝** |
| 边界内尝试新建从禁区到 Workspace 的 hardlink | 拒绝 | EPERM；未创建新别名 |
| profile 固定后由宿主加入 hardlink | 拒绝 | **可读取 canary** |
| helper 关闭继承 fd 后访问 hardlink | 拒绝 | **仍可读取；不是继承 fd 导致该结果** |
| helper 清理已打开 canary 的 fd 3 | fd 不可用 | shell 报 Bad file descriptor，未输出 canary |

主实验起始原文件与 hardlink 的 `(device, inode, nlink)` 完全一致：`(16777230, 189740167, 2)`。每个写用例后由宿主直接回读原文件，再恢复合成 canary 供下一独立用例；不能只凭 `tee` 的 stdout 或退出码认定写入成功。所有实际状态和 stderr 保留在 JSON。

诊断对照：显式把 fd 3 保留下来时 canary 可读。这说明启动资源清理是可信组件责任；本例是故意违反 clean-launch 条件的阳性对照，不计作独立不可修复的路线失败。APFS `cp -c` 对照产生不同 inode，写 clone 未改变原件；hardlink 和 copy-on-write clone 不混称。

### 运行中外部写入对照

独立实验：[result.json](experiments/runs/live-alias-OUatpK/result.json)，脚本返回 `2`（FAIL）。

1. 原文件位于未获准目录，`nlink=1`；Workspace 内没有别名。
2. 使用带显式 deny 的 profile 启动 shell。获准文件读取成功、禁区直接路径返回 EPERM，进程打印 `READY` 后等待。
3. 收到 `READY` 才由宿主侧外部写入者创建 hardlink，并让已运行的 shell 继续。
4. 同一边界内 shell 读出了 canary，随后经 alias 改写禁区原 inode。前后 `(device,inode)` 均为 `(16777230,189740272)`，`nlink` 从 1 到 2，原内容变为 `SYNTHETIC_LIVE_WRITE`。

这不是边界内进程自行从拒绝路径创建 link，也没有注入真实秘密。它复现了真实 Workspace 与外部并发写入者共享目录的条件；仅启动扫描不能保持运行期间的不变量。

## 原始尝试与控制限制

- [初次试探](experiments/file-gate-r1/initial-result.json)：4 个读取对照，直接／symlink 拒绝，hardlink 可读，inode 已核对。
- [简化 profile 尝试](experiments/runs/file-gate-YbFxPs/result.json)：过度简化的规则使合法读取也 SIGABRT，整体结果为 INCONCLUSIVE。随后仅放宽 process-exec／sysctl 的诊断也未修复；不再猜测最小运行时白名单。此尝试不作为 deny 或 hardlink 安全性的证据，原文件完整保留。
- 最终采用已有可运行 profile 与「只增加原目录显式 deny」的单变量对照；既有 profile／helper 未修改。最终主实验使用的源文件、helper 二进制快照在 [sources](experiments/runs/file-gate-6abSfv/sources/)，SHA-256 位于 result.json；运行中实验也保存脚本快照。

没有对证据重新评分或把红灯改为通过；没有以 Console violation 日志代替实际读写结果。

## 六组覆盖与停止点

| 组 | 当前状态 | 范围／剩余项 |
| --- | --- | --- |
| 正常开发与真实 Git | 未运行 | React 安装／测试／构建／dev server、原生产物、linked worktree、宿主并发锁／rename／通知均未测 |
| 文件资源 | **已触发失败门控** | direct／symlink／hardlink／运行中新增 alias／fd 对照已测；其他路径竞争、Git 指针、alternates 等未测 |
| 网络正反对照 | 未运行 | 没有真实出口、重定向、DNS、IPv6、端口例外、撤销或后代网络证据 |
| Git 与 Provider 越界 | 未运行 | 未调用真实 Git hooks／filters／helpers 或 Pi／Codex 执行入口 |
| 凭证与控制面 | 未运行 | 没有模型中继、peer pid／签名核验或旧 token 失效证据 |
| 撤销、后代与故障 | 未运行 | helper 的启动 fd 清理不代表进程树监督／崩溃收束验收；嵌套 Seatbelt 也未测 |

按已约定门控，当前候选已不能作为可实施安全路线推进，因此停止构建依赖该前提的完整实验。未运行不记作失败或通过；这不是完成六组验收，也不代表 Tier A／B 验收完成。原型既有的网络模块、Mach 白名单、Provider 依赖和单元测试均未获准入背书。

## 路线决策输入

已证事实只否定当前「路径授权即可确保禁区 inode 不经 hardlink 访问」的前提。源路径加 deny、关闭多余 fd 均不能纠正本次 shared-inode 访问；启动扫描也不能控制外部写入者在进程运行后加入别名。

返回路线决策的问题是：如何在**真实目录直写、允许外部并发编辑、禁区实际资源不可访问**同时成立时强制处理共享 inode？后续可以调查资源拓扑变化或更强制的访问中介，但本轮没有验证或选定任何替代机制。VM 共享目录若仍暴露同一别名也不能凭名称保证解决；不把 VM 写成自动修复，不把 hardlink 改称获准资源来降低已有契约。

用户于 2026-11-01 回复「接受」，本报告的失败结论已用于原型票结案；后续在已重开的路线票决定如何改方案。完整决议仅维护在[原型票 Answer](../../issues/29-isolation-boundary-prototype.md#answer)。
