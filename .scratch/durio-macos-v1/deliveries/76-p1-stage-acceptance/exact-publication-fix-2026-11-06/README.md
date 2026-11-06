# 76 证据清单精确路径发布

此次只修复验收辅助脚本的发布竞态。76 保持 `State: open`、`Assignee: none`、`Blocked by: 74, 75`；47／76 的接受与关闭仍由用户决定。没有执行 R1–R9／S1–S14，也没有替代固定样本或 18 行阶段验收。

## 来源与修复

- 固定集成基线：`53d57777a195e6f1924ca6bcd086ab0056dea18e`。
- 旧 76 修复：`c71237c9d3361a22fd0b733a958ce880acd812bf`，经正常本地 merge 保留历史；合并提交 `7442bd67fadf9813e8ba4aef5c65d250baa68391`。
- 本次代码提交：`9aa0048396b84c02b68b78046b47dafb4c34de36`；[candidate-source.json](candidate-source.json) 核对该提交、当前文件和 canonical receipt 的三项行为输入哈希完全相同。canonical receipt 在代码提交前生成，原 Git 身份仍为 `7442bd67`，没有为追认提交而改写原 receipt。
- [source-manifest.json](source-manifest.json) 记录脚本相等性和首个有效 RED 的完整来源。原始探针及原始失败产物逐字节保存在 [original-red-probe/](original-red-probe/README.md)，不是本树新运行的结果。
- 原脚本的 `mv -n` 会把临时清单移入哈希期间新建的目录或目录 symlink，并返回成功；迟到悬空 symlink 也会被替换。现在使用 macOS 已有 `/bin/link`，直接执行精确路径的 `link(2)` 原子创建；目标一旦已存在即失败，不把目标目录当作容器，不跟随或替换最终 symlink。现有 EXIT trap 清理本次独占临时文件。
- 输出父目录须支持硬链接。临时文件位于同一输出父目录，避免跨文件系统；文件系统不支持硬链接时发布安全失败，不回退为可覆盖目标的操作。依据是本机 `/usr/share/man/man1/ln.1:208–215` 的 `link` 模式及下列真实入口检查，未安装宿主工具。

## 验证

| 证据                                                                                                                                 | 结果与适用范围                                                                                                                                          |
| ------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [01-current-entry-red](checks/01-current-entry-red/receipt.json)                                                                     | 原脚本 SHA 与原 RED 一致；迟到目录、目录 symlink、悬空 symlink 三项实际失败，文件 symlink 一项通过；首个诊断为 `LATE_DIRECTORY_MUST_REFUSE_PUBLICATION` |
| [02-exact-publication-green](checks/02-exact-publication-green/receipt.json)                                                         | 修复后 4 项新增真实脚本入口测试通过，检查对象及链接目标保持不变、没有发布进目录、临时文件已清理                                                         |
| [03-canonical-green](checks/03-canonical-green/receipt.json)                                                                         | 原 12 项加新增 4 项全部通过，无 skip／TODO、输入漂移、signal 或 timeout；原测试文件和历史原始产物保持原字节                                             |
| [04-crapper](checks/04-crapper/receipt.json)／[05-dryer](checks/05-dryer/receipt.json)／[06-mutator](checks/06-mutator/receipt.json) | 能力核对，不能证明指标达标：Bash 不支持；crapper 对 JS 回调夹具输出空函数表，dryer 无支持源文件，mutator 跳过测试文件且无变异对象                       |

[07-maintained-docs](checks/07-maintained-docs/receipt.json) 经项目 `docs:check` 同一入口显式选中 76 责任票并通过；没有把交付归档的 excluded 当作维护文档已检查。另外通过脚本 Bash 语法、夹具 Node 语法和显式 Prettier 格式检查。没有产品代码、共享检查工具或依赖声明变更，没有运行全量产品检查或 Rust。完整行动与精简环境记录见 [LOG.md](LOG.md)。

从本工作树根目录复现最终范围：

```sh
apps/desktop/sidecars/node/bin/node --test --test-reporter=tap \
  .scratch/durio-macos-v1/deliveries/76-p1-stage-acceptance/digest-fix-2026-11-06/evidence-digest.test.mjs \
  .scratch/durio-macos-v1/deliveries/76-p1-stage-acceptance/exact-publication-fix-2026-11-06/exact-publication.test.mjs
```

保存新 receipt 时复用 [plans/03-canonical-green.json](plans/03-canonical-green.json)，将输出替换为尚不存在的目录。精简环境可直接以 pinned Node 运行 `scripts/agent-checks/evidence.mjs run PLAN NEW_DIRECTORY`，与 `pnpm check:evidence run` 使用同一项目入口，避免 pnpm 在仅有工具指针的工作树自动恢复整个工作区依赖。所有行为检查仅操作夹具自己创建并清理的临时目录。
