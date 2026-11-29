// Reference the public APIs without starting input hooks or injecting input.
pub use enigo::{Enigo, Keyboard, Mouse};
pub use image::RgbaImage;
pub use printpdf::PdfDocument;
pub use rdev::listen;
pub use serde::{Deserialize, Serialize};
pub use serde_json::{from_str, to_string};
pub use xcap::Window;
pub use zip::{ZipArchive, ZipWriter};

use std::io::{Cursor, Read, Write};

const MAX_JSON: usize = 4096;
const MAX_ARCHIVE: usize = 8192;
const MAX_STEPS: usize = 32;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    ClickTarget {},
    F8 {},
    SensitiveFixture {},
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Idle,
    Recording,
    Paused,
    Reviewing,
    Replaying,
}

pub struct Session {
    phase: Phase,
    steps: Vec<Action>,
}

impl Session {
    pub fn new() -> Self {
        Self {
            phase: Phase::Idle,
            steps: Vec::new(),
        }
    }

    pub fn change(&mut self, next: Phase) -> bool {
        use Phase::*;
        match (self.phase, next) {
            (Idle, Recording)
            | (Recording, Paused | Reviewing)
            | (Paused, Recording | Reviewing) => {
                self.phase = next;
                true
            }
            _ => false,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn capture(&mut self, action: Action) -> bool {
        if self.phase == Phase::Recording
            && self.steps.len() < MAX_STEPS
            && !matches!(action, Action::SensitiveFixture {})
        {
            self.steps.push(action);
            return true;
        }
        false
    }

    pub fn approve_replay(&mut self, approved: bool) -> bool {
        if approved && self.phase == Phase::Reviewing {
            self.phase = Phase::Replaying;
            return true;
        }
        false
    }

    pub fn authorize_step(
        &mut self,
        action: Action,
        target_matches: bool,
        individual_approval: bool,
    ) -> bool {
        if self.phase != Phase::Replaying {
            return false;
        }
        if !target_matches
            || (matches!(action, Action::SensitiveFixture {}) && !individual_approval)
        {
            self.stop_replay();
            return false;
        }
        true
    }

    pub fn stop_replay(&mut self) {
        if self.phase == Phase::Replaying {
            self.phase = Phase::Reviewing;
        }
    }

    pub fn reviewed_workflow(&self) -> Option<Workflow> {
        (self.phase == Phase::Reviewing).then(|| Workflow {
            version: 1,
            steps: self.steps.clone(),
        })
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Workflow {
    version: u8,
    steps: Vec<Action>,
}

pub fn decode(bytes: &[u8]) -> Result<Workflow, &'static str> {
    if bytes.len() > MAX_JSON {
        return Err("workflow too large");
    }
    let workflow: Workflow = from_str(std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8")?)
        .map_err(|_| "invalid workflow")?;
    if workflow.version != 1 || workflow.steps.len() > MAX_STEPS {
        return Err("unsupported version or step count");
    }
    Ok(workflow)
}

pub fn pack(workflow: &Workflow) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let json = to_string(workflow)?;
    decode(json.as_bytes())?;
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    archive.start_file("actions.json", zip::write::SimpleFileOptions::default())?;
    archive.write_all(json.as_bytes())?;
    Ok(archive.finish()?.into_inner())
}

pub fn unpack(bytes: &[u8]) -> Result<Workflow, Box<dyn std::error::Error>> {
    if bytes.len() > MAX_ARCHIVE {
        return Err("archive too large".into());
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    if archive.len() != 1 {
        return Err("unexpected archive entries".into());
    }
    let entry = archive.by_index(0)?;
    if entry.name()? != "actions.json" || !entry.is_file() || entry.is_symlink() {
        return Err("unexpected archive path or type".into());
    }
    let mut data = Vec::new();
    entry.take((MAX_JSON + 1) as u64).read_to_end(&mut data)?;
    Ok(decode(&data)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_the_versioned_workflow() {
        let workflow =
            decode(br#"{"version":1,"steps":[{"type":"click_target"},{"type":"f8"}]}"#).unwrap();
        assert_eq!(unpack(&pack(&workflow).unwrap()).unwrap(), workflow);
    }

    #[test]
    fn rejects_unknown_actions_typed_text_and_unsupported_versions() {
        for invalid in [
            br#"{"version":1,"steps":[{"type":"shell"}]}"#.as_slice(),
            br#"{"version":1,"steps":[{"type":"f8","text":"synthetic"}]}"#,
            br#"{"version":2,"steps":[]}"#,
        ] {
            assert!(decode(invalid).is_err());
        }
    }

    #[test]
    fn rejects_unsafe_archive_paths_and_oversized_data() {
        let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
        archive
            .start_file("../actions.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(br#"{"version":1,"steps":[]}"#).unwrap();
        assert!(unpack(&archive.finish().unwrap().into_inner()).is_err());
        assert!(unpack(&[0; MAX_ARCHIVE + 1]).is_err());
        assert!(decode(&[b' '; MAX_JSON + 1]).is_err());
    }

    #[test]
    fn exercises_recording_lifecycle_and_excludes_replay_capture() {
        let mut session = Session::new();
        session.capture(Action::F8 {});
        assert!(session.change(Phase::Recording));
        session.capture(Action::ClickTarget {});
        assert!(session.change(Phase::Paused));
        session.capture(Action::F8 {});
        assert!(session.change(Phase::Recording));
        session.capture(Action::F8 {});
        assert!(session.change(Phase::Reviewing));
        assert!(session.approve_replay(true));
        assert!(!session.change(Phase::Recording));
        session.capture(Action::ClickTarget {});
        assert_eq!(session.steps, [Action::ClickTarget {}, Action::F8 {}]);
    }

    #[test]
    fn blocks_unapproved_mismatched_and_cancelled_replay() {
        let mut session = Session::new();
        assert!(session.change(Phase::Recording));
        assert!(session.change(Phase::Reviewing));
        assert!(!session.approve_replay(false));
        assert!(!session.authorize_step(Action::F8 {}, true, true));
        assert!(session.approve_replay(true));
        assert!(!session.authorize_step(Action::SensitiveFixture {}, true, false));
        assert!(session.approve_replay(true));
        assert!(session.authorize_step(Action::SensitiveFixture {}, true, true));
        assert!(!session.authorize_step(Action::F8 {}, false, true));
        assert!(session.approve_replay(true));
        session.stop_replay();
        assert!(!session.authorize_step(Action::F8 {}, true, true));
    }
}
