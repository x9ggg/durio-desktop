# P1 续做协调记录

## 2026-11-06

- 64 主体修复已通过独立整合，集成 `0affe984`，desktop 769 PASS／18 ignored。保留 ESRCH 安全覆盖缺口与限定存活说明。
- 75 独立预审确认显示名串价，`fb985336` 重开。修复按已有稳定 service_id 贯通，旧 Run 仅从持久 revision 取得可证明身份；只有名称的旧规则保留原记录并明确未绑定。录入、历史、费用规则的纠错在独立树继续。
- 59 writer-ready 首完整 hook 遇 ENOSPC，随后重试发现有限 supervisor 的 PID 文件可能为空。分别保留环境失败和 Empty 解析失败。fresh 59 已精确接收 writer-ready 补丁及 47 份原件，再修正读取合法 PID 后才推进，完整 hook 通过（代码 `34cbbb98`、归档 `e2e5cf5a`），待独立整合。
- 71 前三轮完整 hook 原件保留。第三轮由临时采用 RUST_TEST_THREADS=1 暴露 child 报告行边界缺陷，已有同二进制 1／4 对照证明；正常 fullhook 回到 RUST_TEST_THREADS=4 后通过。后续 fullhook 在不同工作树间串行，重型 Rust 编译采用 CARGO_INCREMENTAL=0、CARGO_BUILD_JOBS=2 限制资源峰值。50 的一行 child 报告修复另有 RED→1／4 GREEN，待最终 gate。
- 62 个剩余变异点的静态准备 `b4504bfa` 已归档合入 `286f6407`。协调者预检误把 42 份材料当作总文件数，漏计 `frozen-files-resume13-prep.json`；断言失败后的 shell 链没有立即停止，仍执行了已授权的合并。补审逐一核对全部 43 个提交 blob 与源提交字节，完整归档树也一致。详见 `prep13-merge-readback.json`。后续链式命令启用失败即停。
- 已整合空闲工作树的 Cargo 可重建缓存按 HEAD 祖先、工作区状态和活动使用情况核实后回收，保留源码、原始证据、覆盖资料、根目录验收二进制及 bundle；sweep 数据与 target 保留。每次清理均有源路径、候选与范围记录。
- 72 的 A/B 裁定仍等待用户。73、74 与 76 真实验收按依赖和授权继续保留待办。此前 72 误启动默认开发数据区的迁移事件、影响未知与后续双 guard 原生证据限制见 `../72-native-incident/README.md`，本轮继续使用合成数据。
