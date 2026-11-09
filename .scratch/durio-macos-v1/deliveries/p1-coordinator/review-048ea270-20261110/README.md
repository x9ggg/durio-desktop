# 候选 048ea270 的独立两轴复审与处置（2026-11-10）

评审者：Claude Code（Fable 5.1）协调者，两名 fresh 子 agent 分别只读 Standards 与 Spec 轴，互不见对方上下文。比较基点 `fa714c1b`（上一轮交接点，也是 merge-base），HEAD `1ee2fa12`；产品候选 `048ea270`，`048ea270..1ee2fa12` 非 `.scratch/` 差异为空。本轮 104 个提交，产品代码 68 个文件（+3800／−467）。未运行测试、构建或原生操作；未推送、未写 GitHub。

原文逐字节保存：[STANDARDS.md](STANDARDS.md)、[SPEC.md](SPEC.md)；协调者独立只读核对见 [FACTS.md](FACTS.md)。`SHA256SUMS` 覆盖本目录三份原文与本文件之外的全部文件。

## 结论

两轴都没有阻断级缺陷。Standards 1 条硬违规（测试命名未用术语表词）与 9 条判断题；Spec 3 条保守方向的偏差与 1 条遗留观察。没有发现范围蔓延，没有发现把语义不同的命令判为相同的路径。

## 处置（用户 2026-11-10 裁定「都按你建议」）

| 发现 | 处置 |
| --- | --- |
| Standards #1 测试命名未用 GLOSSARY 术语（restore/tests/provenance.rs、restoreView.test.ts） | 已接受偏差，不重开 048ea270；跟进票 [83](../../../issues/83-glossary-test-naming.md) |
| Standards #2 `DiskPhase`、`Endpoint` 等新概念不在 GLOSSARY | 同上，并入 83 |
| Standards #3–#10 判断题 | 记录，不处置 |
| Spec #1 命令比较遇 `$(`、反引号、`${`、`$'`、`<<`、`#` 后逐字比较，比 67:45／68:45「只归一空白」更保守 | 已接受偏差：只会漏记证据，不产生假证据；记入 67、68 Comments |
| Spec #2 `check_base_url` 不拒绝查询串与片段，`target()` 会拼出 `/v1?k=1/responses` | 协调者复核代码：用途与目标同源，「用途相同⇒目标相同」仍成立，缺口是保存时的边界校验。已接受偏差；跟进票 [82](../../../issues/82-base-url-reject-query-fragment.md) |
| Spec #3 无法判龄的诊断行以文件 mtime 为上限，活动日志每写一次刷新 mtime | 已接受偏差：现有写入方都带时间，只影响残行；记入 74 Comments |
| Spec #4 Go to Folder 按 Return 关闭整个保存面板、导出静默返回 | 跟进票 [78](../../../issues/78-export-cancel-notice.md) |

## 其他待决项的处置

- 疑似缺陷「`open -a` 切换 Workspace 后发送区仍显示旧 Task」：静态核对见 FACTS.md。宿主在 `store/turns.rs` 比较 Task 所属 Workspace，不等则拒收 `TaskElsewhere`（`store/turns/tests.rs:158` 有行为测试），消息不会发到错的 Workspace；缺陷是 RunsPanel 的 `task` 状态不随 Workspace 切换重置。不先复现，作为 UI 小修开票 [77](../../../issues/77-composer-task-follows-workspace.md)，不阻塞 47／76。
- 四个旧问题：窄宽「重命名（自 …）」溢出与「字节」拆行 → [79](../../../issues/79-review-narrow-layout.md)；降级实例退出残留 `activate.sock` → [80](../../../issues/80-degraded-activate-sock-cleanup.md)；`run.status_detail` 存 relay 原始 JSON → [81](../../../issues/81-status-detail-relay-json.md)。
- `76-final-2026-11-09/manual/r5/offline-try1-noaction/` 约 325 张 0.5 MB 截图：保留，不改写历史。它只在本地分支，`origin` 只有 `22298882`；首次 push 前若要去掉，需用户另行明确授权一次性重写。
- 47／76 阶段判定：在 048ea270 上逐行绑定判定，见 [76 阶段判定](../../76-stage-judgment-2026-11-10/README.md)。
- 不再使用的 Durio Dev 自签证书由用户自行处理；`security find-identity -v -p codesigning` 只列出两个 Apple Development 身份，文件仍在 `~/Documents/Durio-handoffs/2026-11-09/`。
