# 51 模型身份与 74 资源切片合流

本树已正常快进到 INT `017b0a5b1eb6da79bf5c81d1f42c77198632d477`。原 73 WIP 不是该 HEAD 的树；保留未提交状态，由 root 最终评审，不绕 hook 造临时提交。

## 原件与恢复

快进前的 25 个 tracked、2013 个 untracked 原字节、模式、SHA、完整 binary diff、index/status 与三方冲突原件保存在 `/private/tmp/durio-p1-73-pre51-model-20261107-1`。manifest SHA 为 `c966c792a2eca3450ae72d61f15aa3133d0e4282823bec1e9038708f6ed2610b`。逐文件核对备份后只恢复本任务的确切 tracked 清单，再正常 FF、`git apply --3way`。三个冲突文件的 base / incoming INT / WIP / marker 均已另存。冲突已显式解决、精确 unstage；无 stash、reset、rebase、clean 或 hook bypass。旧 native / RED 原件未改写。

## 接缝

- 保留 51 控制器全局递增 generation、带 generation 的 Snapshot、模型回调、Selection 与 owner/epoch/file 实例校验；不在队列执行时给旧文本换上新身份。
- 保留 73 put/drop 受理队列和旧 namespace 失败记录；实际保存后的 verify 只允许本次采用的重载继续成功，普通关闭仍重新核对版本与身份。
- Monaco 的 release 取消旧 timer；延迟回调保留创建时 generation。退出 pause/resume 同时作用于主模型、diff 与 draft timer。74 的 codeFont / worker 资源变更保持。
- 旧 Binding 关闭正例曾手工把控制器标成 revision 2、模型仍为 revision 1；现用真实新模型 edit 同步到 revision 2，保留所有旧身份断言。timer 正例在 tick 后等待真实异步队列，不直接代替 Binding 调用 persist。incoming 原字节另存于上述备份。
- 目标路径现在也在改名受理时保留草稿队列位置；所有被搬运标签先排队再等待。旧 owner 的迟到 redraft 不越过新编辑或明确放弃。51 跨 owner 用例改用已成功 saveAs 的同步换名窗口，并等待实际队列清理，保留新 owner 只收到自身文本、不会被旧删除影响的条件。

## 实际检查

`checks/frontend-integration-51-1` 保留首次两项 fixture 时序失败；`-2` 和最终 `-3` PASS。`frontend-integration-typecheck-2` PASS，`frontend-integration-all-1` 为 401/401 PASS、零 skip。

新增退出身份用例通过实际 MonacoBinding/editor 接口取得同 revision/EOL 的旧模型 Snapshot：`quit-model-identity-red-1` 有效失败，最小保留 snapshot generation 后 `-green-1` PASS。最终屏障也核对同一模型身份。

新增改名旧 drop gate 用例分别观察最新草稿与显式 discard：`quit-redraft-red-1` 两项有效失败（旧文本覆盖最新草稿；prepareQuit 成功后旧文本复活），`-green-1` 两项 PASS。原始未修复 source 保存在 `quit-redraft-red-1/source`。

这些是 Node 中实际控制器 / Binding 的合成边界验证，浏览器 Monaco 外部依赖仍由既有 fixture 代替；不声明 React、WebView 或原生退出已 GREEN。没有启动 Rust、full、App、真实 Provider 或账户数据操作。最终质量和原生检查仍待后续真实输入冻结。
