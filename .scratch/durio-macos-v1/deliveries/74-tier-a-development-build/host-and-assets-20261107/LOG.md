# 74 Host 与资源校验实施记录

## 2026-11-07

- 从干净的集成 `7a2c356f1ef1382a201eff5e4537f530e116573c`、tree `1eb3ca13ef3c715a1f52878bf8dfab4fef7b2b06` 创建稀疏工作树 `codex/p1-74-host-and-assets`。仅物化相关产品、领域／检查约定、责任票与本票只读准备。保留 INT 和其他工作树。锁一致的 pnpm 依赖与固定 Node/Codex 通过直接 APFS `clonefile` 建立私有副本，固定锁校验 Node v26.13.0、Codex 及字体通过。没有普通文件复制回退，也没有复制 Rust target。
- 用真实 Gateway ESM、固定运行时和 Vite 形态 HTML 经同一个 staging CLI 复现 [3 项业务 RED](assets-red/stdout.txt)。旧实现分别接受缺主模块的 staging、同步删除清单条目的 verification、替换 Node 且同步改摘要的 verification。`status` 在 zsh 是只读，外层证据后打印命令失败，运行器已先写入有效 RED 收据。首个 GREEN 前 TypeScript 检查曾拒绝未收窄的 RegExp 捕获，修复后通过。[首轮 GREEN](assets-green/receipt.json)
- 为前端索引按 Vite 的生成入口标签核对主模块、样式表和 modulepreload 的本地路径。阶段校验与候选复核用同一个函数，静态布局清单和实际复制从一份 runtime lock 映射得出。候选自述摘要先经逐文件核对，再与仓库固定摘要逐个核对，另核对可执行模式和来源记录。现行固定摘要仅适用于签名前 staging。固定 Node 也完成本树真实 [Vite 产物构建](raw/vite-build.stdout.txt)，其时的 HTML 摘要已记录。
- 初版全 Tier A Node [28 项及覆盖](assets-coverage-green/receipt.json)通过，Crapper 最高 9.0，Dryer 无 ≥0.8 候选。三 worker Mutator 各自保留整批 staging 候选至 after hook，临时产物合计数 GiB，触发共享卷低空间及 51 coverage ENOSPC。收到协调者告知后暂停自有协调 PID `8648` 新派发，让已运行 worker 走 finally，确认三个 `/private/tmp/durio-stage-*` 目录消失且无直接子进程后只终止该协调器（143）。恢复时剩余 4,533,792 KiB，可用窗口交还协调者。保留 baseline 和 20 份变异原件。含 ENOSPC 或语法错误的记录、未派发位点均不计为 K。随后将 fixture 改为逐例回收候选，后续每轮只运行一个 worker、fresh 检查空间，并与 Rust/full 共用密集窗口。
- 启动诊断 UI 经现有 `viewStartup` [业务 RED](startup-view-red/stdout.txt) 显示，收到隔离、Gateway 和工具链失败，仍只显示核心库就绪。改为五步有序诊断，保留数据区的版本、快照、异常退出和事务迁移详情。降级时保留工作台，核心库失败才隐藏。首次握手的失败文案复用 Gateway 状态解释。[首轮前端 GREEN](startup-view-green/receipt.json)与桌面 TypeScript 检查通过。Rust 协议定义与临时同步的 TS 声明在独占窗口用生成器核对。
- 已准备经真实 Gateway 进程的两条 74-A 回归、隔离探针先于 Gateway 拉起的交错回归，以及真实工具链登记再失效的 Host 回归。当前 Rust 生产行为尚未动这几处，等待协调者指定 RED 窗口。只读核对了固定 Tauri CLI 的 `--no-sign`，编译期目录覆盖、非持久 WKWebView 和后续候选清单见 [APP-BUNDLE](APP-BUNDLE.md)。未构建或启动 `.app`，没有查询签名身份、凭证、默认数据或 TCC。

## 2026-11-08 接续

- 原 `7a2c356f` 工作树已留下 [Host 6 项 RED](host-red/receipt.json) 与 [12 项 GREEN](host-green/receipt.json)，以及 [提前转交路径的前端 RED](forwarded-folder-red/receipt.json)。原日志与收据按各自时点保留。
- 快进前在 `/private/tmp/durio74-resume.01Mlpo` 保存 tracked 二进制补丁、未跟踪文件原件和逐文件摘要。普通快进到 `5dd165f25845ebce0b5655cfc04203e685e98bb6` 后 Git 报告已应用 autostash，未跟踪原件摘要逐项一致。操作前没有单独采集共享 stash 指针。事后 reflog 中原 51／73 stash `1619bd59af1013ef57afbc2a169db11c7aff61d2` 仍在，74 工作树已无 `MERGE_AUTOSTASH`。新集成的 `await_editor_writes` 与 74 启动命令同时存在。
- [提前转交路径 GREEN](forwarded-folder-green/receipt.json) 通过。增加系统目录面板尚未结束时的转交排队用例。主窗口在数据区加锁后创建，接收队列在 Tauri setup 之前登记，覆盖 macOS 冷启动早到的打开路径。加入进程级锁与真实本机 Unix socket 的回归。
- 诊断导出经系统保存面板选择目标，写入带首尾元数据的 JSON Lines。三天过滤、总量 20 MiB、按时间保留完整的近期记录、旧结构化凭证字段二次脱敏和目标冲突保持原文件均有对应回归。日志持久化沿用宿主的已知秘密集合，panic 日志只记源位置。启动中 Gateway 未确认收束时停在本次尝试并呈现原因。
- 本机实际版本 `27.3`、arm64；此前历史回执的环境文字保持原样。接续已完成桌面与 Tier A TypeScript、Plist、维护 Markdown 和差异检查。51／63 原生长 IPC 复核只准备 [绑定和构建条件](APP-BUNDLE.md#5163-原生长-ipc-复核的构建条件)。
- 固定共享构建窗口后通过本树独有 `RUSTC_WORKSPACE_WRAPPER` 生成协议并重编监督器。第一次定向编译在退出日志调用处报 E0308，修正后 [7 项通过](host-resume-green-2/receipt.json)。首个编译收据与实际成功编译的普通平台库均保留。
- 保留唯一重叠 `run_manager.rs` 的原字节和单行 scoped patch，快进至 66 来源 `63cd55a` 后重放。正常产品 hook 首轮因 enum 布局与单字符拼接两项 Clippy 失败，修复后全量通过并提交 `6196eec0`。27 个 staged 产品文件的提交与实体摘要一致。最新 INT `1e862b6` 相对本次组合来源只有维护档案差异。
- 已绑定实际宿主测试二进制、监督器、各自链接的平台库和原始输出。只读归档解析两次失败及最终修订保留。2026-11-07T18:23:31Z 释放窗口，目标句柄和编译／监督器进程均为空。详见[结果](RESULT.md)。

## 2026-11-08 启动阻断诊断补齐

- 在原有诊断窗与导出入口中补齐单实例核对失败。改用非持久 WebView，明确区分持锁日志和无锁内存诊断。真实数据路径错误、Unix socket 拒绝、原实例保持和导出边界的定向检查 5 项通过。
- 合入 62 产品及其精确档案来源。新行为通过普通产品 hook 后，静态扫描发现窗口初始化使 `setup` 的 CC 到 12。抽出共用窗口创建与原生退出接线，`setup` 和 `setup_window` 的 CC 各为 6。改后的必需 hook 单独绑定，LLVM 只插桩 Desktop 测试二进制。
- 最终产品 `bf9015da` 的普通门槛通过，结果、源码摘要、实际链接、旧与当前二进制及 Unit 覆盖均归档。2026-11-07T18:49:12Z 释放窗口。原生回调待最后候选的无凭证壳同次覆盖。详见[后续结果](blocked-startup-20261108/RESULT.md)。
