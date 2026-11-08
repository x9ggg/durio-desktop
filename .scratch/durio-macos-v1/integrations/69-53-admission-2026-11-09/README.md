# 69 受理残留修复与 53 发布／捕获归档整合

日期为 2026-11-09。fresh merger 是 INT 本次唯一写入者。51、53、61、69 均保持 open：53 仍有扫描后用户保存被归为 Agent 修改的残余 P1（见[当前接续](../../deliveries/p1-coordinator/CURRENT.md)），69 待受影响独立复审，且最终检查原件缺失（见下文）。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `fa714c1bc996a602a867272e908da3a60cac9530` | `08ce22c642b1f76cf620e841fc4685611ce9d3e9` |
| 53 产品 | `beab473c843141095dfd9072c707ba3d6a951ee2` | `8df9cd8c5d310b845fdd777d43aa31283d435315` |
| 53 归档 | `13811a941aa2c501d95b3d5469e824667beade05` | `436eb8e8cd35f145168ab72362ae049720d4c857` |
| 合并（父 `13811a94`、`fa714c1b`） | `69d4f50b23921ebc29ec0c31f98e7f1f254a47c6` | `19aec44a03688136d734f0b2fb8faa99148b9348` |
| 69 产品 | `5bdf4c0001d31f3f7a8f9cf9ab1016b8cac7545b` | `3a91dfbc3e88d0689ab7a072ef59c44257c908e6` |

整合前 INT 在 `codex/p1-remaining`，HEAD 为 `fa714c1b`，工作区 clean。`git merge-base --is-ancestor fa714c1b 5bdf4c00` 成立，因此 `git merge --ff-only 5bdf4c00` 直接快进，没有产生合并提交，也没有 cherry-pick 53 或其后代。`fa714c1b..5bdf4c00` 依次是 `26684141`、`beab473c`、`13811a94`、`69d4f50b`、`5bdf4c00`。快进后 INT 带入 53 产品与归档、69 产品，本记录所在的文档提交是唯一新增提交。

## 产品字节核对

- 快进后 HEAD 即 `5bdf4c00`，tree `3a91dfbc`。逐行比较 `git ls-tree -r` 去掉 `.scratch/` 后的输出，INT 与 `5bdf4c00` 完全一致：共 381 个路径，其中 3 个 `100755`，其余为 `100644`。该列表的 SHA-256 为 `a74427b7d911c4e2fa64cd3a12baef4d74835ed0059d5e7a188cefd3301ff300`。
- 磁盘核对在 `core.fileMode=true` 下进行。逐个 `git hash-object --no-filters` 比对工作区非 `.scratch/` 文件，并检查执行位，内容与模式均与索引一致。`git diff --quiet 5bdf4c00` 和 `git status --porcelain` 均为空。
- `fa714c1b..5bdf4c00` 的非 `.scratch/` 差异有 15 个 Rust 文件。去掉 69 的 `model_service.rs`、`model_settings.rs`、`redact.rs` 后，剩余部分与 53 产品 `beab473c` 无差异。

本次只整合，不改产品。整合提交走文档 hook，复用来源已执行的产品检查。

## 53 归档复核

在 INT 的 `.scratch/durio-macos-v1/deliveries/51-53-61-workspace-capture-2026-11-08/` 执行 `shasum -a 256 -c archive.sha256`：59 项，59 OK，0 失败。清单最后一次修改在 `13811a94`。私有二进制和 profraw 已缺失，结论与 2026-11-08 交接一致：归档回执、输出和绑定仍可读，但不能据此声称原二进制仍存在。[53 归档](../../deliveries/51-53-61-workspace-capture-2026-11-08/RESULT.md)

## 69 最终检查原件：未找到可恢复副本

原件位于 `/private/tmp/durio-p1-repair69-admission-20261108.uz4lx0/`，包括 `01-red`、`02-red`、`final-hook/`、`ordinary-hook.*`、`hook-failed-binding.json`、`seed-binding.py`、`v8/` 等。逐处检查结果如下：

| 位置 | 结果 |
| --- | --- |
| `/private/tmp/durio-p1-repair69*` | 不存在 |
| 69 源树 `durio-p1-repair69-rejected-secret-admission` | HEAD `5bdf4c00`，clean；`.scratch/` 只有稀疏票文件，没有该批证据 |
| Git 全部 ref 历史（含 `refs/codex/*`） | 无该目录的任何路径。`ordinary-hook-3-binding.json` 只出现在 75 的 `pricing-order-fix/checks/` |
| Git 不可达对象 | `git fsck --unreachable --no-reflogs` 只读列出 18 commit、2787 tree、3674 blob。它们都是旧 stash 或 WIP，以及早先 69-70、51-53-61 的已归档证据。没有 blob 含 `repair69-admission` |
| Spotlight（`mdfind`） | 无同名文件或目录 |
| Time Machine 本地快照 | `tmutil listlocalsnapshots /` 为空 |
| 上一会话 JSONL `808ad549-…jsonl`、其 subagents 和 tool-results | 无 `admission-20261108`、`5bdf4c00`、`ordinary-hook-3-binding` 命中。69 工作不在该会话执行 |
| Codex 会话记录 `~/.codex/sessions/2026/11/08/` | 有三份 rollout 提到该目录，列在下表。里面只有当时命令和部分输出的转录，原文件已不可得，按哈希核验不可能 |

| Rollout | SHA-256 |
| --- | --- |
| `rollout-2026-11-08T04-48-51-01a1b7c5-6c3b-7d03-b2a2-27591e30a077.jsonl` | `91d0dec2c3e7d646ad6cd05591e0181d2a5ecead0236b5497616776e5da99198` |
| `rollout-2026-11-08T05-13-14-01a1b7db-c19c-71d2-9875-3ec9e717d61d.jsonl` | `f7f42fa739c5880b09ae6947afa692242baa585117f0b6fc53165508805e5989` |
| `rollout-2026-11-08T01-52-45-01a1adb7-d1e6-7ec2-b3ab-af2c17789248_01a1b724-33a6-7c20-aeb0-b3baad7b8c80.jsonl` | `ea49734a3ca6b98380d433e262744558f0cd85d26beab52fb8c86479947445e5` |

结论：69 的 RED、最终普通 hook、覆盖和 seed binding 原件均不可恢复。可回读的只有 Git 产品提交 `5bdf4c00` 中的代码与测试。交接中的计数，例如 23 pass／3 fail，以及 Rust 1089／0／26 ignored、Node 419／48／136、CRAP 最高 8.0，只是当时执行回报，不是当前可核验的原件。本次没有补写原输出，没有伪造 `ordinary-hook-3-binding.json`，也没有把 rollout 转录当作原件。

后续阶段需要 69 的证据或 seed 时，在新目录对当时固定候选重新补证，并保留本缺口记录。
