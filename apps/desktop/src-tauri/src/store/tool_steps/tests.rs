//! 文件工具的逐步记录：先登记后记结局、结局只写一次、最后一步与 ToolCall 同一事务结束、各步输出可供读取核对。

use super::*;
use crate::store::runs::tests::{Fx, accept, fx};
use crate::store::tools::{NewToolCall, ToolEnd};

/// 在 Run 上登记一次已提出的 edit ToolCall，返回其身份。
fn edit_call(fx: &mut Fx, run_id: &str) -> String {
    fx.store
        .conn
        .execute_batch(&format!(
            "INSERT INTO model_request VALUES ('{run_id}-q', '{run_id}', 1, 'agent', 1);
             INSERT INTO tool_call_proposal VALUES ('{run_id}', 'call_e', '{run_id}-q');"
        ))
        .unwrap();
    fx.store
        .register_tool_call(&NewToolCall {
            run_id,
            provider_call_id: "call_e|fc",
            model_call_id: "call_e",
            tool: "edit",
            command: "edit a.txt",
            workspace_root: "/ws",
            executor: "executionSupervisor",
            proposed_by: &format!("{run_id}-q"),
        })
        .unwrap()
}

fn begin(fx: &mut Fx, tool_call_id: &str, step: u32, op: &str) -> rusqlite::Result<()> {
    fx.store.begin_tool_step(&NewToolStep {
        tool_call_id,
        step,
        op,
        target: Some("/ws/a.txt"),
    })
}

fn exited<'a>(state: &'a ToolEnd, output: &'a BlobRef) -> ToolCallEnd<'a> {
    ToolCallEnd {
        git_effects: None,
        state,
        output: Some(output),
        stop_requested: false,
        host_stop: None,
        process: None,
    }
}

fn blob(fx: &Fx, text: &str) -> BlobRef {
    fx.blobs.put(text.as_bytes(), "text/plain").unwrap()
}

/// (状态, 输出) of each step, in order.
fn steps(fx: &Fx, tool_call_id: &str) -> Vec<(String, Option<String>)> {
    fx.store
        .conn
        .prepare("SELECT state, output_blob FROM tool_step WHERE tool_call_id = ?1 ORDER BY step")
        .unwrap()
        .query_map([tool_call_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

fn call_state(fx: &Fx, tool_call_id: &str) -> String {
    fx.store
        .conn
        .query_row(
            "SELECT state FROM tool_call WHERE id = ?1",
            [tool_call_id],
            |r| r.get(0),
        )
        .unwrap()
}

#[test]
fn an_earlier_step_ends_on_its_own_and_the_last_ends_the_call_with_it() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let call = edit_call(&mut fx, "r1");
    let ok = ToolEnd::Exited {
        exit_code: 0,
        signal: None,
    };
    let (read, written) = (blob(&fx, "before\n"), blob(&fx, ""));

    begin(&mut fx, &call, 0, "read").unwrap();
    assert_eq!(steps(&fx, &call), [("running".into(), None)]);
    assert_eq!(
        fx.store.recorded_tool_output("r1", "call_e|fc").unwrap(),
        Some(vec![])
    );
    fx.store
        .finish_tool_step(&call, 0, &exited(&ok, &read), false)
        .unwrap();
    assert_eq!(
        call_state(&fx, &call),
        "running",
        "an earlier step does not end the call"
    );
    assert_eq!(
        fx.store.recorded_tool_output("r1", "call_e|fc").unwrap(),
        Some(vec![read.id().to_owned()]),
        "what the read handed over may be read back by its call"
    );

    begin(&mut fx, &call, 1, "write").unwrap();
    fx.store
        .finish_tool_step(&call, 1, &exited(&ok, &written), true)
        .unwrap();
    assert_eq!(call_state(&fx, &call), "exited");
    let mut outputs = fx
        .store
        .recorded_tool_output("r1", "call_e|fc")
        .unwrap()
        .unwrap();
    outputs.sort();
    let mut expected = vec![read.id().to_owned(), written.id().to_owned()];
    expected.sort();
    assert_eq!(outputs, expected);
    assert_eq!(
        fx.store.recorded_tool_output("r1", "other|fc").unwrap(),
        None
    );
}

#[test]
fn a_step_is_registered_once_and_its_end_is_written_once() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let call = edit_call(&mut fx, "r1");
    let stopped = ToolEnd::NotStarted {
        detail: "Run 已停止".into(),
    };
    let none = ToolCallEnd {
        git_effects: None,
        state: &stopped,
        output: None,
        stop_requested: true,
        host_stop: Some("用户请求停止"),
        process: None,
    };

    begin(&mut fx, &call, 0, "read").unwrap();
    assert!(
        begin(&mut fx, &call, 0, "read").is_err(),
        "the same step twice"
    );
    assert!(
        fx.store.finish_tool_step(&call, 1, &none, true).is_err(),
        "a step never registered has no end to write"
    );
    fx.store.finish_tool_step(&call, 0, &none, true).unwrap();
    assert!(fx.store.finish_tool_step(&call, 0, &none, true).is_err());
    assert_eq!(steps(&fx, &call), [("notStarted".into(), None)]);
    assert_eq!(call_state(&fx, &call), "notStarted");
    assert!(begin(&mut fx, "no-such-call", 0, "read").is_err());
}

#[test]
fn when_the_call_cannot_end_the_last_step_does_not_end_either() {
    let mut fx = fx();
    accept(&mut fx, "r1");
    let call = edit_call(&mut fx, "r1");
    begin(&mut fx, &call, 0, "write").unwrap();
    fx.store.inject_failure_for_test(
        "CREATE TRIGGER fail_call BEFORE UPDATE OF state ON tool_call
         BEGIN SELECT RAISE(ABORT, 'injected'); END",
    );
    let ok = ToolEnd::Exited {
        exit_code: 0,
        signal: None,
    };
    let output = blob(&fx, "");

    assert!(
        fx.store
            .finish_tool_step(&call, 0, &exited(&ok, &output), true)
            .is_err()
    );
    assert_eq!(
        steps(&fx, &call),
        [("running".into(), None)],
        "one transaction: no step end without the call's end"
    );
}
