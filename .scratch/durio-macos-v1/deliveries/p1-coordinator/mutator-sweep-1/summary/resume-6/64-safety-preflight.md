# 64 后续复核的信号边界（未执行位点）

固定产品候选1d17fb81。这里是执行前安全盘点，不是变异通过、存活或无效运行结论。

macos.rs中以下14点尚未实机变异，需先证明变异下的信号目标仍只限已验证的受控进程，或改用既有合成Platform／只读枚举入口：

| 函数 | 行及变异 | 点数 |
| --- | --- | --- |
| session_members | 165 0→1；167 ==→!=；168 &&→\|\| | 3 |
| signal_process | 196 ==→!=、0→1；197 true→false；200 ==→!=、false→true | 5 |
| list_pids | 376 0→1；377 *→/；380 <→<=、0→1；383 <→<=；384 /→* | 6 |

session_members通过全局PROC_ALL_PIDS枚举，再用getsid和running_process筛选；167/168变异可能把无关会话加入结果。list_pids被会话和组枚举复用。terminal测试Fx::drop调用kill_unended_terminals，因此“临时PTY夹具”本身不足以约束这些筛选变异的清理目标。没有可证明的目标约束时，保留具体缺口，不冒险运行，不凭工具标签追认。

协调者明确同意此边界：不为复核改变系统权限或启动真实默认应用；优先现成合成Platform、只读枚举或进程边界已验证的受控夹具。其它纯PTY描述符／尺寸位点可以另行选择相应安全测试，但尚未在本阶段执行。

随后协调者给出可继续评估的入口：session_members/list_pids只断言返回身份，返回列表绝不传给发送信号的产品或夹具；自建短命子进程只由另一路已知PID与启动身份回收。signal_process的5点属于返回值／errno判断；须先冻结精确diff证明不改变发送目标操作数，再对一个刚创建、身份钉住的短命子进程使用TERM。teardown不能依据被测枚举结果清理。这里仍未执行这些变异，具体缺口待该隔离入口验证后更新。

已从固定候选的原字节扫描并保存14份精确diff到64-safety-diffs.json。signal_process的5份diff均保留libc::kill(pid, signal)的pid、signal操作数，只改变返回值判断或errno分支。该静态事实满足进一步设计独立单PID入口的前提，尚不证明现有终端消费者夹具适合作为执行范围，也不代表这些位点已有测试结论。

既有Gateway两个忽略TERM夹具、Toolchain fork循环与platform/process_group的fork循环继续排除；清理只对本次父子链与启动时间证明归属的单个PID发送TERM，不调用组信号或KILL，不处理遗留durio-probe.sh。
