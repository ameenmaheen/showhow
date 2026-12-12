use crate::{Action, AppError, EncodedPreview, ScreenshotAsset, SessionState};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const STORE_VERSION: u32 = 1;
pub const MAX_WIRE_ID: u64 = (1 << 53) - 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct WorkflowId(String);

impl WorkflowId {
    pub fn parse(value: String) -> Result<Self, AppError> {
        if value.len() != 36
            || !value.bytes().enumerate().all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => byte == b'-',
                14 => byte == b'4',
                19 => b"89ab".contains(&byte),
                _ => byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte),
            })
        {
            return Err(AppError::STORE_INVALID);
        }
        Ok(Self(value))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredVersion {
    pub id: WorkflowId,
    pub revision: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryEntry {
    pub id: WorkflowId,
    pub modified_at_ms: Option<u64>,
    pub title: Option<String>,
    pub revision: Option<u64>,
    pub error: Option<AppError>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistenceStatus {
    pub state: SessionState,
    pub revision: u64,
    pub content_revision: u64,
    pub stored: Option<StoredVersion>,
    pub dirty: bool,
    pub busy: bool,
    pub can_save: bool,
    pub previous_pixels_may_be_sensitive: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowData<I> {
    pub title: String,
    pub description: String,
    pub next_step_id: u64,
    #[serde(
        deserialize_with = "bounded_steps",
        bound(deserialize = "I: Deserialize<'de>")
    )]
    pub steps: Vec<StoredStep<I>>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoredStep<I> {
    pub id: u64,
    pub instruction: String,
    pub source: StoredSource,
    pub image: Option<I>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum StoredSource {
    Recorded { sequence: usize, action: Action },
    Manual,
}

impl<I> WorkflowData<I> {
    pub fn validate(&self) -> Result<(), AppError> {
        use crate::workflow::valid_text;
        if self.steps.len() > crate::coordinator::MAX_ACTIONS
            || !valid_text(&self.title, 160, false)
            || !valid_text(&self.description, 2_000, true)
            || !(1..MAX_WIRE_ID).contains(&self.next_step_id)
        {
            return Err(AppError::STORE_INVALID);
        }
        let mut ids = BTreeSet::new();
        let mut sequences = BTreeSet::new();
        let mut images = 0;
        for step in &self.steps {
            if !(1..self.next_step_id).contains(&step.id)
                || !ids.insert(step.id)
                || !valid_text(&step.instruction, 2_000, false)
            {
                return Err(AppError::STORE_INVALID);
            }
            match step.source {
                StoredSource::Recorded { sequence, action } => {
                    if !(1..=crate::coordinator::MAX_ACTIONS).contains(&sequence)
                        || !sequences.insert(sequence)
                        || !valid_action(action)
                    {
                        return Err(AppError::STORE_INVALID);
                    }
                }
                StoredSource::Manual if step.image.is_some() => {
                    return Err(AppError::STORE_INVALID);
                }
                StoredSource::Manual => {}
            }
            images += usize::from(step.image.is_some());
        }
        if images > crate::capture::MAX_PREVIEWS {
            return Err(AppError::STORE_INVALID);
        }
        Ok(())
    }

    pub fn map_images<J>(
        self,
        mut map: impl FnMut(I) -> Result<J, AppError>,
    ) -> Result<WorkflowData<J>, AppError> {
        let steps = self
            .steps
            .into_iter()
            .map(|step| {
                Ok(StoredStep {
                    id: step.id,
                    instruction: step.instruction,
                    source: step.source,
                    image: step.image.map(&mut map).transpose()?,
                })
            })
            .collect::<Result<Vec<_>, AppError>>()?;
        Ok(WorkflowData {
            title: self.title,
            description: self.description,
            next_step_id: self.next_step_id,
            steps,
        })
    }
}

fn bounded_steps<'de, D, I>(deserializer: D) -> Result<Vec<StoredStep<I>>, D::Error>
where
    D: serde::Deserializer<'de>,
    I: Deserialize<'de>,
{
    struct Visitor<I>(std::marker::PhantomData<I>);
    impl<'de, I: Deserialize<'de>> serde::de::Visitor<'de> for Visitor<I> {
        type Value = Vec<StoredStep<I>>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a bounded workflow step list")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut steps = Vec::new();
            while steps.len() < crate::coordinator::MAX_ACTIONS {
                let Some(step) = seq.next_element()? else {
                    return Ok(steps);
                };
                steps.push(step);
            }
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some() {
                return Err(serde::de::Error::custom("Workflow step limit exceeded"));
            }
            Ok(steps)
        }
    }
    deserializer.deserialize_seq(Visitor(std::marker::PhantomData))
}

fn valid_action(action: Action) -> bool {
    let point = match action {
        Action::Click { point, .. } => point,
        Action::Scroll { delta: 0, .. } => return false,
        Action::Scroll { point, .. } => point,
        Action::Shortcut { .. } => return true,
    };
    (0..point.width).contains(&point.x) && (0..point.height).contains(&point.y)
}

pub trait WorkflowRepository: Send + Sync {
    fn list(&self) -> Result<Vec<LibraryEntry>, AppError>;
    fn delete(&self, _version: &StoredVersion) -> Result<(), AppError> {
        Err(AppError::UNSUPPORTED)
    }
    fn load(
        &self,
        id: &WorkflowId,
    ) -> Result<(StoredVersion, WorkflowData<EncodedPreview>), AppError>;
    fn save(
        &self,
        previous: Option<&StoredVersion>,
        data: WorkflowData<ScreenshotAsset>,
    ) -> Result<StoredVersion, AppError>;
}
