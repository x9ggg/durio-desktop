# P1 已实现切片：独立 Standards 评审

结论：**有阻塞**。以下 10 项是固定候选中可由源代码确定的违反契约或产品缺陷；另列 1 项可选 smell。优先修复恢复的越界写、终端的错误 Workspace 派发、Verification 的宿主越界读取、最终发送的凭证轮换窗口和虚假通过。此评审不判 74/76 最终验收。

- 候选 `7dfd0a07cd7c141468e624babb418bc1c058b5ee`，tree `faeb9686915a6f4af004a1e02164dcfde173f040`；基线及 merge-base `d8b8edea90d00fb3d0e80d0d73abc29419759fe7`。
- 只读工作树 `/Users/nineofour/.codex/worktrees/durio-p1-73-window-quit/Durio-desktop`。下方路径与一基行号均以该树为准（技能除外）。范围 P1 50–73、75 和 74 已交付资源切片。以三点 diff 和候选日志覆盖 283 个非 `.scratch` 路径的变更清单，按副作用、身份、持久化与证据风险抽查入口和依赖；未逐字审阅自动生成协议、所有测试及数万份历史归档。
- 适用：`AGENTS.md`、`docs/agents/{testing,domain,research,issue-tracker,triage-labels}.md`、`GLOSSARY.md`、适用 ADR、`/Users/nineofour/.codex/skills/ub-mode/SKILL.md`。行为标准按票 40 收口、47 父规格及责任票裁定；不恢复别名扫描、受控出口、VM、无障碍或数值预算旧要求。P1 票路径均为 `.scratch/durio-macos-v1/issues/`。

## 阻塞：已确认的契约违背

1. **[P1] 旧 Change Batch 恢复越过登记的 Workspace 根，且版本摘要不能防同名对象替换（62/63）。** `apps/desktop/src-tauri/src/restore.rs:217–239` 取登记身份却只喂给 `WriteScope`（`write_lease.rs:35–41` 只比较两个申请），不走 `workspace.rs:148–166` 已有真实根核对。`review.rs:591–608` 只 lstat 根以下的分量，不核对根本身；`review.rs:141–153,196–210,273–295` 的查看、接受也读错误磁盘。触发：完成 A 创建 `made.txt` 的批次；外部移走 A、在旧路径放不同目录或指向 B 的 symlink，B 有字节相同的 `made.txt`；旧批次拒绝经 `restore.rs:311–322,442–451,635–639` 删除 B 的文件并可报 Restored。UI `ReviewPanel.tsx:62–80` 仍按 Workspace ID 读取（`runView.ts:200–202` 不因根不可用清空 ID）。即使不换根，同名空目录被另一个空目录替换也会误删，因为 `crates/protocol/src/app.rs:2149–2168` 的目录版本只有类型，文件版本只有内容与大小。标准：票 09 §恢复第 2/3 条（`09-file-git-recovery.md:93–97`）、`63-checkpoint-restore.md:26–28`、ub-mode Boundary Discipline。回归：真实 Restore 入口中分别替换根、替换同内容对象，断言不动新目录/文件并报告无法确认；保留历史基线可读。结果捕获调用者也应在复用根校验时一并核对。

2. **[P1] CleanOnly 会跟随恢复失败的父链接向 Workspace 外写入（63）。** `apps/desktop/src-tauri/src/restore.rs:281–294,499–509` 先固定“计划重建”的父集合，再把父项改成冲突，子项仍依赖它。基线 `locked/sub/file.txt`，Run 把 `sub` 目录换为指向兄弟 B 的链接，收束后外部把 `locked` 改成 `0555`。`locked/sub` 得到 NotWritable，`locked/sub/file.txt` 却跳过父核对；CleanOnly 执行子项时 `review.rs:591–608` 对 symlink 父报告 Absent，等于批次删除结果。随后 `restore.rs:442–451,593–608` 用普通路径写入，内核跟随父链接，B 上同名文件甚至可被覆盖；事后 Unknown 无法撤回写入。标准：票 09 `93–98`、63 `26–30`、ub-mode Boundary Discipline。回归：现有 Restore 夹具内用合成兄弟 B 作为 guard，父项冲突、子项不得越界写。校验父项实际成功和写入所使用的父路径身份；根修复不能覆盖这条。

3. **[P1] 重启没有把最终派发绑定旧实例和会话的 Workspace（64）。** `apps/desktop/src-tauri/src/terminal.rs:301–317,348–371` 复用旧会话命令，但等待收束及异步握手后 `prepare:729–745` 读取“当前” Workspace 的目录及规则，`launch:779–785` 在该目录启动。A 点击重启、收束中切至 B 时，命令在 B 用 B 的授权执行，`store/terminals.rs:296–312` 却仍把实例写入 A 的会话；B 列表按 Workspace 过滤看不见它（`terminal.rs:643–651`）。另一顺序：两次重启都在原实例已收束但新握手未返回时读到同一个旧实例；最终受理虽串行，却无条件分别插入、启动，列表只显示最后一个（`store/terminals.rs:221–228`、`242–246`）；`terminal.rs:868–878` 按 live 表仍会接受被隐藏的先前新实例输入。标准：票 10 `10-execution-lifecycle.md:122–127`、64 `64-interactive-terminal.md:27–29`、ub-mode Separate Before Serializing Shared State。回归：用真实终端实例和合成相对路径文件，分别钉住切换 Workspace 及两次握手竞争；只允许原授权目录的实例且不会出现隐藏旧实例。新建终端的 `prepare` 也应固定提交时的 Workspace。

4. **[P1] 最终发送与凭证轮换之间未建立顺序（70）。** `apps/desktop/src-tauri/src/relay.rs:561–578` 读取旧凭证，之后还有请求脱敏与 Blob I/O（`764–776`）。此时 `model_settings.rs:89–108` 可完成同引用的轮换和保存。`relay.rs:789–807` 的最终发送判定只验服务状态和端点，`820–827` 仍发旧密钥；重试 `707–722` 同样先读后判。现有轮换用例在请求之间换密钥，`BeforeDecision` 探针在读取之前。标准：`70-model-send-policy.md:27–31`、`15-model-services.md:123,130–132,205`，及 `docs/agents/testing.md:92` 的真实来源及最终派发两序（Q4 放宽的是时限，不是该竞争）。回归：把真实 relay 请求钉在内存凭证读取后/最终判定前，同名轮换完成后再放行；假上游按 Authorization 精确判旧/新，不用真实 Keychain。轮换赢时不得发旧凭证，派发赢时继续保留原 Attempt。

5. **[P1] 不同 shell 命令被当作同一必需检查（67/68）。** `apps/desktop/src-tauri/src/verification/plan.rs:628–640` 的 `split_whitespace().join(" ")` 连引号内部的空格/换行也压平；`verification/judge.rs:41–66,291–314` 用同一比较复用。将必需方法设为 `node --test 'spec/required  suite.test.mjs'`，运行另一份单空格路径的简单通过用例，实际命令与目标不同却能产出该必需条目的 Passed；随后改变计划中有语义的空白也不会使旧证据失效。真实命令确实保留在 `store/verification.rs:122–129`，可以精确比较。标准：`12-verification.md:71,82,103–105`、`67-verification-plan.md:28`、`68-verification-and-bounded-repair.md:26–27`。回归：两个不同且仅引号内空格有别的命令，通过 Pi→bash→Verification，断言没有替代必需证据；匹配采取保守的精确身份。

6. **[P1] 带 skip 的补充证据升为必需后被直接判过（68）。** `apps/desktop/src-tauri/src/verification/outcome.rs:133–140` 保存补充测试的 `Passed { counts }`，其中 `skipped>0` 可以成立；用户把同 key 同命令升为必需后，`verification/judge.rs:41–66,235–245,291–314` 未复核当前必需性，继承旧 Passed 却套上当前 Required，`209–224` 可使整体变 Passed。标准：票 12 `67,89,103–105`、68 `26–27`。回归：检查带 skip 时为补充，再经真实 `adjust` 提升，同样输入/方法，旧历史保持，当前必需项应未验证。

7. **[P1] Verification 清单经宿主权限跟随链接、没有读界限（67）。** `apps/desktop/src-tauri/src/verification/inputs.rs:23–42` 重用快速打开枚举，而 `project_files.rs:435–462` 明确包含 symlink，由编辑器打开时另核验；清单却直接 `std::fs::read(root.join(path))`。导入正常 Workspace，里面有到兄弟目录或禁区文件的链接，开始检查或有计划的 VerifyReport 读回（`verification.rs:136–137,386–407`）时宿主越过授权对象读取并把外部内容摘要作为被测输入；设备链接（例如 `/dev/zero`）可无界读，FIFO 链接可卡住。标准：票 47 `47-p1-create-and-run.md:98,154–156`、票 22 `22-project-workbench.md:174`、票 12 `71,82`、ub-mode Boundary Discipline。回归只需安全的合成外部常规文件链接；断言外部内容/摘要未进入清单并保留不可验证原因。拒绝/显式标记不可核验链接与特殊对象，读大小上限不要靠路径声明。无需碰真实设备、凭证或项目数据。

8. **[P2] 已使用的价格／汇率版本会被同毫秒的新修订覆盖（75）。** `apps/desktop/src-tauri/src/store/runs.rs:252–257` 存储毫秒 `sent_at`，`prices.rs:37–62` 允许修订 `effective_at==saved_at`，`costView.ts:37–42,49–66,84–92` 选择时间不晚于发送的最高版本。如果已有 v1、发送在 t，v2 紧接保存仍在 t，则读回旧 Attempt 改用 v2；`prices.rs:69–90` 的汇率先取 `saved_at` 后拿核心库锁，等待锁期间甚至有跨毫秒窗口。标准：票 75 `75-usage-cost-and-results.md:120–123`、`deliveries/75-usage-cost-and-results/design-question.md:28–32,52–57` 的 Q3 不重估。回归：构造相同毫秒但写入顺序确定的 Attempt 与 v2，锁前采时分别覆盖汇率。以可靠的发送/修订顺序或固定依据区分先后，保留允许首版历史补缺的既定行为。

9. **[P2] 空的资源候选能获校验通过（74 已实现资源切片）。** `scripts/tier-a/stage.ts:55–60,182–186,214` 只比较自描述列表。新空目录仅含 `resource-manifest.json`，内容 `{"schemaVersion":1,"files":[]}` 即成功，没有随包运行时、Gateway、监督器或前端。`95–100` 的 Gateway 验证只查元数据中的 entrypoint 字符串也不要求入口实际存在；给两个空子目录与空清单可进入 staging。标准：票 74 `74-tier-a-development-build.md:25`、`deliveries/74-tier-a-development-build/implementation-20261106/RESULT.md:9` 已实现「完整清单、拒绝缺失」、ub-mode Boundary Discipline。回归：既有 stage fixture 分别拒绝只有自描述 manifest 的输出、未实际包含入口的 Gateway 输入，正常完整候选继续校验。不是尚待做的 Host 启动/签名验收缺口。

10. **[P2] 下载校验发生在已跟随现有临时链接写入之后（74 已实现资源切片）。** `scripts/tier-a/runtimeAssets.ts:101–104,143–155` 选固定 `${path}.download`，curl 输出先打开并截断目标，之后 `verifyFile:42–47` 才发现非 regular；`discardTemporary` 删临时链接，不能撤回对旁边文件的覆盖。已有有效 Codex 缓存而 NOTICE 缺失，预先将 `NOTICE.download` 链到 cache 外的合成 sentinel，正常 fetch 可触发。`167–179` 的 provenance 固定名同样直接覆盖链接目标。标准：当前 AGENTS 保留已有未提交工作；ub-mode Boundary Discipline 与 Make Operations Idempotent。回归用 `runtimeInstall.test.ts` 现有受控 transport、合成相邻 guard，断言原文件不动；用独有临时目录和替换路径处理文件，不提前通过可冲突名字写入。

## 可选 smell（判断，不阻塞）

- **可能的 Feature Envy / 重复宽查询**：`apps/desktop/src-tauri/src/host/quit.rs:140–174,185–198`，`store.run_detail(&run.id)` 与 `store.run_detail(&captured.run_id)`。先为每个历史 Run 读取完整 Trace 视图，随后每轮对同一 Run 的每个捕获 Tool/Attempt 又读整份 detail（`host.rs:425–454`，持单库 mutex）；活跃资源集中在一个长 Run 时，历史越长，每次刷新越重，且 Quit 依赖了大量不会展示的领域数据。若处理该处，可将窄的退出状态投影放到 CoreStore 查询并按 Run 每轮只取一次；不以任何响应时长做本次门槛。

## 证据范围和操作

- 按 `docs/agents/testing.md:7,58,74–76,92` 复用适用既有结果，核对报告的首失败、作用范围和局限；不把覆盖率或正常 hook 代替上述失败顺序。按责任票 Delivery/Closeout 回读相关机制，核对 P1 汇总与 D73 `RESULT.md`、`QUALITY.md`、`LOG.md`、`LOCAL-EVIDENCE.json` 入口。现有 `28ef9f08` 正常 hook PASS：Desktop 402、Gateway 48、夹具 125、Rust 982，25 ignored；该提交到候选无非 `.scratch` 差异。D73 质量报告的 221 个新增/改动 Rust 函数 <10（最高 9.1）；24 个同字节旧高值保留，有限变异结果未被当作全量杀死。
- 73 q2/q3 是 NoCredentials、未签名、隔离数据原生结果；关窗活资源和同实例重开分别保留，不合并成同一次活态重开；Dock 点按未观察。74 未做的 Host 五步/首启、单实例及稳定签名接受和 76 真实固定样本/18 行不算当前缺陷。按本地证据索引保留大件原位置，不将其算成漏跟踪产品文件。
- 本次只查候选树与资料、追踪入口到实际副作用、报告静态失败序列。未运行测试、构建、夹具、原生 GUI 或诊断；未访问远端、默认开发数据、真实 Provider/Keychain、签名或 TCC；未写仓库、票据或 target。

Standards：10 项已确认缺陷，最高 P1（跨 Workspace 写入/错目录派发、凭证和 Verification 边界）。可选 1 项；Spec 轴由其他 reviewer 判定。
