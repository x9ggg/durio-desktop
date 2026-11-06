# 64：受控独立 session 与安全 errno 分类工作日志

- 读取本树 AGENTS、issue-tracker/domain/research/testing、术语表、相关 Seatbelt ADR、47 Testing Decisions、64 与其两轮交付。
- 核实唯一工作树、分支及干净基线 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`；沿用 implement-spec/ub-mode/tdd。新边界覆盖旧共享 brief 的清理及 CoAuthor 条款。
- 75 首次完整 hook 的原始失败逐字节复制到 checks，保存来源与 SHA；没有记录具体 EPERM PID，因此不作身份推断。
- 现有 signal_process 与 signal_process_group 重复 ESRCH 分类，选择提取私有纯函数；保持成功分支、参数验证、权限错误与 API 不变。
- 本树未改动 ambient 用例本轮通过（ambient-before/receipt.json 为 PASS，phase=red 不构成 RED）；75 已记录实际 EPERM 仍为首失败。测试夹具修复不声称产品行为变化。
- 将公开自身会话断言移到 setsid 后 exec 的显式 ignored helper；父核对证明文件以排除零命中，并捕获短诊断避免 RUST1 嵌套输出歧义。新增已知有限 sleep2 独立 session 阳性，始终先自然 wait 再断言，不发信号。
- 重构前 signal-before 两项实际有限Child成功/拒绝回归 PASS；提取两种真实信号入口共用的 signal_error(io::Error) 私有分类，不改成功分支、API和参数边界。新增纯分类覆盖 ESRCH=false、EPERM/EINVAL/EIO 原 errno 与无 errno 错误内容；本项为 refactor，无原始 RED。
- canonical 首次隔离布局把 scripts 做成 symlink，evidence.mjs 的 CLI 自身路径守卫未执行 main，stdout 空且无 receipt，脚本立即停止；不当 PASS/RED/K。保留 canonical/ 原始计划与 traceback。改为复制相同字节的 evidence CLI，在新 canonical-2 目录重做，不改产品源码。
- canonical-2：复制副本精确删除 list_pids 正PID过滤，受控自身session父入口实际失败且标准compare KILLED；恢复原SHA并touch后同入口PASS。纯分类 ESRCH false→true 同样实际失败/标准KILLED/恢复PASS。主树产品源码全程未施加变异，未发清理信号。
- 为共享分类两个真实调用者补有限独立组Child TERM阳性，复用身份核验和真实SIGTERM退出断言；其余成功/参数分支保持原产品语义。
- 覆盖率用 RUSTC_WORKSPACE_WRAPPER 只插桩平台库与本轮两个集成测试，不冷编译外部依赖；10项通过/1 helper ignored。5份profile/3个test binary合并为LCOV。新增 signal_error 100%/CRAP2.0；改动既有 signal_process CRAP5.0、signal_process_group 6.6；测试夹具最高2.7。dryer ≥0.8无重复。
- mutator仅选新增 signal_error 的两个静态位点，暖共享target、--timeout-factor60/--max-workers1、RUST_TEST_THREADS4；2/2实际测试失败，未发生超时、编译失败或清理信号。false→true已由隔离标准compare抽样复核；旧49矩阵和S原始记录不改。
- root明确放行正常完整hook后，固定暂存树8882c015f6d5eb54e04846be78bdbc4d55ebbde3，使用4/0/2执行普通git commit；开始空间4,418,216KiB，结束3,579,128KiB，无ENOSPC，未删其他树或缓存。为避免暖target遗留变异构建，仅touch本树三份已绑定源码，字节不改。
- 代码提交d5c0920e68a43c66c2a50fd456271460bcb7b9ba正常完整pre-commit PASS；Rust898/0/22ignored、Desktop769/0/18ignored，前端324/Gateway48/脚本106通过；256个产品输入前后相同，提交树等于放行stage；无CoAuthor。主体结束立即向root报PASS释放窗口。
- 最终只读PPID1/cwd及本树executable审计零匹配，未发清理信号；范围不覆盖不可读cwd和tmp中身份未知对象，不宣称全机无孤儿。
- 覆盖源码与正常代码提交逐字节核对一致；旧两轮64归档相对基线HEAD无差异。仅补64票与本轮交付，后续纯docs正常hook复用已过产品门禁。
- 纯文档归档使用正常git commit；其即时hook输出保留在本树target/64-isolated-docs-commit.txt，已提交的产品完整hook原件保存在交付checks/pre-commit-code.txt。最终SHA及clean由回报提供，避免自引用提交身份。
- 完整归档暂存后git diff --check报告原始stdout末尾空行、diff上下文空白及原始panic尾空格；只在checks原件内，不改原字节。相同输入复查输出及范围解释另存；64维护正文diff检查为0，正常docs hook继续执行。
