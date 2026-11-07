# 完整stop的下一最小真实来源（仅静态，owner优先）

复用当前ResourcesFx真实Host/Pi/Gateway/relay/self_check/工具链与已批准合成环境，不复制全量source。cases.rs是拟追加为`recovery::quit::resources::full_stop`子模块的实际测试草稿；refresh-seam.rs.txt仅给出必要的cfg(test)观察扣点。**都未应用、未编译、未运行，没有RED结论。** 当前owner173包不修改；owner实际RED→修复优先，本组在其后按真实基点增量应用/重新绑定。

## 三个最小来源

| 计划 | 实际来源/先后顺序 | 业务oracle（都在正常资源清理后） |
| --- | --- | --- |
| captured-run-tool | 既有shell-probe，自建有限12秒脚本先装TERM trap再写ready PID；真实Tool Running+supervisor/command身份后调用Host.confirm_quit | 在reply/fallback前已记录Run stop、Tool host_stop、真实协作exit5/输出/Collected非强制、Run真实终态；捕获Run/Tool ID在Targets.work刷新为Ended/Ready，同Gateway与marker保留 |
| held-attempt | 既有model-held先确认实际InFlight/sent_at/captured；现有after-stop扣点观察Run停止。已有stop事实时才等既有Provider终态；随后放到首轮实际work-refresh扣点，仍扣住真实响应，再显式release | Run实际终态与Attempt仍InFlight独立；refresh中Run Ended而Attempt不能Ended/Ready；实际response.completed/http200/响应记录落库后，原ID刷新Ended/Ready，无后续发送。不要求停止远端执行或伪造Completed |
| cancel-new-epoch | 同old有限probe；after-stop扣点读取旧stop事实，cancel后在另一Workspace创建新的真实probe并捕获身份，再放旧continuation | 旧confirm返回当前Idle，不再扫描/停止新Run；新Run/Tool仍活且零stop，实际go后exit0/非强制+SYNTHETIC_PROBE_SEEN正常完成；旧stop事实保持且不复活 |

前两项的fallback `runs.stop_run(old)`/durio-go只用于正常清理，并严格放在at-reply/at-stop观测之后，不能拿cleanup的stop冒充产品确认行为。旧行为缺stop时不等待一个必然不存在的状态来制造超时RED：held案例先保存stop事实，缺失时记录None，正常清理后以缺事实失败。正常Host.shutdown/实际OwnedChild/Hub机制及存活时捕获pid+started的只读结束审计之后，才做业务断言。expiry91、setup/资源/到期失败单列INVALID。没有Fx/backstop、helper override、按PID补信号或假Provider事件。

## 时限及Attempt边界

不改产品任何时限：沿用RunManager现有PROVIDER_STOP_GRACE（prod10s/test1s）、监督器STOP_GRACE/KILL_WAIT及当前Host停止预算；脚本12秒只是沿用已审有限夹具守卫。测试响应在首轮work-refresh扣点显式放行，不新规定等到多久，也不把时间等待当业务RED。

现有stop_run/stop_for关闭该Run的relay endpoint，结束暂停/读取、停止在途命令并发AbortRun；Provider确认或原宽限到期才有Run实际终态。已决定发送的relay exchange和pump独立，Provider断开后继续读完实际上游并记录；不能用Run terminal或取消UI推出Attempt终态。本例只验证已明确收到的Completed200，不把“非InFlight”一概当正常完成；Unrecorded/历史未知和到期后Pending的后续UI行为仍另按真实来源，不由本组暗加自动退出策略。

## 必要锁序与等待分界

1. 外层仍为同一`Lifecycle.begin_stop_with`锁：检查本次id/Review、关闭受理、推进epoch、捕获所有原对象并同步受理停止，之后才开放cancel。不得在异步continuation/cancel之后重新枚举并停止新Run。
2. 捕获时`Lifecycle → CoreStore`只读同一快照；**先释放CoreStore guard**，再调用现有Run stop与Terminal stop。不能持Store进入stop：Run stop自身还要在既有派发gate内写Store。
3. Run stop复用当前`gate.tools → live/stops/pauses → relay.grants → CoreStore`内部顺序，外层加Lifecycle与既有最终派发一致；relay发送/重试已是`Lifecycle → grants → CoreStore`。不从gate/grants/Store反向再取Lifecycle，不把现有stop接口包进递归Life.enter/decide。
4. 受理停止所需的同步事实完成后释放所有同步锁；Provider等待、模型流、collection、持久结果与cfg(test)扣点均在锁外await。Gateway/relay/Hub控制面继续服务查询和显式后续动作，不能调用final Host.shutdown来得到first-stop结果。
5. 动态刷新只按捕获的原Run/Tool/Attempt身份（需要把parent Run ID随目标保存）读取真正终态/collection/响应，缺行或记录错误必须未决，不能“查不到就Ended”。不是用新current-list替换旧列表，更不再派发stop；异步发布由同一id/仍Stopping门禁判定，cancel先赢返回当前Idle。
6. 既有stop部分生效后若写入失败，保留真实已发生的stop及错误/未决，不回滚或复活；具体失败路径后续复用stop.rs现有真实触发。本组不另造协调平台/第二个生命周期状态。

## 最小观察扣点

既有hold_quit_after_stop已足够捕获停止与cancel交错；held案例另需一次**after actual work refresh / before all_ended判断**的cfg(test)oneshot观察，携带实际资源副本，见refresh-seam.rs.txt。它仅控制测试先后，不发送事件/修改DB；Mutex guard先drop再await。这样可在真实Run已结束、真实响应仍held时观察第一次实际刷新，避免用sleep/未完成future推断“没有提前Ready”。当前Targets.work类型在后续绑定parent身份时可调整，扣点必须随实际类型适配，不能原样整源覆盖owner修改。

owner包及当前已通过173源不变，plans为待审exact list/RED提案，必须等root具体窗口与owner实际基点再应用。不重复既有确定性检查，不跑Rust/full/native。
