# 真实 Monaco 重命名交接

- 使用锁定 0.57 的生产 `monaco.ts`、`MonacoBinding`、`followEditor` 与 Standalone 批量编辑服务。私有 localhost Vite 页面只替换文件和宿主 IPC，TypeScript worker、F2 重命名输入、批量编辑和模型是浏览器里的真实实现。
- 缓存 Playwright CLI 默认所需的 Chromium 1247 不存在。显式选择已缓存 arm64 1243 Headless Chrome 153.0.8010.12，使用隔离 profile，未下载浏览器。退出精确 session 后结束本页的 Vite，回收专属临时目录并保留原始快照。
- F2 在声明文件 A 上开启，只有引用文件 B 收到交接。实际 TypeScript Rename 同时向服务提交 A 与 B。等待时两模型仍为 alpha，释放后两处均为 beta。重载后的 F2／Escape 对照无批量应用，模型内容保持 alpha。原始输入、读回与 `audit.json` 保存于同目录。
- 本证据针对浏览器中的 Monaco 编辑行为。真实 Tauri IPC 由 Rust 与 Node 跨层夹具验证协议两端，本次未启动原生 App 或执行真人 IME／系统 TCC 核验。
