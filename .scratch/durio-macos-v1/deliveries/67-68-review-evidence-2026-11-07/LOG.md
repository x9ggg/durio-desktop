# 67／68 Verification 评审修复日志

## 2026-11-07

- 核对 INT 的 HEAD `5206e138e32ebe7374cbe41f6d8dd7e7a9b103ec`、tree `5ec79ff0143b41bcc8f9199b6b2e1ec2c7fab721`、clean。读 AGENTS、领域 12、责任票 54／67／68／75、现行 P1 规格与独立评审，以及 implement-spec、ub-mode、tdd。
- 用 `git worktree add --no-checkout` 建 `codex/p1-review-fix67-verification`。非 cone sparse 只物化产品、docs、责任票和本轮双轴评审入口；`git read-tree -mu HEAD` 后复核源 pin 和 clean。旧档案、INT、主工作区和已有树均未写。
- 采用 macOS `clonefile(2)` 私有克隆依赖和完整 sidecars。22007 个普通文件均取得独立 inode，609 个链接在自有树闭合；未使用 copy fallback。已安装与源锁文件分别保留原 SHA，未重新安装。执行私有 Node `--version` 得 v26.13.0，读取私有 Pi 包得 1.4.0。[绑定核对](raw/runtime.txt)。
- 依据真实入口设计回归。真实 Pi bash 覆盖同一命令复用、不同引号内空格、用户调整后的复用与转义尾空格；经公开 `adjust` 将含 skip 的补充条目升为必需。由实际核对的合成 npm 替换与同路径重登记触发 report／results 失效。仅在自己的临时 Workspace 和兄弟临时目录中使用外部常规文件链接与忽略规则，有限稀疏文件和私有 FIFO 只经确认／报告读取。新增 fixture 正常关闭实际 Gateway、监督器和假上游，业务断言尽量放到收束之后。
- 界面首个回归为 [TEST_FAILED](raw/node-red/receipt.json)，TAP 断言指出末尾转义空格被吞。修复仅对空命令做判空，保留非空原字节。[首个 GREEN](raw/node-green/receipt.json) 后 Prettier 指出测试排版，修正后 [最终 GREEN](raw/node-green-format/receipt.json) 17／17。Node 26 原生覆盖喂给 crapper，`adjustRequest` 100% 行覆盖，CRAP 4；dryer 阈值 0.8 无候选。
- Node mutator 精确改动行无自动位点，按同函数的两个旧分支运行 CLI，原始输出保留。另手工把返回值改回 trim，`check:evidence compare` 由实际命令值断言 [KILLED](raw/node-mutant-trim-compare.json)。恢复原字节，复核差异。
- 发现快速打开使用的 `ignore::WalkBuilder` 本身会按普通路径打开忽略文件，并会解析 `.git` 的链接／间接指向。清单数据读取与规则读取均纳入同一边界，沿用 63 目录句柄和已锁定的 Gitignore 匹配库。
- Rust RED 计划及 fixture patch 已保存。等待独占 Rust/shared target 窗口，未运行 Rust 检查或接触共享 target。
- Root 释放并授独占 Rust RED 窗口，前检 4,682,096 KiB。以固定编译器、短私有 TMPDIR、私有 Node/Pi 和共享 target 执行 [真实 RED](raw/rust-red/receipt.json)。7 个精确用例均出现预期业务断言失败，外部材料全为合成普通文件，私有 FIFO／有限稀疏文件未导致阻塞。相同 desktop 二进制执行 [4 项 pin 正控](raw/rust-pin-controls/receipt.json)，通过。保留[实际测试二进制与监督器摘要](raw/rust-red-binaries.sha256)和[资源释放核对](raw/rust-red-resource-release.txt)，目标进程已收束。
- 后端精确保留用户调整及实际匹配的命令字节。既有工具链核对同时返回授权依据和实际文件／只读资源身份，检查开端使用此授权快照。报告读回通过同一接口重新核对当前登记的真实工具，不运行工具。当前不可用、身份改变或历史只记录路径时，该旧证据留在历史但当前条目未验证。同路径同登记身份仍由真实正控复用。当前 Required 重新评价历史补充证据的 skip。
- 清单通过已登记 Workspace 目录句柄作 nofollow 遍历，版本读取用票 63 带身份复核与读取上限的普通文件接口。规则按最近目录的本地 `.ignore`、`.gitignore`、直接 `.git/info/exclude` 的优先级；不导入工作树 Git 指针指向的外部规则。文件沿用 50 MB 上限，规则读取限制 1 MiB，保留 100000 文件预算和读取缺口。报告、确认、检查前后及问题面板都使用这个安全边界；可读文档的变动仍按既定方法适用性处理，无法读取的路径保留不确定性。
- 定向 rustfmt、差异检查、Prettier 和语法检查通过。基于源码的 crapper 初次报告指出入口复杂度，按目录下降与记录文件的现有职责拆开，复测变更点 CC 至多 9；Rust 动态 CRAP 待共享窗口。阈值 0.8 的 Rust dryer 无重复候选。插桩脚本复用 64 的只插桩宿主模式。
- 获第二段共享 Rust 窗口后仅插桩宿主。首轮 [COMPILE_ERROR](raw/coverage/receipt.json) 是本测试少引入 `Platform` trait（E0599）。补入 trait 后，重建并用 [同一真实入口与控制组](raw/coverage-2/receipt.json) 取得 85／85（0 ignored，819 filtered）；7 条新回归均通过。实际桌面二进制、监督器、LCOV 与运行身份见 [LLVM 导出](raw/coverage-export.json) 和 [监督器 SHA](raw/coverage-supervisor.sha256)。空 TMP 已移除，进程核空并释放 target。
- 逐项核对 200 份 RED 输入与固定 pin，只有归档补丁可重建的三个 fixture 源不同。4 项 pin 正控的输入逐字节相同。插桩 GREEN 有 204 个稳定输入。[源与原始产物核对](raw/source-audit.json) 也记录后续只变更两个结果率查询文件。
- 完整 CRAP 核对中 `task_results` 因循环内重复的根身份读取为 10.0。改为从原 Workspace Task 查询的同一行解码已登记根身份，复用 Store 的 `checkpoint_root`，原查询顺序与记录类型语义保留。最终静态 CC 为 9；两个受影响结果率入口和新 CRAP 留给短定向检查。前述插桩回执继续覆盖未变化的证据边界。
- 结果率同一行解码后通过定向 rustfmt、`git diff --check`、静态 crapper（`task_results` CC 9，`workspace_tasks` CC 8）及 dryer。用私有临时 index 计算待提交产品 tree 与补丁 SHA，实际 HEAD/index 未变。[当前产品源身份](raw/product-source-identity.json)。
- 私有 pinned Node/pnpm 完成 Desktop TypeScript 检查。[回执](raw/node-typecheck/receipt.json)
- 协调者另用独立临时 index 从 `5206e138` 施加 RED 补丁，独立确认 200 输入重建相符、5 份回执与 15 份原件一致，以及 GREEN 到当前只改结果率两文件。协调审计归档于 [root 核对](../p1-coordinator/review-7dfd-20261107/root-67-green-audit.json)。
- 共享 target 在 51 检查出现跨工作树复用平台产物。回读本轮首个插桩 stderr，确认确有 67 自有路径的 platform 编译，同 wrapper 的第二轮只编译桌面；现有归档能核对源码和实际 desktop／Supervisor SHA，但缺链接的 platform 产物 SHA 与 `--extern` 原始绑定。协调者要求用独有 wrapper 重新取当前候选的受影响覆盖。旧原件原样保留。
- 按协调者授权保存独立 67 WIP 产品补丁、精确新测试字节与完整交付归档到自有 `.metrics/verification-review/pre-51-combination/`。快进到固定 51 产品 `51298c75e1afb4eb438a7e4a5754d8d4554f68b9` 后，正常 3-way 重放 15 个产品路径。与独立 67 候选比较，自有路径中只有共享 `run_manager.rs` 与假上游脚本带 51 的相邻变化。保留 M38、51 最终写入分流与握手，platform 与原基点字节相同。静态 rustfmt／Prettier／差异检查通过。[组合源身份](raw/combined-product-source.json)。
- 取得第三段独占窗口，在组合产品 index `d424d26a` 下按 4 GiB 守卫启动。用独有 wrapper 记录实际编译、相关 platform 源逐 SHA、编译输出及 desktop／Supervisor 的 `--extern` 库。组合 [85 项 GREEN](raw/final-coverage/receipt.json) 与 [实际平台库绑定](raw/final-platform-binding.json) 通过。LCOV 对 8 个触及宿主源归档，[CRAP](raw/final-crapper-rust.edn) 中结果率两个函数为 9.0／8.011。覆盖 wrapper 的 Python subprocess 触发 jobserver FD 警告，保留原始 stderr；普通 hook wrapper 转交继承的 jobserver FDs。
- 组合后运行 3 项实际窄变异基线，将 `counts.skipped > 0` 改为 `> 1` 后重新实际编译。Required 提升回归给出目标断言，[比较 KILLED](raw/mutant-skip-compare.json)，恢复产品源并逐字节核对暂存 tree。位点仅为该 Rust 运算符，Node 变异原件另列。
- 普通本地产品提交的 hook PASS，创建 `3febaaadfcb3d71f1766295cd732d5d9be2c9945`，产品 tree 与先前暂存身份一致。[原始 gate 汇总](raw/product-hook-result.json) 含 Desktop 404、Gateway 48、脚本 130、Rust 1033 通过和 25 ignored。平台 Workspace 根测试 11 通过、1 ignored，[实际普通构建绑定](raw/hook-platform-binding.json) 核对桌面与监督器。普通提交后的 zsh 保留变量和首个 Python 读回错误均单列；按原环境读回产物与 gate，无需重跑。
- 依次仅释放本轮已链接且单链接的 32、16、54 个 Mach-O 临时对象；每轮核对 inode／uid／时间窗／空句柄、范围外元数据及保护 SHA。普通 hook 初次候选扫描误用提交时间作为结束上界，筛出 0 个对象且未动任何文件；以原始 hook 产物 mtime 重核后才操作。保留实际二进制、平台库、profile 和原始回执。[资源释放原件](raw/final-rust-window-release.txt)。
- 协调者另授只维护窗口。只释放独立插桩 `coverage-2` 的 16 个确证已链接、单链接 Mach-O 临时对象（206,880,768 B）；实际旧二进制 SHA 仍一致。底层清理脚本通过范围外元数据和保护 SHA 核对。外层误要求父目录 nlink 恒等，输出回执未落盘；实测清理后 4588 项、nlink 4590，根据精确移除项数推导前值 4606，差 −16。以 [维护回读](raw/old-coverage-temp-object-release.json) 单列此证据缺口。共享维护窗释放，无 Rust 运行。
- 合入固定 INT 档案 `0f0e1d95cf9ebe92d4ae667ee737dc145328c02c`。本地合入保持产品文件与 `3febaaad` 逐字节相同；维护票据和归档走普通文档 hook。后续由 fresh merger 整合、复审，票 67／68 继续 open。
