//! Rust 的文件写入/恢复测试使用实际前端控制器；Node 子进程只有模型和 IPC 端口替身，时钟不自行推进。

use std::collections::{HashMap, HashSet};
use std::process::Stdio;
use std::time::Duration;

use durio_protocol::app::{BufferGateEvent, BufferGateRequest, EditorProbeAnswer, OpenedFile};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::watch;

use crate::buffers::Buffers;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProbeReply {
    kind: String,
    id: String,
    workspace_id: String,
    answer: EditorProbeAnswer,
}

pub(crate) struct EditorBridge {
    child: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    answered: HashSet<String>,
    gates: HashSet<String>,
    writes: HashMap<String, watch::Receiver<()>>,
}

impl EditorBridge {
    pub(crate) fn start(workspace_id: &str, file: &OpenedFile) -> Self {
        let mut child = Command::new(super::pinned_node())
            .arg(super::repo_root().join("apps/desktop/src/fixtures/editorBridge.fixture.ts"))
            .arg(json!({ "workspaceId": workspace_id, "file": file }).to_string())
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("fixture INVALID: start Node editor");
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap()).lines();
        Self {
            child,
            input,
            output,
            answered: HashSet::new(),
            gates: HashSet::new(),
            writes: HashMap::new(),
        }
    }

    pub(crate) async fn invoke(&mut self, command: Value) -> Value {
        let finished: Vec<_> = self
            .writes
            .iter()
            .filter(|(_, done)| done.has_changed().is_err())
            .map(|(id, _)| id.clone())
            .collect();
        for id in finished {
            self.exchange(json!({ "kind": "probeDone", "id": id }))
                .await;
            self.writes.remove(&id);
        }
        self.exchange(command).await
    }

    async fn exchange(&mut self, command: Value) -> Value {
        self.input
            .write_all(format!("{command}\n").as_bytes())
            .await
            .expect("fixture INVALID: send editor input");
        let reply = self
            .output
            .next_line()
            .await
            .expect("fixture INVALID: read editor output")
            .expect("fixture INVALID: the editor closed before replying");
        serde_json::from_str(&reply).expect("fixture INVALID: invalid editor output")
    }

    pub(crate) async fn edit_without_a_draft(&mut self, text: &str) {
        let reply = self.type_text(text).await;
        assert_eq!(
            reply,
            json!({ "outgoing": [], "dirty": true, "text": text }),
            "fixture INVALID: the current Monaco buffer must be dirty before it sends any draft"
        );
    }

    pub(crate) async fn type_text(&mut self, text: &str) -> Value {
        self.invoke(json!({ "kind": "edit", "text": text, "revision": 2 }))
            .await
    }

    pub(crate) async fn answer_probe(
        &mut self,
        buffers: &Buffers,
        event: &BufferGateEvent,
    ) -> EditorProbeAnswer {
        let BufferGateEvent::Probe { request } = event else {
            panic!("fixture INVALID: expected an editor probe");
        };
        let result = self.invoke(json!({ "kind": "gate", "event": event })).await;
        let [reply]: [ProbeReply; 1] = serde_json::from_value(result["outgoing"].clone())
            .expect("fixture INVALID: expected a single current editor reply");
        assert_eq!(reply.kind, "probe");
        assert_eq!(reply.id, request.id);
        assert_eq!(reply.workspace_id, request.workspace_id);
        let finished = buffers
            .answer_probe(&reply.id, &reply.workspace_id, reply.answer.clone())
            .unwrap();
        self.writes.insert(reply.id.clone(), finished);
        self.answered.insert(reply.id);
        reply.answer
    }

    pub(crate) async fn wait_for_release(&mut self, event: &BufferGateEvent) {
        let BufferGateEvent::Probe { request } = event else {
            panic!("fixture INVALID: expected an editor probe");
        };
        if let Some(finished) = self.writes.get_mut(&request.id) {
            let _ = tokio::time::timeout(Duration::from_secs(10), finished.changed())
                .await
                .expect("host never released editing after it stopped using the protected model");
        }
    }

    /// 转发产品 Host 发出的实时询问；测试仍必须另行选择，收到询问不等于许可。
    pub(crate) async fn drive_gate(
        &mut self,
        buffers: &Buffers,
        observed: impl Fn() -> Vec<BufferGateEvent>,
    ) -> BufferGateRequest {
        tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                for event in observed() {
                    match &event {
                        BufferGateEvent::Probe { request }
                            if !self.answered.contains(&request.id) =>
                        {
                            self.answer_probe(buffers, &event).await;
                        }
                        BufferGateEvent::Asked { request }
                            if self.gates.insert(request.id.clone()) =>
                        {
                            self.invoke(json!({ "kind": "gate", "event": event })).await;
                            return request.clone();
                        }
                        _ => {}
                    }
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("fixture INVALID: no gate or terminal write outcome")
    }

    pub(crate) async fn close(self) {
        let Self {
            mut child, input, ..
        } = self;
        drop(input);
        assert!(
            child.wait().await.unwrap().success(),
            "fixture INVALID: Node exit"
        );
    }
}
