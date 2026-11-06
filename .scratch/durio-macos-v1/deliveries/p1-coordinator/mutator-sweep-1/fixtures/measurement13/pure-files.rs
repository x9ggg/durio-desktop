// 仅附加到隔离测量副本的 run_manager/files.rs；只有内存状态和 UI 通知。
#[cfg(test)]
mod sweep_memory_files {
    use super::*;

    fn call(in_step: bool) -> ToolLife {
        ToolLife {
            file: Some(FileCall {
                tool_call_id: "file-call".into(),
                step: 1,
                last: false,
                reads: false,
                in_step,
                read: None,
            }),
            ..ToolLife::default()
        }
    }

    fn read(step: u32) -> FileStep {
        FileStep {
            tool: FileTool::Read,
            step,
            last: true,
            op: FileOp::Read { path: "notes.md".into() },
        }
    }

    #[test]
    fn only_a_file_call_with_a_finished_previous_step_accepts_the_next_number() {
        assert!(!ToolLife::default().take_step(&read(2)), "shell call has no file steps");
        for (in_step, incoming) in [(true, 2), (false, 3)] {
            let mut life = call(in_step);
            assert!(!life.take_step(&read(incoming)), "busy or out-of-order step is refused");
            let current = life.file.as_ref().unwrap();
            assert_eq!(current.step, 1, "refused step did not advance the call");
            assert_eq!(current.in_step, in_step);
        }
    }

    #[test]
    fn accepted_steps_keep_their_number_kind_and_completion_boundary() {
        let mut life = call(false);
        assert!(life.take_step(&read(2)));
        let current = life.file.as_ref().unwrap();
        assert_eq!((current.step, current.last, current.reads, current.in_step), (2, true, true, true));
        assert!(!life.take_step(&read(3)), "a second step cannot overtake the current one");

        // 模拟已交还的上一动作，再交下一个普通写动作；不构造 RunManager 或执行文件 I/O。
        life.file.as_mut().unwrap().in_step = false;
        let write = FileStep {
            tool: FileTool::Write,
            step: 3,
            last: false,
            op: FileOp::Write { path: "notes.md".into(), content: "new".into() },
        };
        assert!(life.take_step(&write));
        let current = life.file.as_ref().unwrap();
        assert_eq!((current.step, current.last, current.reads, current.in_step), (3, false, false, true));
    }

    #[test]
    fn finishing_one_writer_keeps_the_other_writers_busy_and_announces_the_remaining_paths() {
        let busy = BusyMap::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        let notify: Notify = Arc::new(move |event| {
            if let UiEvent::FilesBusy(paths) = event {
                sink.lock().unwrap().push(paths);
            }
        });
        let first = Busy::new(&busy, &notify, "workspace", "same.md".into());
        let second = Busy::new(&busy, &notify, "workspace", "same.md".into());
        let other = Busy::new(&busy, &notify, "workspace", "other.md".into());
        drop(first);
        assert_eq!(busy_in(&busy, "workspace").paths, ["other.md", "same.md"]);
        drop(second);
        let remaining = busy_in(&busy, "workspace");
        assert_eq!(remaining.paths, ["other.md"]);
        assert_eq!(seen.lock().unwrap().last(), Some(&remaining));
        drop(other);
        assert!(busy_in(&busy, "workspace").paths.is_empty());
    }
}
