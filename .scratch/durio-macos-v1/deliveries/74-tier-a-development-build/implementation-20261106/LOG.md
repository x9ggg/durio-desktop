# 74 实施日志

日期：2026-11-06。独立工作树 `codex/p1-74-tier-a`，从干净 `9a7e15f9` 正常 FF 至 `44e162b2`；不修改其他工作树。

- 阅读项目约定、implement-spec、ub-mode、tdd、74 与 47/40 现行范围、部署/签名决议及只读准备材料。先实施与 73 独立的资源切片；Host/main/生命周期在前置合入后继续。
- 以真实资源获取 CLI 为第一接缝：已有 fetch 脚本仅比较 `--version`，需在纯合成目录中证明同版本替换不能获得完整性通过。先补行为回归，再修改获取实现。
- 公开固定来源核对：Node 26.13.0 官方 SHASUMS256；Codex 0.166.0-darwin-arm64 官方 npm metadata；Geist 字体官方 GitHub tag。web 工具无法读取 Node/npm URL，改由 curl 读取相同第一方地址，不读取用户凭证或默认应用区。

本阶段只执行 Node/static 操作。未运行 Rust/full check/hook/native；未读取真实默认开发数据/cache、Keychain、证书或 TCC。后续这些操作按协调者窗口与具体候选授权执行。

## 独立资源实现与检查（继续于 2026-11-07）

- Runtime lock 同时固定官方归档来源/摘要与实际提取文件摘要。Node 官方 archive SHA-256 与 Codex npm SHA-512 均复算通过；只提取所需 Node binary/LICENSE 和 Codex vendor/metadata/许可，voice 不入 staging。Font 为官方固定 commit 的 Geist Mono 1.9.2，OFL 原文入库/入包。
- 首个 runtime CLI RED 为原脚本忽略 `--verify-only/--sidecars` 并返回成功；源码同时显示缓存仅核 `--version`。新 CLI 对同版本替换按真实字节拒绝，不执行该缓存文件。没有把旧脚本的成功说成对合成路径已完成校验。
- Gateway 原始 RED 是对现有源码真正 esbuild 后移出仓库执行，`piSdkProvider` 因 adapter package.json 缺失而 ENOENT；原始测试留在 `gateway-bundle-red.test.ts`。生产 builder 随包提供 package metadata，保持 Pi 的实际版本读取，并保留需要的 package-relative runtime assets。
- 生产 main.mjs 在隔离 HOME/空格路径下，经真实 Unix socket 完成握手及一次合成 Pi Turn：仅一次 Responses 请求、固定八个宿主工具、无用户配置落盘。不声称真实中继、模型或 Tier A 原生验收。
- staging 复用已观察 RED 的 hash 边界；新增 staging 的路径/布局/输入故障用例是在该新入口已有实现后补足，未另有每项行为的原始 RED，不用变异追认 TDD。首次 staging 用例通过但源码并发补许可导致 `SOURCE_CHANGED`，该轮不作通过依据；冻结后新收据通过。
- 真实 Crapper 最初未发现 `.metrics/lcov.info`，0% 不是实测覆盖；保存该报告后将同一 Node 原始 LCOV 放入工具支持的 `target/coverage/typescript/lcov.info`。首次有效度量指向 `validateInputs` 覆盖缺口；补关键输入失败路径后，冻结 v3 最大 CRAP 7.8，Dryer 首扫无 >=0.8 重复。
- Mutator 首轮 preserve-symlinks 导致 pnpm/esbuild baseline 解析失败，未执行 mutant；第二轮工具产生 52K/8S/9未覆盖候选标签，因工具把超时也计 K 且不保存逐次 TAP，未直接当作有效杀死。随后 driver 为每次 baseline/mutant调用项目 evidence API，保存实际源码、TAP 与 receipt，并将无效运行排除于 K。
- 严格 evidence 拒绝 Mutator symlink overlay 的首个快照，保留 `mutant-Sv1EVW` 的不完整记录；driver 改为仅将明确输入物化到隔离 worker。关键 hash predicate 变异已有有效 TEST_FAILED 与项目 compare KILLED，见 `quality/critical-hash-comparison.json`。初扫存活促成许可/截短 header/manifest/schema/路径覆盖、去掉组合 guard 冗余，以及删除成功 rename 后多余的 finally 清理；失败分支仍保留清理。
- Node-only TypeScript、真实前端生产 build、Info.plist/entitlements lint 已通过。Vite 的大 chunk 提示保留为构建提示，不扩成性能门槛。未读取真实默认开发数据/cache、Keychain、证书或 TCC；未运行 Rust/full check/hook/native。后续这些操作仍等协调窗口与具体候选授权。

## 补足下载/安装/清理（2026-11-07）

- 协调者要求原11未覆盖点不得仅披露。增加仅库级固定catalog/下载transport接缝，生产CLI保持唯一官方HTTPS策略；用独立本机HTTP子进程及真实curl/tar，不创建证书。
- 真实权限故障使旧finally以ENOTEMPTY覆盖HTTP500；`checks/download-cleanup-red/`保留有效失败，统一临时资源清理保留首个错误/cause、残留路径及清理错误后GREEN。
- 补安装成功/缓存修复与离线、HTTP500、截断、归档/提取文件摘要错误、tar失效、许可下载/rename、替换失败与权限修复、单独清理失败不写完成provenance；Gateway真实失败编译清除半成品；staging原子发布的非空目标竞态/权限失败保留他人目标与首错。
- 18项行为通过。真实Mutator相关scope共67点，逐次源码/TAP/receipt与项目compare核对：62有效K，5 esbuild终止的INVALID_BUILD，0未覆盖/存活/timeout。旧55K/5invalid/11未覆盖保留为前轮，不追认。
- 正常FF至51整合a8b290b3，26个本任务产品输入字节不变；再FF纯文档/TLS授权9f024e59，没有因纯文档重跑产品。受影响前端重建后发现系统Node为26.8.2，此前pnpm前端构建未显式前置固定Node；现纠正为26.13.0并保存新的实际构建收据。Node行为/度量一直由固定Node执行。
- 接收协调者独占Rust窗口，incremental0/jobs2/threads4。正常纯编译监督器通过，Cargo明确从本树重编protocol与supervisor，实际包URI/profile/features与SHA已绑定；未复制target、未启动二进制或.app、未执行签名/真实区访问。后续按unsigned staging→唯一正常commit hook推进。

- 固定Node前端纠正重建PASS；真实监督器SHA `352bd2896697118259a2d04df25b20a4544927b5fba98e651d394cc662261875` 已复制到独立资源输入并完成300文件unsigned staging/精确校验。原路径Cargo artifact包URI/profile/features与新资源SHA一并保存。
- 正常hook前确认ps无Rust、shared target lsof空。四个本地包的cargo-clean dry-run实际列出其所有变体/历史incremental（5.6GiB）；仅保留25个历史本地可执行文件（约509MB，APFS clone）及fingerprint原件清单后精准失效，不复制全target或清外部依赖，不靠touch使mtime“看起来新”。首次preflight生成计划尚未完成即调用发生ENOENT、未启动Cargo，已单独记录，不作产品失败/通过依据。

## 输出父目录 alias 回归（2026-11-07）

- 协调者静态复核发现词法 output overlap 校验会漏过指向 frontend/Gateway 的既有父目录 symlink，导致 staging 实际进入输入树并复制混入的临时内容；filesIn 是一次列表，未声称已观察无限递归。正常 hook 尚未开始，主动释放 Rust 窗口后仅做 Node 修复。
- 先以自有临时 frontend/Gateway root 设只读，有限 RED 在旧实现的 mkdtemp 得到 EACCES，未进入复制；断言要求复制前明确拒绝 overlap。原收据 `checks/output-alias-red/` 保留。
- 最小修复将已存在祖先 realpath 与未存在后缀组合，再比较物理 output 与输入。`checks/output-alias-green/` 和 `output-alias-coverage/` 的 8 项 staging 用例通过，两路径函数实测100%覆盖、CRAP4/2；Node typecheck通过，实际 Dryer 无>=0.8重复。
- 实际 Mutator 只选两路径函数5个点；全部保存源码/TAP/收据，项目 compare 均KILLED，无timeout/INVALID；`quality/mutation-alias-review.json`。其余12个stage函数体及另外3源码字节与前轮完全相同，`scope-applicability-alias.json`明确复用范围；不重跑无变化全扫描。
- 五项比较已完成后归档 helper 曾误读 aggregate `.metrics/mutate.edn` 而ENOENT；实际工具为per-namespace目录。仅更正归档路径、保存实际stage.edn与该辅助失败记录，不重跑/改写既有比较，也不将辅助错误当作产品失败或变异K。
- `checks/unsigned-resource-verify-after-alias/`重新校验原300文件unsigned候选通过；validator修复不改变该安全输出目录的资源字节。正常FF合入纯文档集成a6b1f45d，保留全部本任务WIP。Rust/full/hook继续等待协调者窗口。

## 正常提交hook与窗口归还（2026-11-07）

- 收到独占Rust窗口后，新ps/target lsof为空。当前73 WIP缓存的四本地包dry-run仅141文件/384.7MiB；保留3个历史本地可执行及fingerprint原件（79.4MB，APFS clone）后仅精准clean这些包所有变体，未清外部依赖或复制全target。
- 正常 `git commit -F commit-message.txt` 调用已安装 `.githooks/pre-commit`，固定Node26.13.0、incremental0/jobs2/threads4；唯一一次完整 `pnpm check` 实际exit0。产品提交 `4ff3d2069bae71c152271e16b140470921653282`。源码未另外跑手工full。
- 实际前端353/353、Gateway48/48、Node fixtures125/125通过；Rust desktop791通过+21ignored、platform89通过+4ignored、protocol5通过、supervisor38通过，全部0失败。协调者更正原“791项”是PASS数，实际desktop运行812；没有为该口径重复clean或full。
- Cargo原始编译行明确为本树platform/protocol/desktop/supervisor。实际选用desktop test executable `durio_desktop-3dc79e5bfb07947a`，SHA `190cb3a10b90bc9ebe3416d1ff3ada4a0b21ef1f1cd19b74c7f646c3bee1507a`，独立APFS clone保留；dep-info/fingerprint原件入档，见 `normal-hook-binding.json`。
- 外层通用evidence收据为SOURCE_CHANGED而非PASS，原样保留：它同时比较gitIdentity，正常成功commit按预期将HEAD从a6推进4ff。289个声明输入前后摘要字典完全一致，真实hook明确PASS/exit0，31个产品的暂存前/最终commit/工作区字节一致。单独绑定该事实，不改写外层收据、不重跑full。
- 完成后 `rust-release-hook.json` ps无Rust/target handle空并已向协调者明确释放。随后仅归档与文档正常hook提交；不再次运行Rust。整票74继续partial/open，等73前置合入再接Host生命周期。
