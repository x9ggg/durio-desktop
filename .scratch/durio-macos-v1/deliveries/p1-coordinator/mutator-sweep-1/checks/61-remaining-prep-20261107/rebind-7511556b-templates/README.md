# 新产品 pin 的最小模板适配

从前代理原模板复制，原件保持不变。产品 pin `7511556b` 已提供 `SupervisorHub::test_account_home` 与 `FakeUpstream::owned_pid`；foundation 仅保留实际 dispatch／owned Supervisor 观察和移除本测量 Fx 额外清理，不重复引入 home seam／PID accessor。

`measurement_file_resources.rs` 仅把观察函数名改为已提交的 `owned_pid`；业务 fixture 与独立 F2 NotStarted 要求原字节不变。`verify_static.py` 对应核对新 pin 的 account_home 注入。全部变更进入新 bound-7511556b-1，20 补丁／22计划／6 FQN 静态通过，runtime授权仍false。

本地 merge `4ef1ad08` 只整合 root 已验证的提交，没有运行 Rust。新绑定需正常本地提交后由 seal.py 写实际HEAD；seal不授予执行权限。完整限制见父目录 CONTINUATION-20261107.md。
