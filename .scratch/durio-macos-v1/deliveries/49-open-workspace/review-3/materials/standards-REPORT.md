# 票 49 Review-3：独立 Standards 复审

候选：`065b043b37c7e63af068e06289a5b0e5f1f55d1c → 386451bf51392d6c52b0e8239f6ba6a76090a4ab`；产品代码 `70b3533336dd2b21c97081b9fd0302945bc0d6e6`。worktree `/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop`。固定 source.diff SHA-256 `90f409f886bc90082d6603b3ab9c58215cc38fd4a0ae1d2edd7e6b50eeec36f2`，与 Git 中本轮 12 个源码文件的差异逐字节一致；开始及结束 HEAD 相同、工作区干净。

## 结论

未发现本轮新增的运行时缺陷或需要阻塞修复的 Standards 问题。保留 1 项已披露的 P3 流程偏差；可选 smell 建议 0。这里只评 Standards，未读取另一位本轮 reviewer 的结论，不替代 Spec 结论、用户验收或旧记录兼容例外的接受。

## 文档规则偏差

**S1 / P3 / 已披露的 TDD 顺序偏差。** `apps/desktop/src-tauri/src/store.rs:301–305` 的迁移 10 与 `:771` 的版本 9 升级测试，票 49 `:180` 明确说明后者在迁移写好后才补、没有 RED。用户本轮调用的 `/Users/nineofour/.codex/skills/ub-mode/SKILL.md:31–33` 要求先写失败测试、看到预期失败再修改实现；这项迁移回归的新增验证没有遵循该顺序。最终 GREEN 与 mr6/mr7 变异证明现在的断言能捕捉对应错误，但不能追认实施前的 RED。此项不是运行时故障，也不建议为“补证”重复改动或伪造过去；继续保留已披露偏差，后续行为变更先建立真实 RED。

## 已核对的关键路径

- `crates/platform/src/macos.rs:107–133,175–213`：本机 SDK 的 getattrlist(2) 明确按 4 字节对齐、按属性顺序返回，`ATTR_CMN_DEVID` 为 `dev_t`、`ATTR_VOL_UUID` 为 16 字节 UUID；当前 `VolumeAttributes` 的 length/dev/uuid 顺序与 24 字节形状匹配。SDK 与锁定 `libc 0.2.191` 的 fsid_t 都是两个 i32；statfs 通过 libc 声明使用本机布局。错误返回后不读取未初始化 statfs；属性缓冲初始化为零，缺 UUID 保守拒绝。设备号只用于读取一致性，不写入持久身份。SDK 摘录与原文件哈希在 sdk-evidence.txt。
- `store.rs:294–305,331–349,438–483`：只追加两列与唯一索引；没有改写迁移 1–9、删除旧列或按当前路径补造旧身份。新旧记录的 NULL、Blob 与对象编号按位往返规则一致；旧唯一约束包含 NULL，不阻止新的登记。迁移沿用已有整体事务。最终测试包含版本 9 原值、顺序、当前项及 task 引用保留。
- `workspace.rs:131–158,254–265`：写库前取得核心库锁后调用与 current/Run 相同的 usable，复核对象身份，再读取目录；读取失败不执行 open_workspace。返回空/非空来自最终读取，不再沿用初次 check 的值。
- 弱身份卷的拒绝原因由 Rust 协议同步到生成的 TS，界面提供可读说明；这符合用户已经确认的 APFS/HFS+ 支持范围裁定。
- ADR 0001 的宿主唯一写入权威与事务边界未被绕过，ADR 0002 不因该身份修复新增别名扫描、执行卷或不同安全声明。没有值得单列的 Fowler smell；局部 tuple 与平台辅助函数清晰、仅一个当前职责，不建议为指标添加抽象。

## 可复用的验证

`pnpm-check-70b35333` 的 101 项输入与当前文件全部相符，输入在检查期间未变；plan/stdout/stderr 原始字节哈希全部相符，exit 0 / PASS。最终 stdout 明确包含 R3 不可读、最新空/非空及版本 9 升级用例通过；记录的 317 项通过可复用。

`green-r2-volumes`、`green-platform-identity` 及 `manual-mutants/volumes-baseline` 的各 49 项输入与当前文件全部相符，原始产物哈希相符；两个 ignored 镜像用例的显式运行确实 PASS。旧 `green-r3-unreadable-before-save` 输入已被后续修复替代，不单独冒充最终候选验证，其关键用例由最终 check 覆盖。详见 evidence-audit.json。

本次只做源码、规范、SDK 与已有证据审计，没有运行新的全量测试、变异或镜像实验，没有改仓库、提交、推送、合并、关票或写 GitHub。

## 未覆盖与待接受边界

- v7/v8/v9 没有卷身份的旧记录保留为 Unverified；重开建立新 Workspace，尚无接回入口。实现采取保守默认，但 AC2 兼容例外仍需用户明确接受。
- 完整克隆卷若保留 UUID/object 并挂到原路径，会复用旧 Workspace；HFS+ 编号回绕、APFS 文档没有逐字承诺永不复用、读取期间设备号 ABA 仍是已披露限制。本轮没有新增能推翻方案的触发证据；披露本身不构成用户接受。
- 本轮没有验证真实 TCC、可移动卷根属性授权、持 DB 锁期间再次弹授权窗或原生 bundle 界面；不把未测试本身当具体缺陷，也不宣称已验收。已有照片只属于早期候选。
- usable 不是文件系统与 SQLite 的共同事务；最终读取之后的替换/权限变化依赖下一次读取反映，不能据本轮验证声称消除了所有 TOCTOU。

汇总：Standards 新增实现缺陷 0，已披露流程偏差 1（P3），可选 smell 0；Spec 未在本报告裁定。
