# 67／68 Verification 证据边界

对应 Spec 9、Standards 5–7。分支 `codex/p1-review-fix67-verification`，RED 基点 `5206e138e32ebe7374cbe41f6d8dd7e7a9b103ec`。在 51 产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9` 上完成产品提交 `3febaaadfcb3d71f1766295cd732d5d9be2c9945`，tree `d424d26a4c988ca6fcbcd47e21d8a9c92d0def15`。见[组合源码绑定](raw/combined-product-source.json)和[组合补丁](raw/combined-product.patch)。

## 当前行为

- 工具调用授权和检查证据使用同次实际工具链核对。报告和结果率按当前工具文件与只读资源的身份重判；同路径替换或同路径重新登记新对象会使旧证据失效。旧记录按原样可查，历史只含路径的证据需要重新验证。核对只读取文件系统身份。
- 用户调整和检查匹配保留完整命令字节，包含引号内空格、换行及转义尾空格。补充检查带 skip 的历史结果保留原判定，升为必需后当前条件未验证。
- 输入清单和问题面板从已登记 Workspace 句柄读取。普通文件上限 50 MB，本地忽略文件上限 1 MiB。越界链接、特殊对象和无法核实的输入显示为缺口。忽略规则使用本地普通 `.ignore`、`.gitignore` 与实际目录内的 `.git/info/exclude`；Workspace 外的 Git 工作树管理文件不影响清单。

## 验证与范围

| 证据 | 结果 |
| --- | --- |
| [真实 Rust RED](raw/rust-red/receipt.json) | 7 条均触发原业务缺陷；真实 Pi bash、隔离监督器、报告／调整／结果率及确认入口 |
| [相同二进制正控](raw/rust-pin-controls/receipt.json) | 4 项通过；有效证据、同环境复用、问题面板及正常清单 |
| [组合 Rust GREEN／LLVM](raw/final-coverage/receipt.json) | 85 项通过、0 ignored、837 filtered；含 7 条修复回归与最终结果率入口，[桌面和监督器的实际平台库绑定](raw/final-platform-binding.json) |
| [历史独立源 GREEN／LLVM](raw/coverage-2/receipt.json) | 85 项通过，保留独立源的运行及原测量；最终组合证据另列 |
| [Node RED](raw/node-red/receipt.json)、[GREEN](raw/node-green-format/receipt.json)、[Typecheck](raw/node-typecheck/receipt.json) | 原尾空格断言失败，修复后 17 项通过，Desktop TypeScript 检查通过 |
| [Node 精确变异](raw/node-mutant-trim-compare.json) | 恢复命令 trim 后，原断言 KILLED |
| [Rust 单点变异](raw/mutant-skip-compare.json) | 将 skip 判定从 `> 0` 改为 `> 1`，真实提升必需性的断言 KILLED，组合源按原字节恢复 |
| [组合 CRAP](raw/final-crapper-rust.edn)、[重复候选](raw/dryer-rust-final.txt) | `task_results` CRAP 9.0，`workspace_tasks` 8.011；阈值 0.8 无重复候选 |
| [普通产品 hook](raw/product-hook-result.json) | `pnpm check` PASS。Desktop 404、Gateway 48、脚本 130、Rust 1033 通过，Rust 25 ignored。[普通构建的平台库绑定](raw/hook-platform-binding.json) |

独立源首个 LLVM 构建因测试缺少 `Platform` 导入而报 E0599。早期 GREEN 保存实际桌面与监督器 SHA，平台库链接身份由最终组合的独有审计 wrapper 补齐。普通产品提交后的辅助 shell 先后遇到 zsh 保留变量与旧 Python，随后完成读回，普通 hook 原始 PASS 与实际产品 tree 一致。[首轮回执](raw/coverage/receipt.json) · [辅助读回记录](raw/hook-wrapper-post-command.txt)

验收限于真实本地 Pi、Seatbelt、合成工具链和 loopback 夹具。67／68 保持 open，待最终整合与独立复审。[操作日志](LOG.md)
