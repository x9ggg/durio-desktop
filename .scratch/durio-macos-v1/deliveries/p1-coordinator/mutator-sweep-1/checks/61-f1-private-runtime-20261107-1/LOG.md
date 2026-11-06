# F1 当前产品静态准备记录

1. 按 root 的有限变异补证任务读取主仓 `AGENTS.md`、testing／domain／research／issue-tracker、术语与相关 ADR、`ub-mode/SKILL.md`；不执行产品修复或关票，不启动子 agent。
2. 回读旧 M36 F1 README、父 handoff、source map／manifest、fixture／helper／wrapper 及全部静态 diff。旧包只读；67 个 F1 文件做前后 SHA／mode 保护。
3. 确认集成初始 HEAD `a8b290b397b18782eeb06a55cb54f95dcaab6395` clean；相对 M36 非 `.scratch` 恰为票 51 owner 六文件。新分支与建议路径均不存在，没有重置已有树。
4. 用 `git worktree add --no-checkout -b codex/p1-61-f1-measurement … a8b290b3` 创建独立树，sparse 只物化非 `.scratch` 内容。HEAD／索引全部 20985 条 mode／Git object 一致，没有修改其他树 index。
5. 实际核对 Node `v26.13.0`、Pi coding-agent／ai `1.4.0`、候选 SHA、安装解析路径；仅调用 Node `--version`。发现 mutator Python 中没有 `tree_sitter_rust`，复用已安装的 `tree-sitter-language-pack 1.22.1`，没有安装新依赖。
6. 静态发现既有 FakeUpstream 无条件调用 `test_tls` 的内存 rcgen CA／localhost 签发；立即报告 root，不改 fake 协议、不执行夹具。root 随后转达用户明确允许本轮合成 HTTPS 的限定授权，并在集成归档记录；该授权仅向后生效。
7. 首次静态预检发现计划误列不存在的 `packages/protocol/tsconfig.json`；组装又因旧函数 SHA 与 AST node SHA 边界不同而保守拒绝。原脚本、部分产物、两项错误记录及 source-only worker 完整保留于 `preparation-attempts/attempt-1` 和 ignored `target/mutation-workers/61-f1-current-prep-attempt-1`，没有测试／K 结论。修正为旧同一完整行 SHA，移除不存在输入。
8. 第二次静态组装在任何 worker 写入前因集成 HEAD 变化拒绝。回读确认 root 的 `9f024e590b7b6310234ce749dafff1309396dda1` 只新增三份 `.scratch` TLS 授权／状态文档，产品与固定 a8 完全等价。保留拒绝脚本／记录于 `preparation-attempts/attempt-2`；改为只从自己的固定树复制产品，单独记录 mutable int observed HEAD 与产品等价事实。
9. 第三次静态组装成功：将固定 Git blob 对应的完整 307 个非 `.scratch` 产品／配置／源码复制到自己的 ignored source-only worker；复核五个 fixture 源、九个参考源与旧 M36 全部相同，再正向应用原 frozen fixture。没有复用旧 sweep 产品树，没有复制 target/debug。
10. 冻结 fixture 的 before 正向和 after 反向 `git apply --check` 通过；四个单点的 before 正向和独立 source-only after snapshot 反向 check 通过。六份 fixture Rust 文本及四份单点文本 tree-sitter 语法通过；六目标函数、其余 19 个 file-test 函数均保留原字节，单点 diff 与旧包一致。
11. 固定 sourceManifest 的完整 after 共 308 文件；worker 当前仍是 baseline，仅冻结 fixture，四个单点都未实际应用到 worker。完整 before／after／mode、目标 token、函数与文件 SHA、actual-diff 均归档。
12. 建立现有 int 安装的只读依赖链接，核对 Node、Python、lockfile、两个 Pi 安装树等 2136 个文件 SHA 与八处实际 link。顶层 directory-only Git ignore 不隐藏 symlink 的问题通过“真实 ignored 目录内放 inner link”处理；原 manifest／脚本和调整说明保留于 `preparation-attempts/attempt-3`。未安装依赖，未调用 Provider。
13. 用排他 `mkdtemp` 创建 `/private/tmp/d61f1-qee5svt3`，0700，记录 uid／gid／device／inode；Gateway／Supervisor socket 模板 UTF-8 长度 55／58 字节。没有用别人的 alias；home／Keychains 只由冻结 fixture 在本次合成根下建立，尚未运行。
14. 生成新 wrapper、实际 runtime／source／短根绑定、baseline／四个单点／restored／compare 计划和逐项 `commands.json`。wrapper 只增加实际身份／source variant／stage window 核对，保留同 start／cwd 的本次正后代异常 TERM 规则；任何介入 INVALID，不加 group／KILL 或 PID 枚举清理。
15. 计划统一增加 Cargo JSON artifact 消息，audit 要求新 worker manifest／src、真实 `fresh` 字段和所选实际 executable SHA／文件身份，加同目标新 helper 的正常 shutdown 资源 proof；不凭 mtime 推测缓存。`audit.py` 与 `execute_one.py` 只静态 AST 检查，未执行。
16. 只读 `verify_static.py` 回读通过：308 个 source、2136 个 runtime 文件、八处 link、旧包 67 文件、短根身份、全部计划输入、baseline／restore 同计划、mutant 仅 phase 改变。Python AST 均通过；没有 cargo／rustc／rustfmt／full／native／fake 或进程夹具，没有共享 target 访问。
17. 归档完成后只暂存本目录，检查原有索引条目不变。全归档 `git diff --cached --check` 对原始 `.diff` 的空白 context 行报告 exit 2；完整输出与核对保留于 `static/whitespace-review.json`，不为消除它而改 frozen patch。排除原始 `.diff` 后的 source／docs／scripts／JSON 差异检查 exit 0。使用正常 pre-commit 文档 hook 本地提交；提交事实与 hook 原输出保存于 ignored `target/61-f1-preparation-commit.log`，不包在 `check:evidence` 中，不绕过 hook。
18. 正常提交后由 `seal_after_commit.py` 将实际父工作树 HEAD 写入 ignored `.measurement-f1/binding.json` 和 `preparation-seal.json`，再只读复核；归档的提交前 binding 故意保留 null HEAD。实际 receipt Git 身份不冒充固定产品 pin。seal 保持 runtime=false、exclusive-window=false、授权变体为空，Git 树 clean。

后续尚需 root 复核与独占窗口、实际编译身份、新 baseline 全量资源 proof，再按点单独安排测量。静态准备不构成 Rust 类型／编译成功、行为 PASS、K／S、真实模型或 P1 验收。

## 2026-11-07：root实际私有运行时测量

旧共享预检拒绝→完整私有APFS运行时/路径重定位/静态复核→精确desktop缓存失效（保留3executables）→fresh baseline→r30/r32/r33/r34逐点真实测量/即时audit/compare/finally恢复→最终restored→完整输入/raw/资源/actualbinary复核→关闭runtime和窗口交57。所有实际执行HEAD0ead、source pina8；RESULT与execution-root-1各原件给出具体时间/路径/结果。只保存归档，未修改产品或关61/47/76。
