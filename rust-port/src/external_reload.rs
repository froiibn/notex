use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use serde::{Deserialize, Serialize};

use crate::session::FileStamp;

const MAX_BATCH: usize = 32;

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Disabled,
    #[default]
    Current,
    All,
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct Policy {
    pub scope: Scope,
    pub automatic: bool,
    pub go_to_end: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Ignore,
    Prompt { to_end: bool },
    Reload { to_end: bool },
}

impl Policy {
    pub fn from_legacy(value: &str) -> Self {
        let value = value.trim();
        let (value, scope) = value
            .strip_suffix("Old")
            .map_or((value, Scope::Current), |value| (value, Scope::All));
        let (automatic, go_to_end) = match value {
            "yes" => (false, false),
            "auto" => (true, false),
            "Update2End" => (false, true),
            "autoUpdate2End" => (true, true),
            _ => {
                return Self {
                    scope: Scope::Disabled,
                    ..Self::default()
                };
            }
        };
        Self {
            scope,
            automatic,
            go_to_end,
        }
    }

    pub fn action(
        self,
        visible: bool,
        monitored: bool,
        foreground: bool,
        modified: bool,
    ) -> Action {
        if monitored && !modified {
            return Action::Reload { to_end: true };
        }
        let in_scope = self.scope == Scope::All || self.scope == Scope::Current && visible;
        if !foreground || !(monitored || in_scope) {
            return Action::Ignore;
        }
        let to_end = monitored || self.go_to_end;
        if self.automatic && !modified {
            Action::Reload { to_end }
        } else {
            Action::Prompt { to_end }
        }
    }
}

pub struct Target {
    pub id: usize,
    pub path: PathBuf,
    pub baseline: Option<FileStamp>,
    pub placeholder: bool,
}

pub struct Observation {
    pub target: Target,
    pub stamp: Option<FileStamp>,
}

#[derive(Default)]
pub struct Watcher {
    results: Option<Receiver<Observation>>,
    next: usize,
}

impl Watcher {
    pub fn idle(&self) -> bool {
        self.results.is_none()
    }

    pub fn poll(&mut self) -> Vec<Observation> {
        let mut observations = Vec::new();
        if let Some(receiver) = &self.results {
            loop {
                match receiver.try_recv() {
                    Ok(observation) => observations.push(observation),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.results = None;
                        break;
                    }
                }
            }
        }
        observations
    }

    pub fn request(&mut self, mut targets: Vec<Target>) -> io::Result<()> {
        if !self.idle() || targets.is_empty() {
            return Ok(());
        }
        // Bound pending work, and rotate so every open document is observed.
        let count = targets.len();
        let start = self.next % count;
        targets.rotate_left(start);
        targets.truncate(MAX_BATCH);
        self.next = (start + targets.len()) % count;

        let (sender, receiver) = mpsc::sync_channel(MAX_BATCH);
        std::thread::Builder::new()
            .name("notex-file-status".into())
            .spawn(move || {
                for target in targets {
                    let metadata = if target.placeholder {
                        crate::session_xml::placeholder_metadata(&target.path)
                    } else {
                        fs::metadata(&target.path).map(Some)
                    };
                    let stamp = match metadata {
                        Ok(Some(metadata)) if metadata.is_file() => {
                            Some(FileStamp::from_metadata(&metadata))
                        }
                        Ok(_) => None,
                        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                        Err(_) => continue,
                    };
                    if sender.send(Observation { target, stamp }).is_err() {
                        break;
                    }
                }
            })?;
        self.results = Some(receiver);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_modes_gate_reload_without_discarding_edits() {
        assert_eq!(
            Policy::default().action(true, false, true, false),
            Action::Prompt { to_end: false }
        );
        assert_eq!(
            Policy::default().action(false, false, true, false),
            Action::Ignore
        );
        let all = Policy::from_legacy("autoUpdate2EndOld");
        assert_eq!(
            all.action(false, false, true, false),
            Action::Reload { to_end: true }
        );
        assert_eq!(
            all.action(false, false, true, true),
            Action::Prompt { to_end: true }
        );
        assert_eq!(all.action(false, false, false, false), Action::Ignore);
        assert_eq!(
            Policy::from_legacy("no").action(true, false, true, false),
            Action::Ignore
        );
        assert_eq!(
            Policy::from_legacy("no").action(false, true, false, false),
            Action::Reload { to_end: true }
        );
        assert_eq!(
            Policy::from_legacy("no").action(false, true, false, true),
            Action::Ignore
        );
        assert_eq!(
            Policy::from_legacy("Update2End").action(true, false, true, false),
            Action::Prompt { to_end: true }
        );
    }
}
