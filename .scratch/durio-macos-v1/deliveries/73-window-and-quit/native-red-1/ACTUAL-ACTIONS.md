# 静态准备的实际范围

- source-binding.json 的 productHead=9a7e15f98c96efae1587924073c0e9f8237fe60c 只是分支基点。306 个 productInputSha256 是准备当时工作区的原字节清单，包含尚未提交的编辑器草稿/退出缓冲与 marker 切片；不声称与 HEAD 树逐字相同。其后产品格式化和新增测试不改写本冻结快照。
- snapshot 位于本 worktree 的 target/native73-source-red-1。仅复制源文件，拒绝源 symlink，排除 env、target、依赖、dist、sidecars 和交付归档；新增壳 guard 与修改前后 patch 单列 hash。依赖、编译 dist/assets、二进制与包尚未构建，后续必须各自绑定实际输入，不能用基点或旧资产替代。
- native73_guard.rs.txt 在 Host::launch 前核对实际 data/cache，NoCredentials/environmentNone，Platform::user_home 只在壳返回固定自建 account-home。marker.template.json 仍 disabled/UNBUILT。未创建固定原生根 /private/tmp/d73q1，也未创建该根的 data/cache/account-home 或启用 marker。
- launcher 的负路径/绑定检查已通过 check:evidence，记录在 ../checks/native-launcher-1；只使用自建 TemporaryDirectory 与不可执行合成字节，没有启动 App。Rust guard 尚未执行。旧 72/D/原生失败包与 original6ff 均未修改。

后续最小原生 RED 仅验证 dirty Monaco 下 Cmd-Q/menu/Dock 是否先显示可取消退出；初次不配置模型、不创建 Run 或服务。必须等待 root 的 Rust/GUI窗口，先运行 guard，再冻结依赖/产物，按新 bundle 与受管控制器逐步执行。
