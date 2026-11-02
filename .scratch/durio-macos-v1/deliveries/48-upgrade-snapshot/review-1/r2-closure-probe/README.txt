# 票 48 R2 闭合探针（2026-11-03）
HEAD: 4a412656f1454127fca9005aadade2b091d39fc9（R2 改动未提交，探针编译的是工作区源码）
所用源码 SHA-256：
7636f713db2eec2097a576a47012193e672fd90531b36a9ed1b4ffade717ebfc  apps/desktop/src-tauri/src/data_area.rs
6500b5e68dd2f9b4192670e62f23fb97bed16f26b90bf6ee83fc43ac92293612  apps/desktop/src-tauri/src/store/startup.rs
ad8a90ce57771d11499bb97206f1683e3d6b3b9bedb31b189cdff27832549724  apps/desktop/src/startupView.ts
12e6e935a1e08151d25f92346f017ae9c63f69ebdfb7d4fbafffd0177e6c60e0  crates/protocol/src/app.rs
运行：cargo build --offline（scratchpad 内独立 target），./r2probe <run1>；node project.mjs report.json view.json；python3 只读回读快照与原库。
数据区产物 SHA-256：
4700f02af38a30d8651f7fd05abdede82f168669e3457e31ddb70f4b50a4f88e  readonly-old/core.db
8750735d0660467817ed88e5948d88bd78098fd2e5c75f3df40ac13fff0992bb  readonly-old/backups/core-v1-01a19df6-8249-7507-8396-1aee063c989d.db
fe8bd6f94878ed5afe272834b95b8d0d1134cde96583a38d06d51e80921c8c1d  readonly-old/exit.marker
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  readonly-old/durio.lock
