# 52 重开修复日志

- 2026-11-06：读取 implementer 简报、协调交接、AGENTS、领域／检查／tracker 约定、票 47／52 与相关决议；按 `ub-mode`、`tdd` 检查已有入口。
- 用指定 `prep-worktree.sh` 创建 `codex/p1-fix-52-sweep`，HEAD `5caf33bec01c0f15e684ed56124b1edc2d6e8059`，初始工作区干净。构建缓存为 APFS clone；不重置他树。
- 原始 sweep 10 个存活的产品源码与当前基线一致。计划先在隔离 HOME 复现旧测试存活，再从 `ProjectFiles` 正常入口补覆盖，保存同参数的手工变异比较。
- 原始 APFS 实验：`bad-\\xff.txt` 创建被 errno 92 拒绝；合法替代字符文件可创建。该计数分支还需结合支持边界判断，不用伪造的内部调用充当产品证据。
- 手工旧基线 `checks/old/baseline`：20 个正常入口用例通过；10 个单点变异逐项施加后仍全部通过，compare 均为 SURVIVED。恢复每次都重新写回并 touch，源码与基线一致。
- 仅修改既有 `ProjectFiles` 测试：补自然排序的数字／非数字混合、同名兄弟目录、`.ignore` 与 `.git/info/exclude`、空／恰满／少于／超出文件清单、隔离 HOME 的上级／全局规则、20 MiB 与其后一字节的真实文本搜索。未发现产品缺陷，无产品代码或协议／迁移变更，不补造产品 RED。
- 新基线 `checks/new/baseline`：23 个非忽略用例通过；隔离环境的子用例在普通 harness 中为 ignored，并由父用例显式运行。8 个有效变异实际 TEST_FAILED；compare 最终均 KILLED。
- m3、m4 的首轮 compare 因嵌套 child stdout 的 Cargo 边界未匹配到父测试诊断而 INVALID；m7 首先失败于空清单，首轮所选“恰满”消息未出现。三份首次无效比较原样保留，v2 只改签名并复用原始失败回执，按同一失败父目标的诊断比较。
- m1 与 m9 在新测试下仍 SURVIVED。保留源码与回执：m1 是本机 APFS 上无法建立的文件名；m9 只有一次时钟采样恰等于时限时的瞬时区别。不引入仅为变异而加的私有调用或时钟入口，也不宣称数学等价或 HFS 实测。
- Crapper 显式扫描被改测试文件；改动／新增函数的最坏评分最高 6.0（测试函数默认 0% 覆盖）。未改辅助函数原有 12／20 分如实保留。Dryer（阈值 0.8）无重复候选。
- 复核 mutator 工具：按原位点定向选择，`--no-coverage --mutate-all --timeout-factor 60 --max-workers 1`，共享 `target/mutator-target`（从本树 debug 缓存 APFS clone），所有 Git 全局环境均指向合成 HOME；原始日志在 checks。
- 最终测试收口：在父测试确认隔离 helper 确实运行 1 次；截断用例先断言两个文件／上限 2，再断言空清单，直接对应原重开问题。新增独立 `checks/final/`，23 个正常用例 PASS，原 10 项仍为 8 KILLED＋2 SURVIVED；原 KILLED 的 visible OR→AND 手工抽样也 KILLED。最终轮无 INVALID，源码哈希已逐项核对恢复。
- 定向 mutator 完成：host 9 项中 8 KILLED／1 SURVIVED，search 2 项中 1 KILLED／1 SURVIVED，均没有 uncovered；与手工结论一致。工具在最后一次测试 harness 提示增强前运行，产品实现与所有行为断言不变；最终源码由 final 手工轮和提交 hook 核对。
- 本地提交 hook 使用合成 HOME；Corepack 因独立缓存获取仓库 packageManager 锁定的 pnpm 12.16.1（原始下载提示见 pre-commit-code-1.txt），缓存只在本树 target 的合成 HOME，不修改宿主工具链。提交明确使用 Codex 身份并关闭签名，不添加 Claude 署名。
- `b83a2652275723081ef4b18bb60c4dfa7d994928` 本地提交成功；最终代码 hook 的 `pnpm check` 首次完整 PASS：desktop TS 320、Gateway 48、脚本夹具 106、Rust desktop 688 通过／16 忽略，其余 workspace Rust 通过。原始输出已保存 `checks/pre-commit-code-1.txt`，未绕过 hook。
- 检查本树与 mutator 路径归属的 PPID 1 进程（cwd／命令路径），清单为空；没有清理信号，也未碰归属不明的 durio-probe.sh。归档 `checks/cleanup-1.json`。
- 票 52 追加当前交付与剩余观察边界，保留 open／Assignee、原始关闭记录和首失败；未改总览、父票、他票或合并集成分支。最后是纯记录提交，代码不再变化。
