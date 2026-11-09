# main 的历史瘦身与提交映射（2026-11-10）

用户 2026-11-10 授权（原话「2.按你推荐，3.合并进main」）：从历史中去掉超过 GitHub 单文件上限的对象，再把 P1 成果合进 main。执行者：Claude Code（Fable 5.2）协调者。未推送、未写 GitHub。

## 做了什么

- 在独立裸克隆中用 `git filter-branch --index-filter` 按对象 ID 去掉 9 个超过 50 MB 的对象（共 10 条当前路径、历史上 10 条路径），其中一个 200 MB 的文件超过 GitHub 100 MB 硬上限。清单见 [REMOVED.tsv](REMOVED.tsv)，含原对象 ID、字节数、SHA-256 与路径。
- 原集成分支 `codex/p1-remaining` 没有移动，仍是 `bee5d1d6adee13a5b80e66e15d4b001fe390e527`，被去掉的对象在本地仓库与离线备份里都还在。
- `main` 从 `e7c47be5` 快进到瘦身后的历史 `f118f47cfe564c0fda3383e7312691481d79977b`，之后只追加本目录等记录。

## 核对

| 项 | 结果 |
| --- | --- |
| 提交数 | 847 → 847，一一对应，合并结构保留 |
| SHA 改变的提交 | 434 个（自 `8ab803c0` 引入第一个大文件起的后代）；其余 413 个不变。映射见 [COMMIT-MAP.tsv](COMMIT-MAP.tsv) |
| 产品代码 | 434 对新旧提交的 `apps/`、`crates/`、`packages/`、`scripts/`、`docs/` 树对象逐一相同 |
| 顶端差异 | 只少 10 个文件，全部在 `.scratch/` 证据目录 |
| 最大对象 | 21.1 MB；可达对象打包后约 574 MiB |

## 读旧记录时注意

- 票据、交付与协调记录里引用的提交 SHA 与整树 hash 都是**原历史**的。在 main 上找对应提交，查 COMMIT-MAP.tsv。例：P1 接受候选 `048ea270…` 对应 `4b811e13839cb783d4a0da7964b55c3b73284ce0`；接受时的 INT `bee5d1d6…` 对应 `f118f47c…`。
- 被去掉的文件仍被各交付目录里的 `archive.sha256`、回执清单引用；在 main 上核验这些清单会报缺文件，属预期，以 REMOVED.tsv 的 SHA-256 为准。
- 离线备份（原始未瘦身历史，全部分支）：`~/Library/Mobile Documents/com~apple~CloudDocs/project/durio-desktop/durio-desktop-all-refs-20261110.bundle`，SHA-256 `dca6c5491e252f96010b57628c4c6ba83160996617fd73970522e142ea62be46`。
- 其余分支与 worktree 仍基于原历史。之后的新工作从 `main` 开分支。
