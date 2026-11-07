# 本轮评审修复简报

按任务分配只修指定发现，在 fresh worktree、独立 codex/ 分支从协调者给定 INT pin 开始。不改 INT、不改主工作区、不覆写旧树。先读 AGENTS、docs/agents/{issue-tracker,domain,research,testing}.md、GLOSSARY 和相关责任票/领域决议，以及 implement-spec、ub-mode、tdd 技能。评审为 spec.md 与 standards.md；先确认源码事实，行为 RED 后最小修复，不以编译失败、超时或缺夹具误判业务 RED。每项可独立交付后连续推进下一项。

本地实现、合成数据/本机服务/固定依赖、检查与普通本地提交获授权。不得推送、合主线、写 GitHub、真实 Provider/Keychain/证书签名/TCC/默认开发数据。只允许已获本轮专项授权的临时合成 HTTPS 证书，不写信任库。最终 47/76 接受由用户决定；不扩范围或恢复已删旧约束。已有 72-A/73-A/74-A 沿用协调文件。

资源：不要复制 target 或整份历史档案。可 no-checkout 创建新 worktree，再按普通产品+docs+issues+需用证据的 sparse 规则物化；Git 保留全部原件。私有依赖可 APFS clone 既有锁定运行时/对应 node_modules，安全路径自查；不能用普通 cp 回退制造大拷贝，不能改共享 node_modules 或旧 target。旧 prep-worktree.sh 会复制过多目录，此轮不用。Rust/shared target/原生/full hook，以及会物化大运行时副本的 Node staging／Mutator，必须先获得 root 独占窗口；尚未获窗口可读源码、写测试、静态准备和独立 Node 目标检查。新 Rust build fresh 可用空间 >=4 GiB；正常结束资源，不做强制通配清理。

只保存必要源身份与 patch/计划/原始回执/实际测试 binary SHA，不要求额外拷贝每次中间 binary。旧证据/失败/ignored/INVALID 保留原样；无需重复旧确定性检查。遵守 check:evidence 和正常提交 hook；commit 本身不能包 evidence runner，不跳 hook。full 优先正常产品提交 hook 一次，遇失败保留并修。新增/改动函数按 ub-mode 用 crapper/dryer/mutator 实测；不把原位点旧全轮归档当新树全测。

跨核心迁移/协议先给 root 路径与顺序建议，禁止改旧迁移。普通局部设计自行决定；若改变用户已确认语义才询问。交付 LOG/RESULT、完整 HEAD/tree/status、来源与新/复用检查、失败和限制；fresh merger 负责整合，协调者负责最终独立复审与关票。只改自己票和新 delivery，README/SYNC 的总览由 root/merger维护。

## 已遇到的环境细节

- 普通 `pnpm check` 的 Tier A fixtures 要求完整锁定 Node/Codex/许可证/字体；只克隆 Node/Pi 会在脚本层失败。用已核固定源的 APFS clone 并运行锁校验，不运行 Codex，不放假文件。
- 共享 Cargo target 在切换工作树时实际出现过未重编的旧 protocol rlib；源码已含新类型但编译只重建 desktop，首 COMPILE_ERROR 原样保留。仅在自己的来源树更新相关 protocol 源mtime可使Cargo重编，前后内容SHA须相同；不要把旧fresh标签当作当前源码证明，也不清他组target。需要真实worker/source绑定及预期用例，不把编译失败当RED。
- Git worktree 共用 stash 引用；后续用本任务 scoped patch＋新增文件原字节/权限备份、三方重放，不操作他人stash。51的一份自有备份OID已记录且未drop任何条目。

- 2026-11-07 本轮实测修正：跨工作树产物来源不同不自动使检查失效。先用实际 rustc 编译记录核对源码、Cargo manifests/lock、features、flags、构建脚本和编译路径对行为的影响；若完整输入与配置等价，记录真实来源并复用。不能仅为满足“必须出自本树”的审计脚本假设而重编／重跑。57 GREEN 的22项已由51实际平台编译记录完成等价绑定，原严格路径审计失败保留。
- 2026-11-07 空间事件：74 三个并行 stage 变异夹具在套件结束才回收 GB 级副本，造成快速空间不足，57 的构建守卫拒绝启动、51一次覆盖率写盘 ENOSPC。后续 staging 夹具逐例回收；密集变异单 worker、fresh空间门槛，与 Rust 共用唯一窗口。正常 finally 回收后空间恢复，没有删除旧 binary/profile/raw；21份部分 run和exit143按各自实际结果分类。
