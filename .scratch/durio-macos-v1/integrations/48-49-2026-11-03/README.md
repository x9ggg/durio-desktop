# 票 48／49 本地整合与票 49 验收准备

当前状态：用户已明确接受交付候选 `f97abc15`（代码 `495c27f0`），票 49 已按披露边界本地关闭；详见文末接受记录。以下来源、计划及交付过程保留原时点表述。

日期：2026-11-03。范围：将票 48「升级数据前自动快照」与票 49「打开目录进入工作台」的已复审成果组合为一个可验收候选。

- 分支：`codex/p1-48-49-integration`
- worktree：`/Users/nineofour/.codex/worktrees/durio-p1-48-49-integration/Durio-desktop`
- 票 48 来源：`1450807e15a7456135d067c8da3950bfccb99e9a`；已接受代码 `5824968c5779a53f463d4c25239fa986547067fc`，保持 closed/completed。
- 票 49 来源：`6b505dc56f1689fc3a6f9d318eda68c649bc262a`；复审代码 `70b3533336dd2b21c97081b9fd0302945bc0d6e6`，保持 open、待整票用户验收；v7/v8/v9 兼容例外已接受。
- 共同基线：`4baa82412797321b0add237dc810fd04f10f364b`。

用户授权本地整合、验证、验收准备及本地提交；不推送、不合并主线、不启动票 50，完成后交用户验收。原两个工作区与父票 47 保持不变。

## 整合方式

从票 48 固定 HEAD 新建独立 worktree，将票 49 固定 HEAD 合入本整合分支。产品文件自动合并；README/SYNC 的冲突分别保留两票历史及当前状态。没有为整合额外修改产品逻辑或迁移编号。初始身份及首次 merge 原始输出保存在 `initial/`。

## 验证计划

1. 核对两票产品差异的组合、生成协议与旧迁移保留；源归档按来源哈希保留。
2. 通过项目 pre-commit 的 `pnpm check` 完成组合候选全量检查，原始输出用 `check:evidence` 保存；不在 hook 前重复运行同一套检查。
3. 两项 ignored 卷测试检查是否可复用已验证输入；有实际变化则显式运行。
4. 对组合候选及必要整合差异进行独立 Standards/Spec 核对，复用各票已闭合结论。
5. 准备隔离数据区的桌面构建、启动入口、验收步骤与证据索引；不读取真实应用数据库、凭证或调用真实模型，不重置 TCC，不把准备工作写成用户验收完成。

上述为执行前计划；实际结果与限制见下方交付结果。

## 首次整合检查与夹具适配

首次提交 hook 的全量检查未通过：宿主 184 passed／6 failed／5 ignored，6 个失败都发生在票 48 的 `p0_store` 测试夹具执行迁移 9 时，报 `FOREIGN KEY constraint failed`，尚未进入各自验证行为。原始输出见 `checks/merge-commit-check/`。首次编译产生了 4 个 Tauri `gen/schemas` 文件，原计划对 apps 整目录快照因此返回 `SOURCE_CHANGED`；不将该判定追认为 RED。

随后 `checks/fixture-red/` 在明确源码输入上复现同一 6 项失败，输入前后一致。仅修正测试夹具：将 P0 之后的迁移放进一个事务，与生产迁移的延迟外键检查边界一致，并保留原用例和断言；产品迁移逻辑未改。重试完整检查的输入改为明确的受 Git 跟踪源码／配置，排除自动生成的 Tauri schema。原失败与无效证据均保留。

第一次夹具修复后的运行（`checks/fixture-green/`，19 passed／1 failed／2 ignored）进一步暴露原损坏版本夹具把“翻转当前版本最高位”与写死的 v7 负数断言混用；schema 到 10 后得到 -2147483638。现仅将损坏字段固定写成原用例断言的 -2147483641，保留全部行为断言，使输入不随 CURRENT 漂移。中间失败原样保留。

## 交付结果

整合代码提交：`495c27f0c1381e58febd4f5a1426d4178891d503`（双亲分别为 `1450807e`、`6b505dc5`）；后续提交仅记录、证据与验收启动器。唯一超出双方自动合并的源码变化是 `store/startup/tests.rs` 两处夹具适配；产品逻辑与迁移编号未另改。

| 项目 | 实际结果与证据 |
| --- | --- |
| 夹具回归 | 6 项既有失败用例稳定 RED；中间 19 passed／1 failed 原样保留；最终相关启动套件 20 passed／2 ignored（`checks/fixture-green-2/`） |
| 项目全量检查 | 提交 hook 的 `pnpm check` exit 0；Rust 218＋Node 113＝331 passed。`checks/merge-commit-check-2/receipt.json` 仍为 SOURCE_CHANGED，因为被包裹的 git commit 改变 HEAD；[补充审计](checks/merge-commit-check-2-audit.json)与两路独立审计证明 98 个输入前后／最终候选一致、原始产物哈希一致。保留工具原判，不改写为 PASS，也不因纯记录阶段重跑 |
| 显式镜像 | 输入有 7 处变化，重新运行两个 ignored 用例，2 passed；`checks/volumes-green/receipt.json` 为 PASS |
| 构建 | 监督器与 ad-hoc 验收 bundle 构建 PASS；补入同候选监督器并重签／verify，见 `acceptance/packaging.json` |
| 独立复审 | [Standards](reviews/standards/REPORT.md) 0 项硬违规／缺陷／smell；[Spec](reviews/spec/REPORT.md) 0 项新增发现。8 份材料原字节归档，来源见 `reviews/SOURCE-SHA256.json` |
| 原生冒烟 | 新库 v10、Gateway 连接、空目录打开、取消保留当前项、同目录重开复用、根卷拒绝、正常退出与重启保持身份；6 张截图及 AX 见 `acceptance/native/`。最终合成库 1 Project／1 Workspace、0 Run／Session／Task，退出标记清空、无剩余 socket |
| 用户验收入口 | [启动验收.command](acceptance/启动验收.command)；[验收说明](acceptance/README.md)。独立用户数据区尚未建立核心库，与冒烟数据区分开。启动时核对来源和二进制哈希 |

当前界面冒烟仅适用于本次 bundle 与 `acceptance/build-manifest.json` 的身份，不覆盖历史截图，也不替代用户接受。外接卷 TCC 属性读取、持锁授权窗响应性及稳定签名仍未验证；旧卷身份边界继续保留。本次为 repo 支持的开发验收包，不宣称票 74 或 P1 整体验收完成。

票 48 保持已接受关闭；票 49 保持 open，完成后交用户验收；父票 47、票 50 与两个原工作区未改。不推送、不合并主线、不写 GitHub。

## 用户接受与本地关闭

2026-11-03，用户明确接受 `f97abc15e5da99888b39c47c2acbd944107b7d06`，按已披露边界关闭票 49，允许本地提交，不推送、不合并主线、不启动票 50。产品代码保持 `495c27f0`；本次只回写记录，不改构建、测试或原始证据。票 48／49 现在均为本地 closed/completed。详细接受范围与未验证项只在[票 49 Closeout record](../../issues/49-open-workspace.md#closeout-record)维护；[acceptance.json](closeout/acceptance.json)保存本次明确指令。
