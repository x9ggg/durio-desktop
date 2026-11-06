# 50 child 报告行边界修复日志

- 在指定独立工作树核对干净基线 `5f48b50fc7c59b00c722a27407930c65f76bc388`；读取 AGENTS、testing、issue-tracker、domain、票 50 及 implement-spec／ub-mode／tdd。
- 核对票 71 的原始诊断回执与 stdout 哈希；本树测试源码 SHA-256 与诊断一致。证据指针和哈希见 `diagnosis-provenance.json`，旧材料保持原字节。
- 复用正常父入口保存单线程 RED；child 输出仍由原有管道捕获，未改变 RLIMIT 或产品保存路径。
- 原父 exact 用例在 `RUST_TEST_THREADS=1` 得到有效 RED：exit 101，预期报告缺失 panic，输入前后未变。
- 仅将 child 格式串 `OUTCOME {}` 改为 `\nOUTCOME {}`，保持父解析与保存路径；在相同父入口和线程配置 1／4 分别得到 PASS。
- 检查三个回执的 artifact 与全部输入哈希；RED→GREEN 仅 editor/tests.rs 一项变化，两个 GREEN 输入一致。
- 显式运行 crapper（复杂度）、dryer（0.8）、mutator（scan）；只记录测试范围指标，无产品变异结论。
- 补齐本票交付记录与责任票说明；完整 hook 尚未运行，等待协调者串行放行。
- 协调者要求先吸收最新集成：记录快进前 staged／unstaged／untracked 任务文件及 delivery 内 ignored 指标产物 SHA-256，保存原暂存树 655f0ac12c09a47ecbedce5f0d97d238c7dfd05a；比较 5f48b50f..8c9e81a0 与本地路径，无重叠。
- 只执行 git merge --ff-only 8c9e81a00f19a1c167088d0aaafa78875e9c81a0，成功；未 stash、未强制 reset，未写 integration。逐一复核 29 个任务文件工作区／索引字节保持，源码仍 1 增／1 删，原始检查证据不变。
- 追加当前提交准备基线说明并重新暂存；原 exact 1／4 和指标不重复，完整正常 hook 仍等待串行放行。原 raw stdout 的末尾空行属于原始输出，保持不变，差异检查只对源码与受维护责任票执行。
- 协调者明确放行后核对 HEAD8c9e81a0、暂存树ea37050b、sourceSHA8034f63a；以 RUST_TEST_THREADS4／CARGO_INCREMENTAL0／CARGO_BUILD_JOBS2 运行正常 git commit hook，全范围 pnpm check 一次 PASS，生成代码提交0e3fa0a544874462732bd20f300fc4a930704dfb，实际tree与放行值精确一致。主体结束立即释放重型窗口。
- 封装器原回执为 SOURCE_CHANGED：命令是 git commit，evidence.mjs:236 的 gitIdentity 比较命中预期HEAD移动。全部源码输入前后哈希一致、过程exit0；保存原回执并另写normal-hook-binding.json，不改标签、不重跑。
- 核对原RED／GREEN的12个plan／stdout／stderr／receipt文件原字节保持；补齐本票报告、责任票和正常hook绑定，随后仅做正常docs提交。
- 明确记录流程偏差：误将git commit封装进check:evidence，未按testing约定及协调者指令只封装实际检查。原SOURCE_CHANGED回执保持；通过结论只据normalhook raw与stage/commit/source独立绑定。后续docs-only提交直接normalhook并留raw。
- 正常docs-only提交bdeca67981a59aae0dd20f0f430033a8b78a2ffc通过（documents only）；保留原始输出docs-commit-raw.txt。最终静态核对253个完整gate输入哈希仍一致、原12个RED／GREEN文件保持、8c9e81a0起非归档差异只有editor/tests.rs一行。补录绑定后做归档提交，既有确定性检查不重跑。
