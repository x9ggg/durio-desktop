# 73：关窗继续与协调退出整合（2026-11-07）

[票 73](../../issues/73-window-and-quit.md)在 `codex/p1-remaining` 本地技术关闭。协调者按五条验收、73-A、实际检查与披露限制核对，fresh merger 负责固定来源、快进和记录。关闭解除 74 的 Host 切片前置；[74](../../issues/74-tier-a-development-build.md)仍 partial/open，Tier A 与 [76 阶段验收](../../issues/76-p1-stage-acceptance.md)需具体候选和当次授权。47／76 的接受和关闭交用户，父规格及既有 18 行定义原样保留。整体 P1 仍待独立 Standards／Spec 评审。

## Git 和实体核对

- INT `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop` 原 HEAD `f7f7e4b47ab02a9586ac233d63ca255dc315b0e5`，tree `5d2e382eb36c359df9007a0ba1589a894109217b`，状态干净。产品 `28ef9f08f80ad2ad3bbdf7125cf1ffc779639841`，tree `49373936517cbd0a1c4d5bd866dde47907cc1fea`；来源普通合并 `958839a2d942c583b11b0305797920ec05ddb487` 的双亲是产品与原 INT，产品到合并仅六个协调档案路径变化。
- 来源 `/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop`、`codex/p1-73-window-quit` 的最终归档 `7dfd0a07cd7c141468e624babb418bc1c058b5ee` 新增或更新 5,130 路径（189,651,814 字节），其中维护文档只有票 73。原 INT 是该来源的祖先，正常 `git merge --ff-only --no-stat` 后 INT 实际 HEAD 即 `7dfd0a07cd7c141468e624babb418bc1c058b5ee`、tree `faeb9686915a6f4af004a1e02164dcfde173f040`，两树干净。Git 原始 [stdout](fast-forward.stdout.txt)／[stderr](fast-forward.stderr.txt)及[快进后回读](fast-forward-audit.json)。
- [完整清单](incoming-manifest.json)从原 INT 比至最终来源：5,193 路径、191,344,611 字节，5,160 增、33 改，含 63 产品／测试路径。逐项比较 Git tree、索引的 blob／mode 和实体 SHA-256。Git mode 为 5,189 个 `100644`、4 个 `100755`；以 `umask 077` 保护新 checkout，只将来源本为 `0644` 的 3,421 路径恢复其模式，保留 1,768 个 `0600`、4 个 `0700`，最终逐路径权限与来源一致。[预检](preflight.json)保存完整 commit 范围、清单哈希、首次检查和规格对象。
- [本地保留索引](../../deliveries/73-window-and-quit/LOCAL-EVIDENCE.json)中 3,663 项均在实际来源树回读（3,967,967,711 逻辑字节）。3,660 个普通文件逐项核对 SHA-256；三个 TypeScript 依赖链接核对原文字节及目标可解析，记录链接文字 SHA。原 worker、profile 和重复历史快照留在来源，INT 仅带索引和可审阅档案。q2、q3 的原生可执行文件仍在原受控包内，读取实际 SHA 与执行回执匹配；q3 原始 profile SHA 也匹配。[原件核对](source-local-evidence-audit.json) · [保留包与 Node 数量回读](native-retention-and-node-counts.json)。来源的 sparse 去重排除规则、原始 target／私有 runtime、包、worker 和 profile 均保持。

## 可复用检查与验收口径

[产品普通提交第 2 次](../../deliveries/73-window-and-quit/checks/normal-hook-2/commit.result.json)实际 exit 0，`stagedSourceUnchanged: true`，其 63 份暂存输入 SHA／大小与来源匹配。从产品提交到快进后的 INT 无产品、测试、配置或依赖字节变化。本轮复用已通过的协议同步、格式、文档、类型、Clippy、Desktop 402、Gateway 48、夹具 125 及 Rust 982 通过／0 失败／25 ignored。原 [stdout](../../deliveries/73-window-and-quit/checks/normal-hook-2/commit.stdout.txt) SHA 为 `f72607c7e46903e44361ae72eafc7bf7d2d3ccdf144663849bc37f6eb7fba350`，[stderr](../../deliveries/73-window-and-quit/checks/normal-hook-2/commit.stderr.txt) SHA 为 `17d232aa3cead99f8d21285e0eda9aa96636ddf26786d2a56261e4618cbb6093`。[首 hook](../../deliveries/73-window-and-quit/checks/normal-hook-1/commit.result.json) exit 1，原三条测试 Clippy 诊断保留，后续只作等价测试写法修复。未将 51／55／57／61 合流前的旧 HEAD、静态准备或局部实测追认为当前运行，输入范围和首失败详见[实施日志](../../deliveries/73-window-and-quit/LOG.md)及各次合流记录；历史 `SOURCE_CHANGED` 等判定保留。

[来源归档普通 hook 回执](source-docs-hook/result.json)是 documents only、exit 0；复制 [stdout](source-docs-hook/commit.stdout.txt)／[stderr](source-docs-hook/commit.stderr.txt)原字节和两份 [INVALID 1](source-docs-hook/postcheck-invalid-1.json)／[INVALID 2](source-docs-hook/postcheck-invalid-2.json) 后验记录。两次失败来自归档后验包装器，实际 Git 提交及 hook 已通过。归档含有意保留的尾空白与部分失败 JSON；来源全量 whitespace 诊断仍在实施树的 `target/durio73-docs-commit-1`。本轮只对产品和维护文档做定向 whitespace 检查，原件不格式化。准备整合报告时首次误拼来源回执的上层目录，复制在维护文档写入前停止；用实际绝对来源路径补齐，已经复制的核对文件与临时原件逐字验证，未重跑产品或原生。

[五项验收映射](../../deliveries/73-window-and-quit/RESULT.md)及[质量报告](../../deliveries/73-window-and-quit/QUALITY.md)是本票技术证据。q2 各自核对脏缓冲与菜单／快捷键、活 Run 与后台服务关窗续存及显式二次强退、历史恢复零重放。q3 未配置模型，通过实际 File 关闭及 Finder 打开确切 bundle，观察原 App 与 Gateway 身份不变、同一脏 Monaco 视图恢复，具 [AX 摘录](../../deliveries/73-window-and-quit/metrics-native-1/observed-1/cua-ax-excerpts.json)和[真实回调计数](../../deliveries/73-window-and-quit/metrics-native-1/observed-1/actual-callback-hits.json)。各轮独立使用。Dock 重开、Dock Quit 与图标表现未观察；[独立窄审](../../deliveries/p1-coordinator/review-73-reopen-scope-20261107/REVIEW.md)未将物理 Dock 点按定为单独门槛，也不替代整体评审。隔离原生证据不外推 Tier A、真实 Provider、签名、Keychain、TCC 或默认开发数据。

Host LLVM 143 项、q3 原生实际回调与 gen-ts 真实生成器计数按各自输入使用，原生只映射字节一致的产品行。221 个新增或修改的 Rust 函数 CRAP 均低于 10，最大 9.1；24 个基线同字节高值保留，全文件 Crapper 原命令 exit 2。Dryer 0.8 只报原有薄包装。TypeScript／Rust 各 1 个实际 CLI 有效 K，含 baseline／restore；不是穷举。首轮 Rust `--nocapture` 比较 INVALID、Gateway 插桩范围 INCOMPLETE 及其他原失败保留，见质量报告。

## 收尾记录

本轮执行只读核对、一次普通快进和文档维护。维护提交及后验的实际 HEAD／tree、[普通文档 hook 原始回执](int-docs-hook/result.json)另行固定；其后档案提交只保存该回执。按 [release 22](../../deliveries/73-window-and-quit/checks/rust-release-20261107-22.json)原值保留无任务、1 条 target 句柄计数，后续以 fresh 预检为准。没有启动 Cargo、full、夹具、App、GUI、Provider、Keychain、签名或 TCC 操作，没有推送、合并主线或写 GitHub。
