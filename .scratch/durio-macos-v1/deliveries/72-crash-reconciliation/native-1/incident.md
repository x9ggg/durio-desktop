# 原生观察中的非预期默认数据区启动（2026-11-06）

## 已知事实

- 产品分支：`codex/p1-72-crash-reconciliation`，HEAD `f8ecb20c86a952441f12d9086d426b230f5d8861`；本分支核心库目标 v33（票 72 的进程身份／交出／核对字段迁移）。并行票 75 在另一条分支也有追加迁移，序号由 merger 整合；这次默认区的 v33 属于本分支，不能当作已整合 schema。
- 裸 debug binary 不被 `mcp__computer_use` 识别。执行者在隔离 BASE `/private/tmp/durio-t72-native-20261106-1` 内创建了未签名本地 `.app` 副本；未创建或使用签名身份。
- 初次 `cua.getApp` 正确绑定 PID 44115，UI 显示隔离 Workspace 与合成开发接缝。该副本缺少同目录监督器，隔离自检阻止 Run。执行者使用 `super+q` 正常退出，接着调用 `getAXState`；后者自动重新启动 `.app`，没有保留隔离 HOME／合成模型环境。
- 非预期进程 PID 51289（2026-11-06 06:06:52 本地时间）显示默认开发数据区 `/Users/nineofour/Library/Application Support/app.durio.desktop.dev`，UI 显示 v7→v33、迁移事务完成，以及迁移前快照 `backups/core-v7-01a1adc0-251a-7702-bc83-07f963e40051.db`（151552 字节，SHA-256 `dd5c5f72fbae4e4744e34812b1117e36c85059eaf59ae3e6ab633739b46950c9`）。这些字段仅转录已返回的 UI，没有再次读取默认区。
- 没有向该进程发送模型输入，没有操作模型设置、Keychain、签名或 TCC。UI 显示模型服务未配置；监督器因同目录缺失未启动。已看到的历史内容不复制到交付物。
- 发现后立即告知协调者，按 executable 路径和启动时刻复核 PID 51289 并逐 PID TERM。未复原、删除、再次枚举或读取真实数据区，也未核对或修改真实凭证。
- `post-incident-known-processes.json`：本轮已知应用／Gateway／监督器 PID 全部不存在；受控假上游经其 tty EOF 正常退出。没有对其他进程发信号，未动 `durio-probe.sh`。

## 影响与未知

已知：真实默认开发区发生 v7→本分支 v33 的前向迁移，并保存了 UI 报告的迁移前快照。宿主启动会按产品规则写入启动日志、退出标记及必要核对事实。非预期进程以 TERM 结束，未走正常退出协调。

未知：完整逐文件影响、迁移／启动核对是否改动其他历史事实、该默认区与用户其他候选的兼容性。本轮没有读取真实库来消除这些未知，不能声称已经恢复或没有其他影响。

## 后续约束

真实默认数据区保持封存，由协调者告知用户并决定处置。原始工具观察保留在本会话记录；不把这次非预期启动算作票 72 验收证据。

后续只用两层保护的观察构建：专属 Tauri identifier `app.durio.desktop.dev.native72`；bundle 唯一自动入口为 fail-closed launcher，固定合成环境；宿主 `setup` 在 `Host::launch`／数据区 acquire 之前以 Tauri 自身解析的 data/cache 双路径验证固定 allowlist、测试 marker 与链接边界。原始未加守卫的副本不再作为 bundle 入口。负例与源码补丁见本目录；该壳与产品候选的差异明确保留，不声称 Tier A。
