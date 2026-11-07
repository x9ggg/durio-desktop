# 01b4ce0d controller 2：固定scope与独立动态窗口

`bind_controller.py` 在原339源 worker 中创建新的 `.measurement-61-v2`，不改源、旧 metadata、旧339源／49计划包或 runtime。它只生成本版本控制器、49计划、11固定scope和绑定文件。

`authorization.py` 定义精确语义身份；`command.py` 在 `Popen` 前保存动态授权完整原字节并记录SHA，执行后复核未漂移；`audit.py` 独立验证保存的快照、原stdout、固定scope raw input与正常完成事实。仅窗口 nonce／时间可不同。`verify_static.py` 只查新元数据／计划／Python AST并复用原静态源／补丁报告，不导入／运行 guard。

`seal.py` 只把正常归档提交后的 clean HEAD 写入新 metadata，保持 runtime gate=false。root 后续另行授予精确组窗口并完成fresh source/runtime/compiler/env/resource核对。

当前入口：[bound-extension-01b4ce0d-controller-2](../bound-extension-01b4ce0d-controller-2/README.md)。
