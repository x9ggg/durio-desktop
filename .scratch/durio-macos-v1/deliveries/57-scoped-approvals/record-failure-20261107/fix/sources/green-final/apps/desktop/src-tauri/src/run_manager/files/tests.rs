//! 文件工具 ToolCall 的后续步骤只在前一步已交还、序号正是下一步时接受。

use super::*;

fn step(n: u32, last: bool) -> FileStep {
    FileStep {
        tool: FileTool::Edit,
        step: n,
        last,
        op: FileOp::Write {
            path: "/w/a".into(),
            content: String::new(),
        },
    }
}

fn waiting_after(step: u32) -> ToolLife {
    ToolLife {
        file: Some(FileCall {
            tool_call_id: "t".into(),
            step,
            last: false,
            reads: true,
            in_step: false,
            read: None,
        }),
        ..ToolLife::default()
    }
}

#[test]
fn only_the_next_step_of_a_call_that_is_waiting_for_it_is_taken() {
    assert!(
        !ToolLife::default().take_step(&step(1, true)),
        "a call that is not a file tool call has no later steps"
    );
    let mut life = waiting_after(0);
    assert!(!life.take_step(&step(2, true)), "a step out of order");
    assert!(
        !life.take_step(&step(0, true)),
        "the step already handed back"
    );
    assert!(life.take_step(&step(1, false)));
    let call = life.file.as_ref().unwrap();
    assert_eq!(
        (call.step, call.last, call.in_step, call.reads),
        (1, false, true, false)
    );
    assert!(
        !life.take_step(&step(2, true)),
        "not while step 1 is still in progress"
    );
}
