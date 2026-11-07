# 晚失败后实际 Gateway 可用性

availability-existing-entry.rs 复用已有 Host::shutdown、request_quit、confirm_quit、cancel_quit，不依赖尚未实现的 finish/force。隔离实际配置保持模型和 Toolchain 可用，真实 marker.partial 目录使已完成 Gateway/Hub/日志收束后的原 marker 替换失败。随后返回应用，读取实际 status/readiness，并尝试一个新幂等键的 Run，核对登记前拒绝且 Run 数量保持。

源码已经证实 Gateway::supervise 的 Ended::Shutdown 直接返回，原 status watch 最后 Connected 保留。该用例将此实际来源作为未来晚 final 回 App 的开发 RED，先记录真实旧入口观察，再最小更新真实 Gateway 可用性。它也用原 Editor 和 Buffers 打开合成文件、保存和恢复一份真实草稿，确认返回后的文件能力。

预期 marker 失败保留为实际报告，重复 shutdown 读同一结果。fixture 独立核正常 Gateway/Hub/日志、OwnedChild 和全部捕获 pid/start，再断言业务。现有 ResourcesFx::shutdown 要求报告完全干净，因此此故障用例保留它的相同资源核对并单列预期 marker 错误，不把它改成干净退出。源文件未应用、未编译或运行，实际 final 的 Pending/Committing 与 force 重开仍由同目录其他用例验证。
