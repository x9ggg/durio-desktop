# 票 49 Review-3 汇总

2026-11-03。独立 Standards 与 Spec 双轴复审，协调者另核对候选身份、相邻调用、文档与最终状态。

## 对象

- worktree：`/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`
- 分支：`codex/p1-49-open-workspace`
- 基线：`065b043b37c7e63af068e06289a5b0e5f1f55d1c`
- HEAD：`386451bf51392d6c52b0e8239f6ba6a76090a4ab`
- 代码候选：`70b3533336dd2b21c97081b9fd0302945bc0d6e6`
- source.diff SHA-256：`90f409f886bc90082d6603b3ab9c58215cc38fd4a0ae1d2edd7e6b50eeec36f2`

## 结果

R1–R3 均闭合，未发现新增产品缺陷或未授权扩围。本轮没有需要返工的代码项。代码复审不替代整票用户验收，票 49 继续 open。

**Standards：1 项 P3，非阻塞。** 迁移 10 的版本 9 升级测试在实现后补写，缺少实施前 RED，未遵循实施采用的 ub-mode 先失败后实现顺序。最终 GREEN 与 mr6/mr7 变异有效，不能追认此前 RED。票据已如实披露，继续保留即可，不为补造历史而返工。无新增运行时缺陷，无可选 smell 建议。

**Spec：新增实现缺陷 0、scope creep 0；原 1 项 P2 AC2 兼容未决已获得用户后续明确接受。** 独立报告原本指出 v7/v8/v9 重开不能复用旧身份。这一事实及其原评审结论保持不变；用户随后于本轮明确选择：

> 接受 v7／v8／v9 兼容例外，保留当前实现（推荐）

决定仅接受旧记录缺少卷身份时保留历史、重开新建 Project/Workspace、目前没有接回入口；不等于 AC2 原始承诺无例外达成，不是整票验收、其他剩余风险接受、关票或合并授权。决定详见 `user-compatibility-decision.json`。本次只在临时汇总中记录，未回写仓库票据。

## 修复核对

- R1：目录身份不再包含可被 touch 回拨的创建时间；当前项、重启、重开与 Run 受理使用卷 UUID＋对象编号。
- R2：真实 APFS 双卷用例覆盖同挂载路径换卷判为 Replaced、新建 B 登记及原卷重挂复用；exFAT/FAT 根和子目录拒绝符合用户已确认裁定。设备号仅用于本次读取的一致性核对。
- R3：持核心库锁后、SQL 写入前重新确认对象及可读性，返回最终读取的空/非空；移走、替换、变为不可读均不写入或切换。
- 迁移 10 只加列和索引，迁移 1–9 未修改；旧行、登记顺序、当前项和历史引用保留，不按当前目录补造旧卷身份。

## 验证与限制

复用最终 `pnpm check` 的 317 项通过结果：101 个输入及原始产物哈希与当前候选相符；两项 ignored 镜像用例的显式 GREEN 有 49 个匹配输入，均实际运行通过。旧 R3 单独 GREEN 对应较早代码，不能直接算作最终候选验证，其相关用例由最终 check 覆盖。本轮未重跑测试、变异、镜像或桌面流程。

仍保留：复制卷 UUID/对象号碰撞、HFS+ 编号回绕、APFS 文档承诺限度、三次读取期间设备号 ABA；最终读取与 SQLite 无共同事务；外接卷 TCC 属性读取及持锁授权窗响应性没有新原生验证。12 张旧截图只属于 1d6897fa。本次兼容接受不覆盖上述限制，不据此宣布 AC5 或整票验收完成。

最终代码到交付 HEAD 无产品差异，产品 diff --check 通过；工作区干净。父票 47 SHA-256 为 `30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564`，保持不变。本轮没有仓库写入、提交、推送、合并、关票或 GitHub 操作。

## 材料

- `candidate.json`、`source.diff`、`coordinator-audit.json`
- `standards-REPORT.md`、`standards-evidence-audit.json`、`standards-sdk-evidence.txt`
- `spec-spec-review.md`、`spec-identity.json`、`spec-evidence-audit-compact.json`、`spec-evidence-audit.json`、`spec-final-audit.json`
- `standards-sources.json`、`spec-sources.json` 记录独立材料来源、SHA-256 与逐字节复制核对。
- `user-compatibility-decision.json` 记录后续明确接受。原独立报告中的待接受状态保留为当时结论。

Standards：1 项，最高 P3（已披露流程偏差，非阻塞）；Spec：0 项未决发现，原 P2 兼容例外已由用户明确接受。
