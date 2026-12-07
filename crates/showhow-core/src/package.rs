use crate::{AppError, AssetMetadata, WorkflowData};
use serde::{Deserialize, Serialize};

pub const PACKAGE_VERSION: u32 = 1;
pub const PACKAGE_IMAGES: usize = crate::capture::MAX_PREVIEWS;
pub const PACKAGE_IMAGE_BYTES: usize = crate::capture::MAX_DRAFT_IMAGE_BYTES;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortableManifest {
    pub schema_version: u32,
    pub workflow: WorkflowData<PortableImage>,
}

impl PortableManifest {
    pub fn validate(&self) -> Result<(), AppError> {
        if self.schema_version != PACKAGE_VERSION {
            return Err(AppError::PACKAGE_VERSION);
        }
        self.workflow
            .validate()
            .map_err(|_| AppError::PACKAGE_INVALID)?;
        for step in &self.workflow.steps {
            if let Some(image) = &step.image
                && image.entry != image_entry(step.id)
            {
                return Err(AppError::PACKAGE_INVALID);
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortableImage {
    pub entry: String,
    pub metadata: AssetMetadata,
}

pub fn image_entry(step_id: u64) -> String {
    format!("images/{step_id}.png")
}
