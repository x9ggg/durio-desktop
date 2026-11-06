//! Measurement controls own only natural FIFO writers and explicit Gateway peer command files.
//! They never write ToolLife, invent ToolCall rows, call receive_tool, or send process signals.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use crate::shared::unpoisoned;

struct Fifo {
    path: PathBuf,
    content: Vec<u8>,
    writer: Option<std::fs::File>,
    reader_seen: bool,
    release: Option<Result<(), String>>,
}

pub(super) struct Controls {
    root: PathBuf,
    fifos: Mutex<HashMap<String, Fifo>>,
}

impl Controls {
    pub(super) fn new(area: &Path) -> Self {
        Self { root: area.join("measurement-wire"), fifos: Mutex::default() }
    }

    /// Register release content before starting the real Run, including paths whose reader has
    /// not opened yet. The outer catcher retains the guard even when the test body panics.
    pub(super) fn fifo(&self, name: &str, path: &Path, content: &str) {
        assert!(content.len() < 512, "measurement_61_fixture_invalid: FIFO release must fit PIPE_BUF");
        let status = std::process::Command::new("/usr/bin/mkfifo").arg(path).status().unwrap();
        assert!(status.success(), "measurement_61_fixture_invalid: mkfifo failed");
        let old = unpoisoned(&self.fifos).insert(name.to_owned(), Fifo {
            path: path.to_owned(), content: content.as_bytes().to_vec(), writer: None,
            reader_seen: false, release: None,
        });
        assert!(old.is_none(), "measurement_61_fixture_invalid: duplicate FIFO control");
    }

    pub(super) async fn reader(&self, name: &str) {
        for _ in 0..400 {
            {
                let mut fifos = unpoisoned(&self.fifos);
                let fifo = fifos.get_mut(name).unwrap();
                if fifo.writer.is_some() { return; }
                if let Ok(file) = std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&fifo.path) {
                    fifo.writer = Some(file);
                    fifo.reader_seen = true;
                    return;
                }
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("measurement_61_fixture_invalid: no real FIFO reader arrived");
    }

    pub(super) fn release_fifo(&self, name: &str) -> Result<(), String> {
        let mut fifos = unpoisoned(&self.fifos);
        let fifo = fifos.get_mut(name).ok_or("unknown FIFO")?;
        if let Some(result) = &fifo.release { return result.clone(); }
        if fifo.writer.is_none() {
            match std::fs::OpenOptions::new().write(true).custom_flags(libc::O_NONBLOCK).open(&fifo.path) {
                Ok(file) => { fifo.writer = Some(file); fifo.reader_seen = true; }
                Err(error) => {
                    let result = Err(format!("FIFO has no observable reader at normal release: {error}"));
                    fifo.release = Some(result.clone());
                    return result;
                }
            }
        }
        let result = {
            let mut writer = fifo.writer.take().unwrap();
            writer.write_all(&fifo.content).map_err(|error| error.to_string())
            // writer closes here even if write failed; cleanup never keeps a blocked read alive.
        };
        fifo.release = Some(result.clone());
        result
    }

    pub(super) fn signal(&self, name: &str) -> Result<(), String> {
        if name.contains('/') || name.contains("..") { return Err("invalid actor command".into()); }
        std::fs::create_dir_all(&self.root).map_err(|error| error.to_string())?;
        std::fs::write(self.root.join(name), []).map_err(|error| error.to_string())
    }

    pub(super) fn journal(&self, run_id: &str) -> Option<serde_json::Value> {
        std::fs::read(self.root.join(format!("{run_id}.json"))).ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    }

    pub(super) async fn until_journal(&self, run_id: &str, predicate: impl Fn(&serde_json::Value) -> bool) -> serde_json::Value {
        for _ in 0..400 {
            if let Some(value) = self.journal(run_id) && predicate(&value) { return value; }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("measurement_61_fixture_invalid: explicit wire actor did not reach its causal barrier");
    }

    pub(super) async fn release(&self, wire: bool) -> serde_json::Value {
        let names: Vec<_> = unpoisoned(&self.fifos).keys().cloned().collect();
        let released: Vec<_> = names.iter().map(|name| {
            let result = self.release_fifo(name);
            serde_json::json!({"name": name, "ok": result.is_ok(), "result": format!("{result:?}")})
        }).collect();
        let mut lanes = serde_json::json!({"enabled": wire, "complete": !wire});
        if wire {
            let signal = self.signal("release-all");
            if signal.is_ok() {
                for _ in 0..400 {
                    let state = std::fs::read(self.root.join("state.json")).ok()
                        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
                    if let Some(state) = state && state["lanes"].as_array().is_some_and(|items| items.iter()
                        .all(|lane| lane["held"].as_u64() == Some(0) && lane["released"].as_bool() == Some(true))) {
                        lanes = serde_json::json!({"enabled": true, "complete": true, "state": state});
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            } else { lanes["error"] = format!("{signal:?}").into(); }
        }
        let fifos = unpoisoned(&self.fifos);
        let fifo_complete = fifos.values().all(|fifo| fifo.reader_seen && fifo.writer.is_none() && fifo.release.as_ref().is_some_and(Result::is_ok));
        serde_json::json!({"complete": fifo_complete && lanes["complete"] == true, "fifo_writers_closed": fifo_complete,
            "fifo_releases": released, "frame_lanes": lanes, "no_fixture_processes_created": true})
    }
}
