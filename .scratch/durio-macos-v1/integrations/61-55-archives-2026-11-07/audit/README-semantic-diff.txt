--- before README normalized

+++ after README normalized

@@ -12,7 +12,7 @@

 |工作区|P1 剩余票集成分支 `codex/p1-remaining`，独立 worktree `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，基线 `d8b8edea`（48／49 已接受整合）；每票独立分支／worktree，经 merger 串行合入。48／49 来源与原工作区保留。|
 |环境工具|retro 已本地提交 `048e195a`；[维护记录](../retro-2026-11-03/README.md)及[本地提交说明](../retro-2026-11-03/local-commit.md)保留检查、失败、限制和安装快照|
 |负责人|61 由 fresh fix61_gate_record_failure 修复实际记录失败回归；73 继续关窗/协调退出；55 两个有限测量候选已静态准备，61 其余测量按新产品绑定继续。57 修复及 56 档案已完成[独立整合](integrations/57-56-2026-11-07/README.md)与57关闭。|
-|测量口径|原 62 点台账已有 32 个原位点有效 K（此前 30＋本次 56 两点）；57 原两个错误出口已删除归并，新共享 helper 为 1 site／2 scopes K，不算旧两 site 新 K。22 Fx（61 二十＋55 两）及 home/probe 1 未实测；4 compile INVALID 与 m11 历史 timeout 保留。61／55 静态准备不算测量，61 保持关闭。|
+|测量口径|原 62 点台账已有 32 个原位点有效 K（此前 30＋本次 56 两点）；57 原两个错误出口已删除归并，新共享 helper 为 1 site／2 scopes K，不算旧两 site 新 K。22 Fx（61 二十＋55 两）及 home/probe 1 仍未完成；4 compile INVALID 与 m11 历史 timeout 保留。61 F2 独立回归为有效业务 RED，61 保持 open 待 fresh 修复；其余静态准备不算测量，见[两份归档整合](integrations/61-55-archives-2026-11-07/README.md)。|
 |授权|2026-11-03 用户授权 50–76 的实现、本地提交与子分支／集成分支本地合并，50–75 满足条件后可本地关闭；不推送、不合并主线、不写 GitHub；真实 OpenDesign、Keychain、其他证书／签名操作、TCC 调整须按具体方案另行授权；本轮合成HTTPS临时测试证书已获专项授权，见[范围与历史说明](deliveries/p1-coordinator/synthetic-tls-authorization-20261107.md)；47 与 76 的接受和关闭交用户。|
 |下一步|修复并整合 61 缓冲门控记录失败；73 继续完整资源清单、停止与最终退出，随后推进 74 Host 接线；继续余 22 Fx／home/probe 测量与最终独立 Standards／Spec 评审。|
 |原始证据|[票 43](issues/43-desktop-gateway-connection.md)、[44 收尾](issues/44-pi-reply-and-trace.md)、[45 收尾](issues/45-host-shell-tool-roundtrip.md#closeout-record2026-11-02本地接受与关闭)、[46 收尾](issues/46-opendesign-p0-acceptance.md#closeout-record2026-11-03本地接受与关闭)；各轮失败、评审、候选与限制仍在责任票／交付目录|
