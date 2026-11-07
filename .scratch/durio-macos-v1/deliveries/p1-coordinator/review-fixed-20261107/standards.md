# P1 修复切片：独立 Standards 复审

**有阻塞。** 固定 `7dfd0a07...ccf3f654`、候选 tree `eba7333e2e5cfadd6264540e406ce4b2f12a56b4`。核对清单的 80 个产品路径，按 40 收口、47 与各责任票审查 53／62／63、59／64／65／66、51／73、67／68、74 已交资源。路径与一基行号均相对固定复审树。以下为代码推导，未取得新 RED。

1. **[P1] 最后一轮缓冲探测后、实际交出前的新编辑仍可绕过门控（51／63）。** 票 51 `51-buffer-and-external-changes.md:27` 和票 09 `09-file-git-recovery.md:64` 要求可协调覆盖前完成选择。前端 `apps/desktop/src/editorView.ts:1352–1360` 回传瞬时快照；`apps/desktop/src-tauri/src/run_manager/files/write.rs:197–205` 此后不再核对缓冲，实际交出还需拿锁并提交基线／交出记录（`run_manager.rs:2757–2766,2804–2817`、`store/batches.rs:89–97,162–164`）。在最终干净回复后用现有 `dispatch_checked` 接缝扣住，键入但不等去抖，放行即可在用户未选择时写盘。Restore 更只在 `restore.rs:241–248` 核对一次，之后才登记并逐项写（384–387、457–461）；可在实际首写前用相同新编辑证明。应让实际交出与可编辑的模型版本建立顺序；q2 未覆盖这一交错。
2. **[P2] 同内容替换叶对象，旧审阅仍会写成已接受（62）。** 票 62 `62-version-bound-review.md:26` 明定“接受前重验对象和版本，过时视图不产生有效接受决定”。在原 Workspace 打开含新建文件的审阅，保留显示版本，移走该文件并在同路径放入同字节的新文件。 `crates/protocol/src/app.rs:2187–2196,2375–2377` 的请求只有内容／类型，`apps/desktop/src-tauri/src/review.rs:340–346,196–199` 因而照常记接受。新恢复路径使用的对象身份在接受路径被丢弃。应绑定所展示对象并在接受时核对；不要求新打开的审阅永远绑定批次结果对象。
3. **[P2] 缺工作台入口脚本仍能发布并验证 Tier A 资源（74）。** 票 74 `74-tier-a-development-build.md:25` 要必要界面资源，既有资源交付 `deliveries/74-tier-a-development-build/implementation-20261106/RESULT.md:9` 明定校验完整、拒绝缺失。真实前端产物保留 HTML，单独删掉它引用的应用模块后执行 staging；`scripts/tier-a/stage.ts:51–60,120` 只检查 index、字体和 workers，189–196 对残缺输入生成清单，203–207 又照此验证。WebView 无法加载工作台入口，CLI 仍打印验证通过；现有正控甚至用无脚本 HTML（`stage.test.ts:30`）。应在两个入口核对实际 HTML 引用的本地入口资源。

可选 **Duplicated Code**：`apps/desktop/src-tauri/src/run_manager/services.rs:94–107,220–226` 两段 `Err(Undispatched::Paused) => self.until_resumed(key).await?` 均实现同一控制派发重试；可让 Keep 复用 `dispatch_control`，保留独立结果映射，不阻塞。

产品字节与 `3febaaad` 一致，复用正确平台普通 hook（Rust 1033 通过、25 ignored）与各组适用 GREEN／变异；q2 只按 `51298c75` 的 202 ms 门控及退出观察使用，未查看 CUA JPEG、未推断第二次选择原因或把 32 秒强退当作 400 ms 证明。未运行新测试、构建、原生或共享 target。排除已列明的 57／61、69–71、75、74 Host／签名及 47／76 待办。

Standards：**3 项契约违背，最高 P1；可选 smell 1 项。**
