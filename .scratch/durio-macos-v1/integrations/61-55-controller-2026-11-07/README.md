# 61 修复、55 controller v2 与 61 pending-map 本地整合

2026-11-07。已按指定顺序在 `codex/p1-remaining` 本地整合，产品与归档核对通过；61 保持 open，最终技术关闭与维护入口计数交 root。此记录不构成 P1、Tier A 或真实模型验收。

## 精确身份与顺序

INT 起点为 clean `49ef6d51b8747cd5f474fe06a66cb97a6af64c74`，工作树为 `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`。

| 顺序 | 来源                                  | 产品／归档身份                                                                                   | 实际整合结果                                            |
| ---- | ------------------------------------- | ------------------------------------------------------------------------------------------------ | ------------------------------------------------------- |
| 1    | `codex/p1-fix-61-gate-recording`      | 产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`；归档 `2ab9177484ccfd9eef1eac75130bb06310473f42` | 来源已是 INT 后代，正常 FF 至归档提交；保留两个原提交   |
| 2    | `codex/p1-55-remaining-measurement`   | `1927b9d409334eea1315411401b172ce4e8f8b16`                                                       | 普通合并提交 `1d6a9e513f596bb62336622a0304db3dd938c0f5` |
| 3    | `codex/p1-61-remaining-prep-20261107` | `10c21c4b7d388fb1c5117ae15af5a7a5da449641`                                                       | 普通合并提交 `e85dd0511939f2ba90940699e1cb9885b7811896` |

三个来源工作树的 branch／tip／clean 在整合前后均一致；没有改写、amend、cherry-pick 或清理来源历史。55 与 pending-map 使用 `git merge --no-ff --no-commit` 后普通 `git commit`，实际调用现有 `.githooks/pre-commit`；没有绕过 hook。

## 产品与归档核对

[preflight.json](preflight.json)、[逐路径清单](incoming-inventory.json)及三个 `*-name-status.tsv` 保存精确来源、路径、Git blob、SHA-256 与字节数。61 引入 699 项（7 产品文件、2 维护文档、690 新归档），55 只新增 60 项归档，pending-map 只新增 9 项归档／60,527 B。

768 项来源工作字节逐 blob 核对，通过后再核对实际 INT 字节；61 `archive-inventory-2.json` 声明的 689 份／347,190,352 B 原件全部逐 SHA 与长度吻合。其自身排除规则与原始 inventory 字节保留。旧 receipt 的 HEAD／source／binary、首次空间 exit125、第一 CLI INVALID 和 raw `.diff`／stderr 原样保留；没有将 receipt 身份改写成 INT。

`merge-tree` 事先生成的三阶段树分别为 `06aa05c482508b3f36a689a9ccd9b673b4c5a138`、`b91da9b28a8c4ca221161c26b8cb8fa3e81daedd`、`bb67e2f4c01dec0656c15a185e7870dfbecb65cd`。实际各阶段树全部精确一致，无冲突或人工产品编辑。[tree-verification.json](tree-verification.json) 证明最终变更恰为 768 项的并集，28,036 项受保护旧条目不变；全部非 `.scratch/` 条目与产品提交 `01b4ce0d` 完全相同。

47、76、P1 既有 18 行及票 55 元数据的原 blob 未变。仅导入 61 原候选提交内已有的责任票／SYNC 更新，merger 未关闭责任票或修改总览计数。55 的 source／fixture／runtime 未运行或改绑，`binding.pre-commit.json` 仍为 `runtime_authorized=false`、`sole_rust_lease=null`；实际运行身份由 root 后续独立封定。pending-map 保持 pending／未 seal，未把静态定位当作 baseline／K／S 或编译结论。

## 检查与适用范围

复用 [61 正常产品 hook/full 审计](../../deliveries/61-pi-coding-tools/gate-record-failure-20261107/fix/normal-code-full-audit-1.json)和 [Node spec reporter 补充](../../deliveries/61-pi-coding-tools/gate-record-failure-20261107/fix/normal-node-summary-1.json)：普通产品提交唯一一次 `pnpm check` PASS，Rust 931 PASS／0 FAIL／25 ignored；Node desktop 367、Gateway 48、工具夹具 125，均无失败或跳过。产品提交树／七文件 SHA 与整合树匹配；raw stdout／stderr SHA 及原 292 份产品输入、22,004 runtime 文件／609 links／3 metadata 稳定性审计身份保留。本 merger 未重新读取当前 runtime 树或共享 target，也不把旧运行时审计描述成新 INT 执行。

[merge55.json](merge55.json)与 [merge61map.json](merge61map.json) 保存两次普通提交的实际 hook：归档 Markdown 各 2 份 excluded、零 failed，`SKIP / no maintained content to check`，未触发 `pnpm check`。整合 README 也属于归档；项目自动文档入口与最终普通归档提交 hook 应依真实选择返回 SKIP，不能声称维护文档已检查。完整 raw 与最终提交身份保存在本轮外部目录 `/private/tmp/durio-merge61-55-0i4rmpb5`，避免自指提交身份。

[首次显式格式化结果](docs-format.json) 为 exit1：`integrations/` 不在 maintained Markdown 范围，入口拒绝零选中；不是格式断言或 hook 失败。该次 `pnpm` 还自动进行了依赖校验并报告 Already up to date／189ms，未产生跟踪文件差异。原输出保留，后续用现有 pinned Node 直接运行项目自动文档入口，避免重复包管理准备。只有本轮新写的整合 README 可按 Prettier API 明确格式化；历史归档和 raw 继续保持原字节。

[依赖后验记录](dependency-post-pnpm-audit.json) 单列该次自动准备的实际影响与边界：INT 根／desktop／Gateway 的 `node_modules` 当前为本树实体目录，protocol 下不存在该目录；607 条模块 symlink 当前均解析在 INT 内，未发现指向 main、其他工作树或外部的链接。根 `.modules.yaml`、`.pnpm-workspace-state-v1.json` 与 `.pnpm/lock.yaml` 的 mtime 均落在该命令窗口，记录保留其当前哈希和时间。没有执行前 runtime／metadata 清单，不能凭 Git clean 证明 ignored 依赖原字节未变，也未核定 regular package 文件此前是否与别树共享 hardlink。后验只读，没有补跑安装／修复；后续 pnpm／普通 hook 使用 `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`。

产品七文件及两份导入维护文档的 `git diff --check` 通过。原始证据 `.diff` 与 stderr 不做空白重写；来源首次 blanket whitespace preflight 的拒绝保留，不能改称 hook 失败。本轮没有 Cargo／full／native／fixture 执行，未需要新增产品运行验证；Git 中的产品／配置／锁文件输入未改变，当前 ignored 依赖不在本次运行通过声明内。

57 既有共享 helper 仍为同一 site，本次 gate 是第 3 个 scope，site 增量 0；旧 r29 caller retired，不计原位点新 K。原 62 点当前口径留给 root 维护：32 原位点 K、3 retired、21 Fx（61 十九＋55 二）、probe 1、既有 4 compile INVALID 和 m11 历史 timeout；pending-map 不新增测量结论。

## 保留与交还

所有来源工作树、73 WIP、新 probe 工作树、旧原件和运行现场均保留。未访问真实默认开发数据、真实 Provider、Keychain、凭证、系统信任、签名或 TCC；未 push、合主线或写 GitHub。最终 docs 提交后的 clean／完整 INT tip 和写权限归还由 merger 最终回报确认；root 继续 61 技术关闭、维护计数及后续实际测量调度。
