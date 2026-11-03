# 票 48 review-2 残留闭合探针（2026-11-03，Claude Code 本地会话）
用途：用仓库里的 data_area.rs／store/startup.rs 生成真实启动报告，再用 apps/desktop/src/startupView.ts 的 viewStartup 投影；不是产品测试，也不冒充 RED／GREEN。
编译方式：#[path] 引用主工作区源码；src/fixture.rs 由脚本原样摘出 store.rs 的 MIGRATIONS 与 store/startup/tests.rs 的 P0_ROWS。cargo build --offline（scratchpad 内独立 target）。
运行：./r2b-closure-probe <runN>；node project.mjs <runN>（固定 Node sidecar）。异常退出由真实 AppDataArea 取得后不经正常退出释放形成；只读场景 chmod 0444 core.db。
run1：在 b277a814 之上未提交的工作区运行（修复后、cargo fmt 与 cc27fb32 的 CRAP 整理之前），只作历史保留。
run2：HEAD cc27fb32、工作区干净（仅本目录未跟踪），所用源码哈希见 source-hashes-run2.txt。两次视图仅退出标记 pid 与路径不同。
场景：empty-readonly-abnormal、empty-writable-abnormal、nofile-abnormal、p0-header-high-bit-abnormal（v7 P0 夹具翻转偏移 60 的 0x80）、negative-version-clean（PRAGMA user_version=-1）。
results.json 记录打开前 quick_check／user_version、core.db 打开前后 SHA-256、数据区文件列表与报告；*.report.json／*.view.json 为报告与投影。
合成数据区（core.db、durio.lock、exit.marker）未复制，SHA-256 如下：
e949393e8b25e7457cdd34ac1b7abd6c0f23182e392c407687b95e338c14496c  run1/empty-readonly-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run1/empty-readonly-abnormal/durio.lock
68f15296d2df50f28594d20b93a52cf7913557cb8e6e765d49e1992b485bbec4  run1/empty-readonly-abnormal/exit.marker
73761f55c3186e6ec2f0f2a6a368019b6a2357bbf29d15431ebf7632cd40832b  run1/empty-writable-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run1/empty-writable-abnormal/durio.lock
68f15296d2df50f28594d20b93a52cf7913557cb8e6e765d49e1992b485bbec4  run1/empty-writable-abnormal/exit.marker
ae84c2af5550c307179e032dbdc1ef898e2816bde2385d93edf99b38aa8d6f00  run1/negative-version-clean/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run1/negative-version-clean/durio.lock
68f15296d2df50f28594d20b93a52cf7913557cb8e6e765d49e1992b485bbec4  run1/negative-version-clean/exit.marker
dac707f10534a3ca85e85a7c6bf408bb03425b6e727cd46123943a856f8e07de  run1/nofile-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run1/nofile-abnormal/durio.lock
68f15296d2df50f28594d20b93a52cf7913557cb8e6e765d49e1992b485bbec4  run1/nofile-abnormal/exit.marker
5f67e62e8f3a9b67b497b85b9ab46d6d4d31ef0bf03efa1d2b1d46bbdba85dc8  run1/p0-header-high-bit-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run1/p0-header-high-bit-abnormal/durio.lock
68f15296d2df50f28594d20b93a52cf7913557cb8e6e765d49e1992b485bbec4  run1/p0-header-high-bit-abnormal/exit.marker
e949393e8b25e7457cdd34ac1b7abd6c0f23182e392c407687b95e338c14496c  run2/empty-readonly-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run2/empty-readonly-abnormal/durio.lock
77325e1776ec2d0846866199173133bca75007b02e0dd4a9f390dcfa10586db0  run2/empty-readonly-abnormal/exit.marker
73761f55c3186e6ec2f0f2a6a368019b6a2357bbf29d15431ebf7632cd40832b  run2/empty-writable-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run2/empty-writable-abnormal/durio.lock
77325e1776ec2d0846866199173133bca75007b02e0dd4a9f390dcfa10586db0  run2/empty-writable-abnormal/exit.marker
ae84c2af5550c307179e032dbdc1ef898e2816bde2385d93edf99b38aa8d6f00  run2/negative-version-clean/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run2/negative-version-clean/durio.lock
77325e1776ec2d0846866199173133bca75007b02e0dd4a9f390dcfa10586db0  run2/negative-version-clean/exit.marker
dac707f10534a3ca85e85a7c6bf408bb03425b6e727cd46123943a856f8e07de  run2/nofile-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run2/nofile-abnormal/durio.lock
77325e1776ec2d0846866199173133bca75007b02e0dd4a9f390dcfa10586db0  run2/nofile-abnormal/exit.marker
5f67e62e8f3a9b67b497b85b9ab46d6d4d31ef0bf03efa1d2b1d46bbdba85dc8  run2/p0-header-high-bit-abnormal/core.db
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  run2/p0-header-high-bit-abnormal/durio.lock
77325e1776ec2d0846866199173133bca75007b02e0dd4a9f390dcfa10586db0  run2/p0-header-high-bit-abnormal/exit.marker
