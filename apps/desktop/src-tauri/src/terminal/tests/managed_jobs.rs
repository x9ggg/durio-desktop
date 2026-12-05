//! 票 174：四态原子并发上限（20/10 含预约/运行/挂起/收束未决与重启抢位）、用户受管终端提升独立后台作业、
//! 原子写锁抢占拒绝、`read_only_verified` 真实 Seatbelt 只读证明、按作业授权显式重启与 1:N 历次实例历史、
//! 以及进程组 `SIGSTOP`/`SIGCONT` 挂起继续与「挂起后停止」双路径收束的端到端真实进程测试。

use std::time::Duration;

use durio_protocol::supervisor::ProcessCollection;
use durio_protocol::terminal::{
    InstanceOwner, StartTerminal, TerminalAnswer, TerminalMode, TerminalState,
};

use super::*;
use crate::shared::now_millis;
use crate::store::{NewInstance, NewJob, NewSession, TerminalEnd};
use crate::write_lease::WriteScope;

fn ro_pipes(command: &str) -> StartTerminal {
    StartTerminal {
        workspace_id: String::new(),
        command: command.into(),
        mode: TerminalMode::Pipes,
        service_port: None,
        read_only: Some(true),
    }
}

fn synthetic_grant(root: &str) -> ExecutionGrant {
    ExecutionGrant {
        read_write: vec![root.into()],
        read_only: vec![],
        home: "/Users/synthetic".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

fn insert_synthetic_active_terminal(
    fx: &Fx,
    session_id: &str,
    instance_id: &str,
    suspended: bool,
    pending_unsettled: bool,
) {
    let grant = synthetic_grant(fx.workspace.to_str().unwrap());
    let mut store = fx.store.lock().unwrap();
    store
        .begin_terminal(
            &NewSession {
                id: session_id,
                workspace_id: &fx.workspace_id,
                command: "synthetic-active",
                pty: false,
                service_port: None,
            },
            &NewInstance {
                id: instance_id,
                session_id,
                grant: &grant,
                access: &[],
                run_id: None,
            },
        )
        .unwrap();
    if suspended {
        store.set_terminal_suspended(instance_id, true).unwrap();
    }
    if pending_unsettled {
        store
            .end_terminal_instance(
                instance_id,
                &TerminalEnd::Exited(None),
                Some(&ProcessCollection::Pending {
                    running: vec![],
                    detail: "synthetic pending".into(),
                }),
            )
            .unwrap();
    }
}

fn insert_synthetic_job(fx: &Fx, job_id: &str, instance_id: &str) {
    let grant = synthetic_grant(fx.workspace.to_str().unwrap());
    let mut store = fx.store.lock().unwrap();
    store
        .hand_over_instance(&NewJob {
            id: job_id,
            grant_id: &format!("grant-{job_id}"),
            instance_id,
            source_run_id: None,
            workspace_id: &fx.workspace_id,
            command_json: r#"{"kind":"shell","script":"synthetic-job","pty":false,"servicePort":null}"#,
            cwd: fx.workspace.to_str().unwrap(),
            grant: &grant,
            access: &[],
            write_scope_json: &format!(
                r#"{{"workspaceId":"{}","rootPath":"{}","extraWritablePaths":[],"gitMetadataPaths":[]}}"#,
                fx.workspace_id,
                fx.workspace.display()
            ),
            read_only_verified: false,
            grant_expires_at: None,
        })
        .unwrap();
}

#[tokio::test]
async fn four_state_terminal_and_job_caps_enforce_20_and_10_without_double_counting_and_guard_restart_contention()
 {
    let fx = fx().await;

    // 1. 构造四态合计 20 个活跃终端：
    //    - 1 个真实运行中只读终端（用于测试 20/20 满员时原地提升为作业不重复计终端槽位）
    //    - 1 个真实已挂起终端
    //    - 1 个内存 RAII 预约槽位
    //    - 2 个收束未决（pending）终端
    //    - 15 个运行态持久行
    let real_running = fx.start(ro_pipes("sleep 30")).await;
    fx.running(&real_running.session_id).await;

    let real_suspended = fx.start(ro_pipes("sleep 30")).await;
    fx.running(&real_suspended.session_id).await;
    assert_eq!(
        fx.terminals.suspend(&real_suspended.instance.instance_id),
        TerminalAnswer::Accepted
    );
    fx.until(&real_suspended.session_id, |v| {
        v.instance.suspended_at.is_some()
    })
    .await;

    let reserved_slot = fx
        .terminals
        .reserve_terminal_slot("reserved-terminal-1")
        .unwrap();

    for idx in 0..2 {
        insert_synthetic_active_terminal(
            &fx,
            &format!("s-pending-{idx}"),
            &format!("i-pending-{idx}"),
            false,
            true,
        );
    }
    for idx in 0..15 {
        insert_synthetic_active_terminal(
            &fx,
            &format!("s-active-{idx}"),
            &format!("i-active-{idx}"),
            idx == 0,
            false,
        );
    }

    assert_eq!(
        fx.terminals.capacity_counts_for_test().unwrap(),
        (MAX_ACTIVE_TERMINALS, 0)
    );

    // 第 21 个终端必须被明确拒绝，并报告 20/20。
    let refused_21 = fx
        .terminals
        .start(&fx.in_workspace(pipes("echo 21")))
        .await
        .unwrap_err();
    assert!(
        refused_21.contains("20/20") && refused_21.contains("受管终端并发上限"),
        "21st terminal must be refused with clear 20/20 count: {refused_21}"
    );

    // 2. 在 20/20 终端满员时，原地把运行中只读终端提升为独立后台作业：
    //    仅新增 1 个作业槽位、不重复计终端槽位，必须成功！
    let promoted = fx
        .terminals
        .promote_to_job(&real_running.instance.instance_id, None)
        .expect(
            "promoting running terminal at 20/20 terminals must not double-count terminal slots",
        );
    let InstanceOwner::Job {
        job_id: promoted_job_id,
        read_only_verified: true,
        ..
    } = &promoted.instance.owner
    else {
        panic!(
            "expected verified read-only job: {:?}",
            promoted.instance.owner
        );
    };
    assert_eq!(
        fx.terminals.capacity_counts_for_test().unwrap(),
        (MAX_ACTIVE_TERMINALS, 1)
    );

    // 3. 再填满另外 9 个后台作业（含收束未决与挂起），达到 10/10 作业上限。
    for idx in 0..2 {
        insert_synthetic_job(
            &fx,
            &format!("j-pending-{idx}"),
            &format!("i-pending-{idx}"),
        );
    }
    for idx in 0..7 {
        insert_synthetic_job(&fx, &format!("j-active-{idx}"), &format!("i-active-{idx}"));
    }
    assert_eq!(
        fx.terminals.capacity_counts_for_test().unwrap(),
        (MAX_ACTIVE_TERMINALS, MAX_ACTIVE_BACKGROUND_JOBS)
    );

    // 第 11 个作业提升必须被明确拒绝，并报告 10/10。
    let refused_job_11 = fx
        .terminals
        .promote_to_job(&real_suspended.instance.instance_id, None)
        .unwrap_err();
    assert!(
        refused_job_11.contains("10/10") && refused_job_11.contains("独立后台作业并发上限"),
        "11th background job promotion must be refused with 10/10 count: {refused_job_11}"
    );

    // 4. 重启抢位负对照：释放预约槽位并把 2 个真实作业收束（其中一个先记为已收束作业），
    //    此时有空位 1 个（9/10 作业、18/20 终端），准备 2 个已收束只读作业竞争重启：只有 1 个成功、第 2 个在 10/10 被拒。
    drop(reserved_slot);
    assert_eq!(
        fx.terminals.stop(&real_running.instance.instance_id),
        TerminalAnswer::Accepted
    );
    fx.until(&real_running.session_id, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;
    // 此时活跃作业为 9/10，活跃终端为 18/20。把另一个挂起终端转为作业前先再建立一个已收束只读作业用于抢位对照。
    let second_ro = fx.start(ro_pipes("sleep 30")).await;
    fx.running(&second_ro.session_id).await;
    let second_promoted = fx
        .terminals
        .promote_to_job(&second_ro.instance.instance_id, None)
        .unwrap();
    let InstanceOwner::Job {
        job_id: second_job_id,
        ..
    } = &second_promoted.instance.owner
    else {
        panic!("expected job");
    };
    assert_eq!(
        fx.terminals.stop(&second_ro.instance.instance_id),
        TerminalAnswer::Accepted
    );
    fx.until(&second_ro.session_id, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;
    // 现在两个已收束作业（promoted_job_id 与 second_job_id），当前活跃作业 9/10。
    assert_eq!(fx.terminals.capacity_counts_for_test().unwrap().1, 9);

    let restarted_first = fx
        .terminals
        .restart_background_job(promoted_job_id, None)
        .await
        .expect("9->10 job restart must succeed");
    assert_eq!(restarted_first.instance.seq, 2);
    assert_eq!(fx.terminals.capacity_counts_for_test().unwrap().1, 10);

    let contended_second = fx
        .terminals
        .restart_background_job(second_job_id, None)
        .await
        .unwrap_err();
    assert!(
        contended_second.contains("10/10") && contended_second.contains("独立后台作业并发上限"),
        "10->11 job restart contention must be refused: {contended_second}"
    );

    fx.terminals.close().await;
}

#[tokio::test]
async fn user_terminal_promotion_enforces_atomic_write_lock_read_only_verification_and_job_restart_with_1n_history()
 {
    let fx = fx().await;
    let ws_scope = WriteScope::new(&fx.workspace, None);

    // 1. 可写用户受管终端（即使名字叫 "dev server" 且零输出，也绝不可推断为只读！）。
    let dev_named = fx.start(pipes("sleep 30 # dev server")).await;
    fx.running(&dev_named.session_id).await;

    // 1a. 当已有其他受管写入者持有同 Workspace 写锁时，禁止原地收购为可写后台作业。
    let other_writer = fx
        .writes
        .try_acquire_immediate(ws_scope.clone())
        .expect("workspace write scope initially free");
    let refused_while_held = fx
        .terminals
        .promote_to_job(&dev_named.instance.instance_id, None)
        .unwrap_err();
    assert!(
        refused_while_held.contains("其他受管写入者占用或排队中"),
        "writable promotion must fail when another writer holds workspace lease: {refused_while_held}"
    );

    // 1b. 同理：只读启动的终端即使 Workspace 被其他 writer 占用，也能原地提升为 read_only_verified = true 的后台作业！
    let ro_probe = fx
        .start(ro_pipes(
            "touch ro-forbidden.txt 2>/dev/null && echo WROTE || echo DENIED; sleep 30",
        ))
        .await;
    fx.running(&ro_probe.session_id).await;
    let ro_job_view = fx
        .terminals
        .promote_to_job(&ro_probe.instance.instance_id, None)
        .expect(
            "verified read-only terminal may promote even while another writer holds Workspace",
        );
    let InstanceOwner::Job {
        job_id: ro_job_id,
        source_run_id: None,
        read_only_verified: true,
        current_instance: true,
        ..
    } = &ro_job_view.instance.owner
    else {
        panic!(
            "expected read_only_verified user job: {:?}",
            ro_job_view.instance.owner
        );
    };
    // 验证 Seatbelt 确实阻断了该只读终端对 Workspace 的写入。
    for _ in 0..100 {
        let out = fx.terminals.output(&ro_probe.instance.instance_id);
        let text: String = out
            .chunks
            .iter()
            .map(|c| String::from_utf8_lossy(&decode(&c.data)).into_owned())
            .collect();
        if text.contains("DENIED") {
            break;
        }
        assert!(
            !text.contains("WROTE"),
            "read-only terminal must never write to workspace"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!fx.workspace.join("ro-forbidden.txt").exists());
    // 释放其他写入者后，确认只读作业不阻塞新写入者获取 WriteLease。
    drop(other_writer);
    let parallel_writer = fx
        .writes
        .try_acquire_immediate(ws_scope.clone())
        .expect("read_only_verified job must allow parallel writes");
    drop(parallel_writer);

    // 2. 空闲时提升可写用户终端为独立后台作业：
    //    source_run_id = None, read_only_verified = false, 持有 WriteLease 阻塞其他写入者！
    let promoted = fx
        .terminals
        .promote_to_job(&dev_named.instance.instance_id, None)
        .expect("writable user terminal promotes cleanly when write scope is free");
    let InstanceOwner::Job {
        job_id,
        source_run_id: None,
        read_only_verified: false,
        current_instance: true,
        ..
    } = &promoted.instance.owner
    else {
        panic!("expected writable user job: {:?}", promoted.instance.owner);
    };
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_none(),
        "promoted writable background job must hold WriteLease"
    );

    // 3. 运行中拒绝重启；停止并确认收束后允许按作业授权显式重启，且保留 1:N 历史、拒绝控制旧实例、绝不新建 Agent Run！
    let busy_restart = fx
        .terminals
        .restart_background_job(job_id, None)
        .await
        .unwrap_err();
    assert!(
        busy_restart.contains("仍在运行或已挂起"),
        "running job must refuse restart: {busy_restart}"
    );

    let first_instance_id = dev_named.instance.instance_id.clone();
    let first_sup_pid = fx
        .terminals
        .supervisor_pid_for_test(&first_instance_id)
        .unwrap();
    assert_eq!(
        fx.terminals.stop(&first_instance_id),
        TerminalAnswer::Accepted
    );
    fx.until(&dev_named.session_id, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;
    // 收束后写锁已释放。
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_some(),
        "settled job must release WriteLease"
    );

    let restarted = fx
        .terminals
        .restart_background_job(job_id, None)
        .await
        .expect("settled background job must restart cleanly by independent grant");
    assert_ne!(restarted.instance.instance_id, first_instance_id);
    assert_eq!(restarted.instance.seq, 2);
    let second_sup_pid = fx
        .terminals
        .supervisor_pid_for_test(&restarted.instance.instance_id)
        .unwrap();
    assert_ne!(
        second_sup_pid, first_sup_pid,
        "restarted job must launch a fresh dedicated supervisor"
    );
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_none(),
        "restarted writable job must re-acquire WriteLease"
    );
    assert_eq!(
        fx.store.lock().unwrap().runs().unwrap().len(),
        0,
        "restarting a background job must never create an Agent Run"
    );
    assert_eq!(
        fx.store.lock().unwrap().job_instance_ids(job_id).unwrap(),
        vec![
            first_instance_id.clone(),
            restarted.instance.instance_id.clone()
        ]
    );
    let old_record = fx
        .store
        .lock()
        .unwrap()
        .terminal_instance(&first_instance_id)
        .unwrap()
        .unwrap();
    assert!(matches!(
        old_record.view.instance.owner,
        InstanceOwner::Job {
            current_instance: false,
            ..
        }
    ));
    // 旧实例一律拒绝输入、挂起、继续与停止。
    assert!(matches!(
        fx.terminals.input(&first_instance_id, "hi\n", false),
        TerminalAnswer::Refused { .. }
    ));
    assert!(matches!(
        fx.terminals.suspend(&first_instance_id),
        TerminalAnswer::Refused { .. }
    ));
    assert!(matches!(
        fx.terminals.resume(&first_instance_id),
        TerminalAnswer::Refused { .. }
    ));
    assert!(matches!(
        fx.terminals.stop(&first_instance_id),
        TerminalAnswer::Refused { .. }
    ));

    // 4. 过期独立授权自动停止且禁止重启。
    let expiring = fx.start(ro_pipes("sleep 30")).await;
    fx.running(&expiring.session_id).await;
    assert!(
        fx.terminals
            .promote_to_job(&expiring.instance.instance_id, Some(now_millis() - 1000))
            .is_err(),
        "already-expired grant_expires_at must be rejected"
    );
    let short_exp = fx
        .terminals
        .promote_to_job(&expiring.instance.instance_id, Some(now_millis() + 300))
        .unwrap();
    let InstanceOwner::Job {
        job_id: exp_job_id, ..
    } = &short_exp.instance.owner
    else {
        panic!("expected job");
    };
    let auto_stopped = fx
        .until(&expiring.session_id, |v| {
            matches!(
                v.instance.collection,
                Some(ProcessCollection::Collected { .. })
            )
        })
        .await;
    assert_eq!(auto_stopped.instance.stop_reason.as_deref(), Some(EXPIRED));
    let refused_expired = fx
        .terminals
        .restart_background_job(exp_job_id, None)
        .await
        .unwrap_err();
    assert!(
        refused_expired.contains("已过期"),
        "expired job grant must refuse restart: {refused_expired}"
    );

    // 清理只读作业与重启后作业。
    assert_eq!(
        fx.terminals.stop(&ro_probe.instance.instance_id),
        TerminalAnswer::Accepted
    );
    assert_eq!(
        fx.terminals.stop(&restarted.instance.instance_id),
        TerminalAnswer::Accepted
    );
    let _ = ro_job_id;
    fx.terminals.close().await;
}

#[tokio::test]
async fn suspend_resume_and_suspend_then_stop_dual_policy_through_real_terminals_and_supervisor() {
    let fx = fx().await;
    let ws_scope = WriteScope::new(&fx.workspace, None);

    // 1. 挂起可写后台作业：保持 WriteLease 阻断冲突写入，Resume 后恢复写入，再次 Suspend 后 Stop 直发 SIGKILL（forced: true, 零额外写盘）。
    let log_file = fx.workspace.join("writer-ticks.log");
    let writer_cmd = format!(
        "trap 'echo TERM_EXTRA >> {}; exit 0' TERM; i=0; while true; do i=$((i+1)); echo $i >> {}; sleep 0.03; done",
        log_file.display(),
        log_file.display()
    );
    let writer = fx.start(pipes(&writer_cmd)).await;
    fx.running(&writer.session_id).await;
    let writer_id = writer.instance.instance_id.clone();
    fx.terminals
        .promote_to_job(&writer_id, None)
        .expect("writer promotes to writable job");
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_none(),
        "writable job holds WriteLease"
    );

    // 等至少写入几行。
    for _ in 0..100 {
        if std::fs::read_to_string(&log_file)
            .map(|s| s.lines().count() >= 2)
            .unwrap_or(false)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Suspend：记录 suspended_at，保持 WriteLease，并冻结写入。
    assert_eq!(fx.terminals.suspend(&writer_id), TerminalAnswer::Accepted);
    fx.until(&writer.session_id, |v| v.instance.suspended_at.is_some())
        .await;
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_none(),
        "suspended writable job MUST keep holding WriteLease"
    );
    tokio::time::sleep(Duration::from_millis(80)).await;
    let lines_while_suspended = std::fs::read_to_string(&log_file).unwrap().lines().count();
    tokio::time::sleep(Duration::from_millis(160)).await;
    assert_eq!(
        std::fs::read_to_string(&log_file).unwrap().lines().count(),
        lines_while_suspended,
        "suspended process group must not advance writes"
    );

    // Resume：清除 suspended_at，恢复写入。
    assert_eq!(fx.terminals.resume(&writer_id), TerminalAnswer::Accepted);
    fx.until(&writer.session_id, |v| v.instance.suspended_at.is_none())
        .await;
    let mut resumed_grew = false;
    for _ in 0..100 {
        if std::fs::read_to_string(&log_file).unwrap().lines().count() > lines_while_suspended {
            resumed_grew = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        resumed_grew,
        "resumed process group must continue executing"
    );

    // 再次 Suspend 后 Stop（挂起态写入进程）：必须直接 SIGKILL、forced == true、零额外写盘！
    assert_eq!(fx.terminals.suspend(&writer_id), TerminalAnswer::Accepted);
    fx.until(&writer.session_id, |v| v.instance.suspended_at.is_some())
        .await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    let snapshot_before_stop = std::fs::read_to_string(&log_file).unwrap();

    assert_eq!(fx.terminals.stop(&writer_id), TerminalAnswer::Accepted);
    let writer_ended = fx
        .until(&writer.session_id, |v| {
            matches!(
                v.instance.collection,
                Some(ProcessCollection::Collected { .. })
            )
        })
        .await;
    assert_eq!(
        writer_ended.instance.collection,
        Some(ProcessCollection::Collected { forced: true }),
        "stopping a suspended writable job must force SIGKILL (forced: true): {writer_ended:?}"
    );
    assert_eq!(writer_ended.instance.suspended_at, None);
    let snapshot_after_stop = std::fs::read_to_string(&log_file).unwrap();
    assert_eq!(
        snapshot_after_stop, snapshot_before_stop,
        "suspended writer must produce ZERO extra writes during stop (no SIGCONT!)"
    );
    assert!(
        !snapshot_after_stop.contains("TERM_EXTRA"),
        "SIGTERM handler must never run on suspended writer"
    );
    assert!(
        fx.writes.try_acquire_immediate(ws_scope.clone()).is_some(),
        "WriteLease must release once suspended writer is collected"
    );

    // 2. 挂起态非写保护进程停止：SIGTERM + SIGCONT 协作收束（forced: false, 正常退出码 0）！
    let coop_cmd = "trap 'exit 0' TERM; printf 'COOP_READY\\n'; while true; do sleep 0.05; done";
    let coop = fx.start(ro_pipes(coop_cmd)).await;
    fx.running(&coop.session_id).await;
    let coop_id = coop.instance.instance_id.clone();
    for _ in 0..100 {
        let out = fx.terminals.output(&coop_id);
        let text: String = out
            .chunks
            .iter()
            .map(|c| String::from_utf8_lossy(&decode(&c.data)).into_owned())
            .collect();
        if text.contains("COOP_READY") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(fx.terminals.suspend(&coop_id), TerminalAnswer::Accepted);
    fx.until(&coop.session_id, |v| v.instance.suspended_at.is_some())
        .await;
    assert_eq!(fx.terminals.stop(&coop_id), TerminalAnswer::Accepted);
    let coop_ended = fx
        .until(&coop.session_id, |v| {
            matches!(
                v.instance.collection,
                Some(ProcessCollection::Collected { .. })
            )
        })
        .await;
    assert_eq!(
        coop_ended.instance.collection,
        Some(ProcessCollection::Collected { forced: false }),
        "stopping a suspended non-writer must cooperate via SIGTERM + SIGCONT: {coop_ended:?}"
    );
    assert_eq!(
        coop_ended.instance.state,
        TerminalState::Exited {
            exit: Some(ExecExit::Code { code: 0 })
        }
    );

    // 3. 挂起／停止并发竞态：同拍连续 suspend + stop，随后迟到的 resume 被拒绝，且正常收束无卡死。
    let race = fx.start(ro_pipes("sleep 30")).await;
    fx.running(&race.session_id).await;
    let race_id = race.instance.instance_id.clone();
    assert_eq!(fx.terminals.suspend(&race_id), TerminalAnswer::Accepted);
    assert_eq!(fx.terminals.stop(&race_id), TerminalAnswer::Accepted);
    assert!(
        matches!(
            fx.terminals.resume(&race_id),
            TerminalAnswer::Refused { .. }
        ),
        "resume after stop must be refused immediately"
    );
    fx.until(&race.session_id, |v| {
        matches!(
            v.instance.collection,
            Some(ProcessCollection::Collected { .. })
        )
    })
    .await;

    fx.terminals.close().await;
}
