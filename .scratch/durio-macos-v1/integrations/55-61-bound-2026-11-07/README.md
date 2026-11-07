# 55 实测与 61 静态绑定归档整合（2026-11-07）

本轮只把两份来源归档串行合入 `codex/p1-remaining`，更新当前统计；产品与 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 相同。61 已关闭，73／74 partial/open，父 47／76 与原 18 行验收及用户接受权不变。

## 身份与合并

INT worktree：`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`。起点 `50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8`，tree `0cb82359ccd1546ec160a5ac49e9441bf54cd18f`，clean。

| 来源 | source HEAD | 新增归档 | 普通 merge commit | 实际及预测 tree |
| --- | --- | --- | --- | --- |
| 55 | `93ac6d4f1759ef224a35f06fdc9260ee0c443a18` | 172 | `fa48e11ca101ab6e69629c8dd312fbbc9935c96f` | `1bbf64da4d4cdfcf226c866892e752a33a23216b` |
| 61 | `f8eeb577abde43994b8e2d42521a35025f3aabd7` | 255 | `65a0e442ef594fe7a3aa66854acbb7277332b2c2` | `5fde3774a035c98085faf27bcd026665fd8e2b00` |

完整 source worktree、merge-base、incoming 路径、Git blob、实体 SHA／mode、旧保护项与首个无冲突预测保存在 [preflight](preflight.json)；第二个预测在 [merge61-prediction](merge61-prediction.json)。两次 `git merge --no-commit` 后核对暂存树与路径再普通 `git commit`，未 amend／rebase 或绕过 hook。实际树核对见 [55](merge55-verification.json)／[61](merge61-verification.json)。来源全部原件与既有票据、历史归档保留。

[55 merge](merge55.json)、[55 commit](commit55.json)、[61 merge](merge61.json)、[61 commit](commit61.json)及相邻 stdout／stderr 保留原始退出和输出哈希。两个普通归档 hook 都是 `SKIP/exit 0`，分别 excluded 3／8 份 Markdown；这不是维护文档或产品测试 PASS。首次归档助手假设 hook JSON 在 stdout，提交成功后才触发解析断言；原输出显示 hook 在 stderr。已按双通道读取核对，没有重跑提交或 hook。

## 55：两个有限 scope 的实际 K

来源 worktree：`/Users/nineofour/.codex/worktrees/durio-p1-55-remaining-measurement/Durio-desktop`。入口为 [actual measurement](../../deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/actual-measurement-20261107/README.md)／[result](../../deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/actual-measurement-20261107/result.json)。a66／a79 各有 PASS→精确业务断言失败→PASS、项目 compare KILLED 与正常资源证据；六次 exact 的 signals_sent 均为 0。home/probe 仍未测。

scope 产品 pin 仍是 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，actual receipt HEAD 仍是 `1927b9d409334eea1315411401b172ce4e8f8b16`。协调者已独立回读六 receipt／十八 raw／三十六保存 artifact、两个实际 panic、绑定及授权原件、两个 compare，并核对最终 61 产品的有限适用性。原报告按字节复制为 [55-root-review](55-root-review.json)，SHA256 `5c3079a6d6346d039fe4fd6869dad6aa089644d2c179d0ea72b24af895700026`；[来源静态 impact 原件](../../deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/actual-measurement-20261107/61-narrow-binding-context/impact.json)保持。该结论只沿用两个 scope，不是整个 `01b4ce0d` 树的测量或新 full／native 接受。

bound4 首次缺 SendSeam import 的 COMPILE_ERROR／INVALID 和最初 artifact 名称假设失败全部保留；bound5 仅补 fixture import，无产品变化。来源 `.metrics/measurement55/execution-20261107-{1,2}` 的 ignored 私有二进制和依赖不复制进 Git，也不清理；本 merger 没有读取当前共享 target 或重跑测量／资源审计。

## 61：静态绑定，未执行

来源 worktree：`/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop`。入口 [checkpoint](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/CHECKPOINT-01b4ce0d-20261107.md) 指向 [controller-2](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/bound-extension-01b4ce0d-controller-2/README.md)：产品 `01b4ce0d`，19 active／11 精确 FQN／49 plans。

本包保留 source-only 的静态准备、未执行与 default-deny 边界，runtime=false、Cargo／rustc null；pre-commit binding 的 worker_head 待激活约束不改写为 INT 合并 HEAD。固定语义 scope、动态 lease 原字节快照／SHA 审计及实际工具／源／环境／receipt HEAD 激活要求原样保留；不把静态 K 标签当作实测。没有 Rust／fixture／target 或 controller 执行；后续由 root 调度独占窗口。旧 339 源／49 plans、017b／751 包、F2 真实 RED 与首 guard INVALID 保持原字节。

## 当前口径与验证边界

原 62 点：34 个原位点有效 K（原 32＋55 两点）、3 retired、19 Fx（61）、home/probe 1、4 旧 compile INVALID、m11 历史 timeout。共享 helper 仍同 1 site／3 scopes，位点增量 0。只更新主题 README 的当前三行、SYNC 当前活动与本轮追加段落；[maintenance-scope](maintenance-scope.json)保存历史内容保护摘要。

产品源码、配置及锁文件输入不变，复用适用的 [61 产品普通 hook/full 与整合证据](../61-55-controller-2026-11-07/README.md)。本轮不运行 Cargo／full／native，不把旧检查写成本次运行。前轮 pnpm 自动依赖准备及 ignored metadata 证明边界仍见该原记录；没有再次安装、修复或审计当前依赖树，不声称 ignored 依赖整体稳定。所有普通 hook 均带 `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`；维护文档检查直接使用现有 pinned Node 与 `scripts/agent-checks/documents.mjs`。

归档目录由项目文档规则 excluded。原始 `.diff` 上下文、trailing whitespace 与历史错误原件保持，空白检查仅限本轮修改的两份维护 Markdown 和新写整合 README。没有 main／48／49 工作树写入、push／GitHub、签名、真实 Provider／Keychain／default.dev 或 TCC 操作。最终来源原件／clean／产品／历史核对和维护文档检查另存本目录；最终 HEAD 由交接回报给出。

## 本轮检查结果

[维护文档入口](documents-check.json) 为 PASS：实际 checked 仅主题 README／SYNC 两份，整合 README 为 excluded；[首次定向格式化](documents-format.json)只处理这两份维护文档。不是归档 Markdown 格式检查通过声明。

[提交前原件核对](pre-maintenance-verification.json)确认 427 份 incoming 的 Git blob／mode、实体 SHA／mode 与两份 clean 来源相同；旧票据和地图共 76 份未改，README／SYNC 历史保护见 [history-protection](history-protection.json)。从起点到两个合并提交恰为 427 份新增归档，非 `.scratch` 树与产品 pin 相同。

[实体权限记录](incoming-posix-permissions.json)单列 30 份 receipt/raw 类文件：Git 只记录非可执行的 `100644`，普通 checkout 的 `0644` 已在 INT 副本同步为来源 `0600`；内容和 Git mode 未变。初次完整 POSIX mode 断言所见差异保留，不冒称 Git 能存储全部 POSIX 权限。

维护提交 `7e446b4965fb054dfe912a1d5e2a9b5ac3f104a3` 的[普通 hook 原件](commit-current-state.json)与 stdout／stderr 已保存；[回读](maintenance-commit-verification.json)为 PASS，checked 仅 README／SYNC 两份、checks 为 documents only。整合 README 仍为 excluded。[限定空白检查](whitespace-scoped.json) exit 0，仅涉及本轮两份维护文档和新整合 README，没有改写 raw／旧归档。最后一次收据提交仅归档这些输出及本段；最终 HEAD／clean／来源核对在交接回报与外部最终回执中给出。
