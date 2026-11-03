# 票 49 Review-3 独立 Spec 复审

结论：本轮 R1、R2 的原始跨卷反例、R3 已闭合；未发现新增的确定实现缺陷或未授权扩围。整票 AC2 仍有 1 项既存兼容例外待用户接受，不能据此宣布票 49 全部通过或关闭。

## 固定对象与检查

- worktree：`/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`
- baseline：`065b043b37c7e63af068e06289a5b0e5f1f55d1c`
- HEAD：`386451bf51392d6c52b0e8239f6ba6a76090a4ab`
- 产品代码：`70b3533336dd2b21c97081b9fd0302945bc0d6e6`
- 固定 `source.diff` SHA-256：`90f409f886bc90082d6603b3ab9c58215cc38fd4a0ae1d2edd7e6b50eeec36f2`，与 `git diff BASE...HEAD -- apps crates packages` 原字节相同。
- 开始及完成时工作树均干净；代码提交到 HEAD 的产品、依赖、测试脚本与构建配置无差异。
- 只读仓库、只写本评审独有临时目录；没有运行产品测试、创建/挂载镜像、读取真实应用数据/凭证/Keychain、改 TCC、调用模型、提交、推送或写 GitHub。未读取本轮其他 reviewer 的结论。

## (a) Missing / partial

**P2 / 验收兼容例外，非本轮新增实现缺陷：v7/v8/v9 记录重开不沿用原 Workspace。**

- 规格：票 49 第 26 行「重复打开同一已登记目录复用既有身份」；父票 47 第 94 行「已登记真实路径切换而不重复创建」；票 49 第 178 行明确该兼容例外仍未获用户接受。
- 精确实现位置：`apps/desktop/src-tauri/src/store.rs:301`（迁移只增加未知新列）、`:338`（仅按路径＋新卷 UUID＋对象编号匹配）、`:346`（匹配不到即新建）。
- 触发：升级既有 v7/v8/v9 登记，再选择实际上未变的原目录。
- 实际结果：原记录保持 `Unverified`；重开建立新的 Project/Workspace；旧记录、当前项及历史引用不被改写，旧历史经 `list_workspaces` 只读保留，但没有接回入口。
- 证据：最终 check 中 `store::tests::upgrading_a_version_9_core_store_keeps_its_records_and_confirms_none_of_them` 通过；该测试直接断言旧当前项仍为 w1、Unverified、reused=false、新 Workspace、旧 v9 两列原值不变、新列 NULL、task 引用仍为 w1、schema=10。v7/v8 行为是既存例外，本轮扩展到 v9。
- 判断：在缺少旧卷信息时不补造身份是正确安全默认；这不等于 AC2 已满足。应保留当前行为及说明，交用户作兼容接受决定；不能擅自回填，也不因评审要求自行扩建重新定位。严重度体现验收阻塞，不是要求推翻该安全默认。

## (b) Scope creep

无新增发现。exFAT/FAT 与网络卷拒绝打开已由用户明确裁定，APFS/HFS+（包括外接卷根）继续支持；新拒绝原因及前端说明是该决定的必要表达。迁移 10 只增两列和唯一索引，未改迁移 1–9，没有重写历史或整合主仓票 48。

## (c) Wrong behavior

未发现本轮新增确定缺陷。以下修复与指定触发一致：

- R1：`crates/platform/src/macos.rs:104` 从卷 UUID＋对象编号形成身份，不再包含 birthtime；`workspace.rs` 的 current、最终确认与 Run 受理均比较登记身份。真实 `touch -t` 测试保留 inode/dev、证实 birthtime 已变，再断言 current、重启、reopen 与 Run 均正常。无靠放宽身份核对来掩盖问题。
- R2：平台以 UUID 区分同号对象，设备号只核对本次三次读取的一致性；APFS 两个卷根同号/同创建时间的实际镜像用例断言 B 为 Replaced，新建 B 身份，A 重挂后回到原身份。拒绝 exFAT/FAT 根及子目录时不新建任何记录、不改变当前项。这里只证明不同 UUID 的卷，不声称能识别复制 UUID 的卷。
- R3：`apps/desktop/src-tauri/src/workspace.rs:258–265` 在核心库锁后、SQL 写入前调用 `usable`，重新确认当前对象并 `read_dir` 获取此刻 empty；确认失败不写库/不切换。真实 `Workbench::open` 的 future 在 check 完成后被暂停，随后 chmod 000 或加入文件，再恢复至 save；最终测试分别断言拒绝/当前项保持以及 empty=false。没有把 check 的旧 empty 带到结果。
- F2/F4 保持闭合：生产只读历史登记路径仍存在，未被本轮替换；记录入口与本轮材料明确区分旧截图、旧失败、无效运行及最终候选。

## 已有验证的适用性

`evidence-audit-compact.json` 保存逐项输入与产物校验结果。

- `pnpm-check-70b35333`：101 个输入与当前 HEAD 完全一致，输入前后相同，原始 plan/stdout/stderr 哈希全部一致，exit 0/PASS。stdout 汇总 317 个通过；R1/R3/v9 迁移同名用例均实际出现为 `ok`，不能只凭命令退出码推算覆盖。
- `green-r2-volumes`：49 个输入与当前 HEAD 完全一致；2 个 ignored 用例显式运行、2 passed/0 ignored；原始产物哈希一致。
- `green-r1-r2-identity`、`green-platform-identity`：输入与当前 HEAD 相同，分别 72/11 passed。`manual-mutants/volumes-baseline` 也与当前 HEAD 相同、2 passed。
- 较早的 `green-r3-unreadable-before-save` 有 9 个后来变化的输入，不作为最终候选的独立 GREEN；最终 pnpm check 和身份 GREEN 已运行其相关用例，覆盖由最终证据承担。
- 未重复全量检查/镜像实验。迁移测试后补、无 RED 的历史说明保留；这不是功能失败的证据，也不追认它为先失败的 TDD。

## 身份与原生验证风险的独立判断

1. **不把卷能力位等同于永不复用。** 本地 macOS SDK `sys/attr.h:142` 对 `VOL_CAP_FMT_PERSISTENTOBJECTIDS` 的承诺是跨卸载/重挂保持及按 ID 寻址；没有承诺删除后永不复用。因此产品采用格式名单有依据，不能仅用 capability 位接受 exFAT/FAT/网络卷。
2. **HFS+ 回绕是实际格式边界。** Apple TN1150 明确允许 CNID 在 32 位耗尽后回绕复用；当前两字段身份不能识别同路径发生的该类复用。这是已披露且未处理的边界；我不将其写成永不误认或用户已接受。现行任务已确认 HFS+ 支持，本次未发现普通目录变更触发该条件的证据，不把这个已披露格式边界另计为新增代码缺陷。来源：[Apple TN1150](https://developer.apple.com/library/archive/technotes/tn/tn1150.html)。
3. **APFS 分配说明没有加强为永不复用证明。** 官方参考的 `apfs_next_obj_id` 仅描述下一个对象编号；本次复用实际镜像的删除重建/重挂证据，保留文档承诺的限度。来源：[Apple File System Reference](https://developer.apple.com/support/downloads/Apple-File-System-Reference.pdf)，第 55 页。
4. **逐字节复制卷的 UUID＋对象号碰撞仍未解决。** 如果复制体保留两值并占同路径，当前代码必然沿用；这影响“任意替换都能识别”的更强主张。R2 的两份不同 UUID 卷反例已修复，不代表该边界已解决。当前任务指定的两字段模型本身没有区分信息，本次不擅自引入设备持久标识、项目标识文件或卷重写方案，也不把披露改写成风险接受。
5. **最终确认范围没有被夸大。** filesystem 与 SQLite 不共同原子、确认后变化靠下次读取反映，符合本轮明确边界；不要求文件监听或跨系统原子提交。
6. **TCC 仍需原生证据。** 读取卷根属性在可移动卷 TCC 下的实际行为、持核心库锁时发生权限提示的响应性未做实机验证。没有证据证明必定失败，所以不写成确定缺陷；也不以旧版 12 张截图覆盖本轮 API 和最终读取位置变化。票 49 AC5 及本轮原生限制仍须在交付/用户验收时保留。

Spec 总计：新增实现缺陷 0、scope creep 0；既存验收未决 1（P2，旧记录 AC2 兼容例外）。本报告不代表整票验收、TCC 实机通过或授权关闭。
