# 票 49 独立复审汇总

候选：4baa82412797321b0add237dc810fd04f10f364b → edae5e186b1699a669bb1f708f6d778b87317b44；最终代码 1d6897fae103cee075132102749bd54f12c26b38。
Worktree：/Users/nineofour/.codex/worktrees/durio-p1-49-open-workspace/Durio-desktop；分支 codex/p1-49-open-workspace。
独立 Standards / Spec reviewers 分别以新上下文完成复审；协调者核对证据、历史登记生产查询路径及探针结果。工作区审前审后干净。

## 结论

3 项 P2 产品问题，1 项非阻塞 P3 文档问题。Standards 2 项（P2、P3），Spec 3 项（P2）；身份问题两轴重复，合并后共 4 项。未发现需单列的可选 smell。当前候选尚不满足票49，票保持open。

## F1 / P2：目录被替换后自动复用旧身份

位置：apps/desktop/src-tauri/src/store.rs:296-306；workspace.rs:108-118。
依据：票22:95、票03:102 禁止原路径被其他目录占用时自动复用旧身份；票49要求正确Workspace及目录变化验证。
触发：打开A，移走A，在相同路径新建不同inode的B。current()从missing自动恢复available，仍带A的Workspace/Project；open(B)返回reused=true与A相同身份。
两位reviewer独立以冻结生产模块、真实临时SQLite复现；没有修改产品逻辑。此问题涉及单Workspace身份正确性，不属于完整重新定位/多Workspace管理才需处理的行为。
证据：/tmp/durio49-standards-lzv7y7ep/probe4.stdout、probe4.stderr、probe-audit.json；/tmp/durio49-spec-wtypx1fs/identity-probe.log。
建议：保存并核对足以区分目录对象的身份；对象改变时保留旧历史并阻止自动沿用，明确处理新目录身份。不能将字符串路径相同等同于目录对象相同。

## F2 / P2：基础历史登记失去生产查询入口

位置：apps/desktop/src-tauri/src/store.rs:377-382；main.rs:176-186。
依据：票49:28“基础历史登记仍能查询”。
workspaces()变为#[cfg(test)]，list_workspaces命令被删除，仅剩当前Workspace查询。P0已有登记、从未产生Run且目录已移动/消失时，迁移8不生成current，current_workspace为None、list_runs为空，用户不能重选不存在的目录，生产接口无法取得旧Workspace/Project/路径/登记时间。
数据库行仍在和测试查询通过不满足生产可查询要求。恢复相应只读查询即可，不要求扩建多项目管理UI。
证据：spec-review.md及上述生产命令列表/测试专用查询；协调者独立源码核对。

## F3 / P2：受理前目录失效仍被登记为成功打开

位置：apps/desktop/src-tauri/src/workspace.rs:200-207。
依据：票49:26-28要求失败不切换/不留误导成功状态，目录消失或不可用拒绝/提示。
独立探针手动poll真实open future，在spawn_blocking目录核对完成唤醒后、任何store写入前暂停，将目录移走再恢复。结果path_exists=false，却持久化新的current并返回Opened/Available；立即调用current()又显示Missing。
这是明确的受理前交错，不是操作完成后的普通文件系统变化；不以缺少票51监听器作为原因，也不要求实现跨文件系统/数据库原子事务。
证据：/tmp/durio49-spec-wtypx1fs/check-save-probe.log；只追加探针测试，未改生产源码，源码核对见同目录product-hashes.json。
建议：在持久化受理边界处理目录已经失效的情况，保留原当前项并返回真实失败；回归覆盖这一确定性交错。

## F4 / P3：主题入口仍称49未认领未实施

位置：.scratch/durio-macos-v1/README.md:149。
该当前活动认领段写49–76未认领/未实施，与该文件已更新的当前状态表和票49元数据冲突。按README:147和tracker入口规则同步即可，保留票48并发状态。非阻塞文档问题。

## 验证与限制

- 复用最终pnpm check：101个输入/前后哈希与候选匹配，plan/stdout/stderr原字节摘要匹配；合计304项PASS（宿主171、平台16、协议3、监督器6、前端48、Gateway24、脚本36）。未重跑全套。
- 全部26份归档receipt的原始产物哈希匹配；12张截图哈希与README一致。协调者直接查看49-03/05/09/11；可见内容与图注一致。
- 原生系统面板/TCC手动动作来自实施记录与用户交回说明，本轮未重开应用或改变TCC。ad-hoc桌面文件夹证据不扩展成Tier A稳定签名或其他保护位置验收。
- 同路径替换与受理前失效探针均只用合成项目和临时应用数据；无真实模型/凭证/Keychain。review探针的断言失败不是实施期TDD RED。Standards的归档/编译设置失败原样保留，不算行为复现。
- 已披露的旧P0禁区Workspace执行授权重验、数据卷别名保守拒绝等没有凭本轮范围升级成阻塞；不宣称这些限制已解决。完整执行授权工作仍按其责任票处理。
- 票48实现/修复/整合不在本轮范围。未合并分支，未修改票48票据或交付材料。
- 父票47 SHA-256仍为30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564。
- 本轮未修改源码/票据、未提交、未推送、未写GitHub、未关票。

独立报告：standards-review.md、spec-review.md。固定材料：candidate.json/source.diff。证据核对：evidence-audit.json、receipt-artifact-audit.json。
Standards：2项，最高P2；Spec：3项，最高P2。
