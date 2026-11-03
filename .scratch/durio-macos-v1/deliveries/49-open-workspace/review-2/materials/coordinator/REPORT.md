# 票 49 review-2 汇总

固定范围：edae5e186b1699a669bb1f708f6d778b87317b44 → 065b043b37c7e63af068e06289a5b0e5f1f55d1c。
产品代码：ff1ca78e9d54daa7a2ba46750f0dcbd728836c6f。
Worktree：/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop；分支codex/p1-49-open-workspace。
独立Standards/Spec分别以新上下文审查；协调者另做跨卷探针，Spec reviewer随后只提供冻结生产CLI构建，跨卷执行由协调者完成。独立报告与联合补充证据明确区分。

## 结论

3项P2可证产品缺陷：F1存在同对象被误认替换、不同卷被误认同对象两类反例；F3漏掉写库前权限失效。F2生产只读查询、F4文档修正已闭合。未发现新的迁移9关系丢失或额外smell。
独立Standards 1项P2；独立Spec 1项P2；协调补充1项P2，去重合计3项。另有旧记录AC2兼容例外待用户明确接受，不把它算成必须无条件改代码的缺陷。

## R1 / P2：同一目录修改时间即被误认替换（独立Spec）

位置：crates/platform/src/macos.rs:110-113；影响workspace.rs的still_registered及store.rs的复用查询。
对真实目录执行touch -t 202001010000，仅修改时间。一直持有的目录fd、路径inode和设备号前后相同，证明对象未变；macOS却回拨birthtime。生产current()返回Replaced，重开reused=false并建立新Workspace/Project。
违反票49 AC2同目录复用。创建时间可变，不能单凭其变化断言目录对象已替换；也不能简单删除创建时间后放任inode复用。应调整身份依据与无法确定时的处理。
证据：独立Spec目录birthtime-probe.stdout/stderr、frozen/reviewprobe/src/main.rs；路径见spec-review.md。实测退出101来自契约断言，不是编译失败。

## R2 / P2：换成不同卷仍沿用旧Workspace（协调补充、端到端实证）

位置：crates/platform/src/macos.rs:105-113；DirectoryIdentity仅含inode与born_ns，无可靠卷归属。
协调者新建两份64MB exFAT镜像A/B，VolumeUUID分别为2CA11FCA-2227-3B2E-B91F-168D66430560与672B42E8-ECB9-30CB-BBEC-E7954D5DD277，依次挂载到同一独有临时路径。未修改卷根时间，两卷根的生产directory_identity均为inode=5,born_ns=0；顺序挂载时设备号也被系统复用，故简单加瞬态设备号不足以解决此反例。
使用冻结生产Workbench/CoreStore：先打开A，卸载后挂载B；B的currentBefore仍为Available并带A身份，open(B)返回reused=true。Workspace均为01a1a089-fcca-714a-996f-3a89301cfe52，Project均为01a1a089-fcca-714a-996f-3a8a49d582ee，登记仍只有一条。
违反票22:95/票03:102“原路径被其他目录占用时不自动复用旧身份”。当前产品允许把外接卷根登记为Workspace，因此属于受支持入口，不是仅理论上的同时间粒度删除碰撞。
应加入可靠的卷归属/对象身份约束；身份无法可靠确认的情形不能直接宣称Available并复用。修复方案必须同时满足R1的同目录稳定性。
证据：cross-volume/summary.json、workbench-results.json、workbench-A.stdout、workbench-B.stdout、info-A.stdout、info-B.stdout、commands.json、workbench-commands.json、artifact-hashes.json。volume_probe.rs及volume-cli-audit.json固定22份未改产品源码与CLI身份。Spec只编译CLI，协调者执行镜像及实际打开流程；不是两名独立reviewer分别复现此条。
两份临时卷均成功卸载，镜像保留供复现；未操作用户现有卷。探索子目录统一时间的操作未产生身份碰撞，不作为本条依据；卷根反例不依赖该操作。

## R3 / P2：写库前已经不可读仍登记成功（独立Standards）

位置：apps/desktop/src-tauri/src/workspace.rs:242-248，尤其245行。
真实check完成后、open future恢复写库前chmod 000，直接read_dir确认EACCES，目录identity仍相同。save只做still_registered，没有重验可读性；返回Opened/Available，记录从1增至2并切换current，紧接current()变成PermissionDenied。
违反票49 AC2/AC3失败不切换、无访问权限拒绝要求。最终受理确认应覆盖实际可读性并采用该次状态；这不是完成后的普通变化，也不要求跨FS/SQLite原子事务。
证据：/tmp/durio49-review2-standards-6__op3w_/permissions-probe-2.stdout、permissions-probe-2.stderr；退出101为契约断言。首次harness缺trait import的编译失败原样保留，不当作RED。

## 旧记录的兼容取舍

迁移9保留NULL、不用当前路径补造过去身份、Unverified阻止Run、旧行/历史仍可只读查询，是正确的保守默认。协调者建议维持这一默认，不自动接回旧记录，也不为本次修复扩建重新定位功能。
但v7/v8旧目录即使实际上未变，重开也新建Workspace/Project且目前无接回入口，这是AC2的可见兼容例外；用户尚未明确接受。应在最终验收明确该有限例外，不能只凭实施者已披露就判AC2全部通过。它也不能代替上面三个可证缺陷的修复。

## 验证、范围与状态

- 最终310项PASS的101份输入前后哈希及原始产物与候选匹配；26份receipt产物哈希匹配。30份review-1归档与来源字节/摘要一致。未重跑全套。
- 产品源码到HEAD只有记录变更；父票47 SHA-256保持30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564；旧截图/desktop日志本轮无变化。
- 没有新原生UI/TCC观察；旧图只属于1d6897fa，不能代替ff1ca78e新增提示的桌面证据。定向文件系统/宿主实验只用自己创建的临时目录、SQLite与镜像，没有真实模型/凭证/Keychain或用户应用数据。
- 未扩建文件监听、P0旧禁区执行授权、数据卷别名支持或稳定签名矩阵；未整合票48，不宣称旧merge-tree结果仍适用。
- 最终候选HEAD不变，工作区干净；本轮没有仓库写入、提交、推送、合并、GitHub操作或关票。

报告副本：standards-review.md、spec-review.md；冻结candidate.json/source.diff；审计evidence-audit.json/archive-audit.json；协调实验cross-volume/。
Standards：独立1项P2，另采纳协调补充1项P2；Spec：独立1项P2；去重共3项P2，另1项旧记录兼容例外待接受。
