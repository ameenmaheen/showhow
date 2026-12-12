use base64::{Engine, engine::general_purpose::STANDARD};
use image::{
    ExtendedColorType, ImageDecoder, ImageEncoder, Limits,
    codecs::png::{PngDecoder, PngEncoder},
};
use serde::{Deserialize, Serialize};
use showhow_core::{
    AppError, AssetMetadata, EncodedPreview, LibraryEntry, MAX_ASSET_HEIGHT, MAX_ASSET_WIDTH,
    MAX_FRAME_SIDE, MAX_WIRE_ID, STORE_VERSION, ScreenshotAsset, ScreenshotEncoder, StoredVersion,
    WorkflowData, WorkflowId, WorkflowRepository,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, BufWriter, Cursor, Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

const FILE_LIMIT: u64 = 56 * 1024 * 1024;
const IMAGE_LIMIT: usize = 32 * 1024 * 1024;
const MAX_RECORDS: usize = 512;
const MAX_ENCODED_PNG: usize = 12 * 1024 * 1024;

pub struct FileWorkflowRepository {
    root: PathBuf,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    schema_version: u32,
    id: String,
    revision: u64,
    workflow: WorkflowData<Image>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    schema_version: u32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Image {
    metadata: AssetMetadata,
    png_base64: String,
}

impl FileWorkflowRepository {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn ensure_root(&self) -> Result<(), AppError> {
        if !self.root.is_absolute() {
            return Err(AppError::STORE_IO);
        }
        for part in self.root.ancestors().collect::<Vec<_>>().into_iter().rev() {
            match fs::symlink_metadata(part) {
                Ok(metadata) if metadata.is_dir() && !is_link(&metadata) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(part)
                        .or_else(|error| {
                            if error.kind() == std::io::ErrorKind::AlreadyExists {
                                Ok(())
                            } else {
                                Err(error)
                            }
                        })
                        .map_err(|_| AppError::STORE_IO)?;
                    let metadata = fs::symlink_metadata(part).map_err(|_| AppError::STORE_IO)?;
                    if !metadata.is_dir() || is_link(&metadata) {
                        return Err(AppError::STORE_IO);
                    }
                }
                _ => return Err(AppError::STORE_IO),
            }
        }
        Ok(())
    }

    fn path(&self, id: &WorkflowId) -> PathBuf {
        self.root.join(format!("{}.json", id.as_str()))
    }

    fn read_record(&self, id: &WorkflowId) -> Result<(Record, Option<u64>), AppError> {
        let file = open_regular(&self.path(id), false)?;
        let metadata = file.metadata().map_err(|_| AppError::STORE_IO)?;
        let modified_at_ms = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .and_then(|duration| u64::try_from(duration.as_millis()).ok());
        if metadata.len() > FILE_LIMIT {
            return Err(AppError::STORE_INVALID);
        }
        let mut bytes = Vec::new();
        BufReader::new(file)
            .take(FILE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| AppError::STORE_IO)?;
        if bytes.len() as u64 > FILE_LIMIT {
            return Err(AppError::STORE_INVALID);
        }
        let header: Header = serde_json::from_slice(&bytes).map_err(|_| AppError::STORE_INVALID)?;
        if header.schema_version != STORE_VERSION {
            return Err(AppError::STORE_VERSION);
        }
        let record: Record = serde_json::from_slice(&bytes).map_err(|_| AppError::STORE_INVALID)?;
        if record.id != id.as_str() || !(1..=MAX_WIRE_ID).contains(&record.revision) {
            return Err(AppError::STORE_INVALID);
        }
        record.workflow.validate()?;
        Ok((record, modified_at_ms))
    }

    fn read(
        &self,
        id: &WorkflowId,
    ) -> Result<(StoredVersion, WorkflowData<EncodedPreview>), AppError> {
        let (record, _) = self.read_record(id)?;
        let mut raw = 0;
        let mut thumbs = 0;
        let workflow = record.workflow.map_images(|image| {
            let pixels = checked_image_bytes(image.metadata)?;
            raw += pixels;
            if raw + thumbs > IMAGE_LIMIT || image.png_base64.len() > MAX_ENCODED_PNG {
                return Err(AppError::STORE_INVALID);
            }
            let encoded = STANDARD
                .decode(image.png_base64)
                .map_err(|_| AppError::STORE_INVALID)?;
            let mut limits = Limits::default();
            limits.max_image_width = Some(image.metadata.width);
            limits.max_image_height = Some(image.metadata.height);
            limits.max_alloc = Some(IMAGE_LIMIT as u64);
            let decoder = PngDecoder::with_limits(Cursor::new(encoded), limits)
                .map_err(|_| AppError::STORE_INVALID)?;
            let m = image.metadata;
            if decoder.dimensions() != (m.width, m.height)
                || decoder.color_type() != image::ColorType::Rgba8
                || decoder.total_bytes() != pixels as u64
            {
                return Err(AppError::STORE_INVALID);
            }
            let mut rgba = vec![0; pixels];
            decoder
                .read_image(&mut rgba)
                .map_err(|_| AppError::STORE_INVALID)?;
            let asset = ScreenshotAsset { rgba, metadata: m };
            let (width, height) = super::fit(m.width, m.height, 640, 360);
            let bytes = super::PngPreviewEncoder
                .thumbnail(&asset, width, height)
                .map_err(|_| AppError::STORE_INVALID)?;
            thumbs += bytes.len();
            if bytes.len() > 512 * 1024 || thumbs > 8 * 1024 * 1024 || raw + thumbs > IMAGE_LIMIT {
                return Err(AppError::STORE_INVALID);
            }
            Ok(EncodedPreview {
                asset,
                bytes,
                width,
                height,
            })
        })?;
        Ok((
            StoredVersion {
                id: id.clone(),
                revision: record.revision,
            },
            workflow,
        ))
    }

    fn ids(&self) -> Result<Vec<WorkflowId>, AppError> {
        let mut ids = Vec::new();
        for (index, entry) in fs::read_dir(&self.root)
            .map_err(|_| AppError::STORE_IO)?
            .enumerate()
        {
            if index >= 4 * MAX_RECORDS {
                return Err(AppError::STORE_INVALID);
            }
            let entry = entry.map_err(|_| AppError::STORE_IO)?;
            if let Some(name) = entry
                .file_name()
                .to_str()
                .and_then(|s| s.strip_suffix(".json"))
                && let Ok(id) = WorkflowId::parse(name.to_owned())
            {
                ids.push(id);
            }
            if ids.len() > MAX_RECORDS {
                return Err(AppError::STORE_INVALID);
            }
        }
        ids.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        Ok(ids)
    }

    fn clean_interrupted(&self) -> Result<(), AppError> {
        for entry in fs::read_dir(&self.root)
            .map_err(|_| AppError::STORE_IO)?
            .take(4 * MAX_RECORDS)
        {
            let entry = entry.map_err(|_| AppError::STORE_IO)?;
            let name = entry.file_name();
            if name
                .to_str()
                .and_then(|s| s.strip_prefix(".stage-"))
                .is_some_and(|id| WorkflowId::parse(id.to_owned()).is_ok())
                && fs::symlink_metadata(entry.path()).is_ok_and(|m| m.is_file() && !is_link(&m))
            {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }
}

impl WorkflowRepository for FileWorkflowRepository {
    fn delete(&self, version: &StoredVersion) -> Result<(), AppError> {
        self.ensure_root()?;
        let lock = open_regular(&self.root.join(".writer-lock"), true)?;
        lock.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => AppError::STORE_BUSY,
            std::fs::TryLockError::Error(_) => AppError::STORE_IO,
        })?;
        let (actual, _) = self.read(&version.id)?;
        if &actual != version {
            return Err(AppError::STORE_CONFLICT);
        }
        std::fs::remove_file(self.path(&version.id)).map_err(|_| AppError::STORE_IO)
    }

    fn list(&self) -> Result<Vec<LibraryEntry>, AppError> {
        self.ensure_root()?;
        self.ids()?
            .into_iter()
            .map(|id| {
                Ok(match self.read_record(&id) {
                    Ok((record, modified_at_ms)) => LibraryEntry {
                        id,
                        modified_at_ms,
                        title: Some(record.workflow.title),
                        revision: Some(record.revision),
                        error: None,
                    },
                    Err(error) => LibraryEntry {
                        id,
                        modified_at_ms: None,
                        title: None,
                        revision: None,
                        error: Some(error),
                    },
                })
            })
            .collect()
    }

    fn load(
        &self,
        id: &WorkflowId,
    ) -> Result<(StoredVersion, WorkflowData<EncodedPreview>), AppError> {
        self.ensure_root()?;
        self.read(id)
    }

    fn save(
        &self,
        previous: Option<&StoredVersion>,
        data: WorkflowData<ScreenshotAsset>,
    ) -> Result<StoredVersion, AppError> {
        data.validate()?;
        self.ensure_root()?;
        let lock = open_regular(&self.root.join(".writer-lock"), true)?;
        lock.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => AppError::STORE_BUSY,
            std::fs::TryLockError::Error(_) => AppError::STORE_IO,
        })?;
        self.clean_interrupted()?;
        let version = if let Some(previous) = previous {
            let (actual, _) = self.read(&previous.id)?;
            if &actual != previous {
                return Err(AppError::STORE_CONFLICT);
            }
            let revision = actual
                .revision
                .checked_add(1)
                .filter(|r| *r <= MAX_WIRE_ID)
                .ok_or(AppError::STORE_INVALID)?;
            StoredVersion {
                id: actual.id,
                revision,
            }
        } else {
            if self.ids()?.len() >= MAX_RECORDS {
                return Err(AppError::STORE_INVALID);
            }
            StoredVersion {
                id: WorkflowId::parse(Uuid::new_v4().to_string())?,
                revision: 1,
            }
        };
        let target = self.path(&version.id);
        let mut raw = 0;
        let workflow = data.map_images(|asset| {
            raw += checked_image_bytes(asset.metadata)?;
            if !asset.valid() || raw > IMAGE_LIMIT {
                return Err(AppError::STORE_INVALID);
            }
            let mut png = Vec::new();
            PngEncoder::new(&mut png)
                .write_image(
                    &asset.rgba,
                    asset.metadata.width,
                    asset.metadata.height,
                    ExtendedColorType::Rgba8,
                )
                .map_err(|_| AppError::STORE_IO)?;
            let png_base64 = STANDARD.encode(png);
            if png_base64.len() > MAX_ENCODED_PNG {
                return Err(AppError::STORE_INVALID);
            }
            Ok(Image {
                metadata: asset.metadata,
                png_base64,
            })
        })?;
        let record = Record {
            schema_version: STORE_VERSION,
            id: version.id.as_str().into(),
            revision: version.revision,
            workflow,
        };
        let stage_path = self.root.join(format!(".stage-{}", Uuid::new_v4()));
        let stage_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&stage_path)
            .map_err(|_| AppError::STORE_IO)?;
        let stage = Stage(stage_path);
        let mut writer = BufWriter::new(stage_file);
        serde_json::to_writer(
            LimitedWriter {
                inner: &mut writer,
                remaining: FILE_LIMIT,
            },
            &record,
        )
        .map_err(|_| AppError::STORE_IO)?;
        writer.flush().map_err(|_| AppError::STORE_IO)?;
        writer
            .get_ref()
            .sync_all()
            .map_err(|_| AppError::STORE_IO)?;
        drop(writer);
        self.ensure_root()?;
        if previous.is_some() {
            // Both paths are siblings. Rust uses a replacing move on Windows.
            // The old name is never removed before publication.
            let metadata = fs::symlink_metadata(&target).map_err(|_| AppError::STORE_IO)?;
            if !metadata.is_file() || is_link(&metadata) {
                return Err(AppError::STORE_IO);
            }
            fs::rename(&stage.0, &target).map_err(publication_error)?;
        } else {
            fs::hard_link(&stage.0, &target).map_err(publication_error)?;
        }
        Ok(version)
    }
}

fn publication_error(error: std::io::Error) -> AppError {
    if cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33)) {
        AppError::STORE_SHARING
    } else {
        AppError::STORE_IO
    }
}

pub(crate) fn checked_image_bytes(m: AssetMetadata) -> Result<usize, AppError> {
    if !(1..=MAX_ASSET_WIDTH).contains(&m.width)
        || !(1..=MAX_ASSET_HEIGHT).contains(&m.height)
        || !(m.width..=MAX_FRAME_SIDE).contains(&m.source_width)
        || !(m.height..=MAX_FRAME_SIDE).contains(&m.source_height)
        || m.dpi == 0
    {
        return Err(AppError::STORE_INVALID);
    }
    Ok(m.width as usize * m.height as usize * 4)
}

fn is_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

fn open_regular(path: &Path, writable: bool) -> Result<File, AppError> {
    let mut options = OpenOptions::new();
    options.read(true).write(writable).create(writable);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(0x0020_0000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    #[cfg(not(windows))]
    if fs::symlink_metadata(path).is_ok_and(|m| is_link(&m)) {
        return Err(AppError::STORE_IO);
    }
    let file = options.open(path).map_err(|_| AppError::STORE_IO)?;
    let metadata = file.metadata().map_err(|_| AppError::STORE_IO)?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err(AppError::STORE_IO);
    }
    Ok(file)
}

struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct LimitedWriter<W> {
    inner: W,
    remaining: u64,
}
impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err(std::io::Error::other("Workflow size limit"));
        }
        let amount = self.inner.write(bytes)?;
        self.remaining -= amount as u64;
        Ok(amount)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests;
