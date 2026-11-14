use super::{RunManager, ToolKey, ToolLife, unpoisoned};
use crate::git_read;
use crate::shared::now_millis;
use durio_protocol::git_effects::ToolGitEffects;
use std::path::Path;

pub(super) struct Observation {
    root: String,
    before: Result<Option<git_read::Snapshot>, String>,
    started_at: i64,
}

impl ToolLife {
    pub(super) fn observe_git(&mut self, root: &str) {
        if self.git.is_none() {
            let started_at = now_millis();
            self.git = Some(Observation {
                root: root.to_owned(),
                before: git_read::observe(Path::new(root))
                    .map_err(|error| format!("派发前快照读取失败：{error}")),
                started_at,
            });
        }
    }
}

impl RunManager {
    pub(super) fn finish_git(&self, key: &ToolKey) -> Option<ToolGitEffects> {
        if self.step_of(key).is_some_and(|(_, last)| !last) {
            return None;
        }
        let observation = unpoisoned(&self.gate.tools).get_mut(key)?.git.take()?;
        observation.result()
    }
}

impl Observation {
    pub(super) fn result(self) -> Option<ToolGitEffects> {
        self.finish()
            .unwrap_or_else(|detail| Some(ToolGitEffects::NotCollected { detail }))
    }

    fn finish(self) -> Result<Option<ToolGitEffects>, String> {
        let Some(before) = self.before? else {
            return Ok(None);
        };
        let effects = git_read::effects(Path::new(&self.root), &before)
            .map_err(|error| format!("结果到达后快照读取失败：{error}"))?;
        if effects.is_empty() {
            return Ok(Some(ToolGitEffects::Unchanged {
                started_at: self.started_at,
                ended_at: now_millis(),
            }));
        }
        Ok(Some(ToolGitEffects::Changed {
            effects,
            attribution_uncertain: false,
            started_at: self.started_at,
            ended_at: now_millis(),
        }))
    }
}
