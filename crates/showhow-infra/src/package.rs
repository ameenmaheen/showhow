use crate::{
    PngPreviewEncoder, encode_png, fit, pdf::publish_new_file, workflow_store::checked_image_bytes,
};
use image::{ImageDecoder, Limits, codecs::png::PngDecoder};
use serde::Deserialize;
use showhow_core::{
    AppError, EncodedPreview, ExportControl, PACKAGE_IMAGE_BYTES, PACKAGE_IMAGES, PACKAGE_VERSION,
    PortableImage, PortableManifest, ScreenshotAsset, ScreenshotEncoder, WorkflowData, image_entry,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{Cursor, Read, Write},
    path::Path,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const ARCHIVE_LIMIT: usize = 56 * 1024 * 1024;
const MANIFEST_LIMIT: usize = 16 * 1024 * 1024;
const PNG_LIMIT: usize = 9 * 1024 * 1024;

pub fn export_package(
    destination: &Path,
    data: WorkflowData<ScreenshotAsset>,
    control: &ExportControl,
) -> Result<(), AppError> {
    let bytes = encode(data, control)?;
    publish_new_file(destination, &bytes, "showhow", control)
}

pub fn read_package(
    path: &Path,
    control: &ExportControl,
) -> Result<WorkflowData<EncodedPreview>, AppError> {
    control.check()?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("showhow"))
    {
        return Err(AppError::PACKAGE_INVALID);
    }
    let file = File::open(path).map_err(|_| AppError::PACKAGE_IO)?;
    let metadata = file.metadata().map_err(|_| AppError::PACKAGE_IO)?;
    if !metadata.is_file() || metadata.len() > ARCHIVE_LIMIT as u64 {
        return Err(AppError::PACKAGE_INVALID);
    }
    let mut bytes = Vec::new();
    let mut buf = [0; 64 * 1024];
    let mut reader = file.take((ARCHIVE_LIMIT + 1) as u64);
    loop {
        control.check()?;
        let count = reader.read(&mut buf).map_err(|_| AppError::PACKAGE_IO)?;
        if count == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..count]);
    }
    decode(&bytes, control)
}

fn encode(
    data: WorkflowData<ScreenshotAsset>,
    control: &ExportControl,
) -> Result<Vec<u8>, AppError> {
    data.validate().map_err(|_| AppError::PACKAGE_INVALID)?;
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut names = data
        .steps
        .iter()
        .filter(|step| step.image.is_some())
        .map(|step| image_entry(step.id))
        .collect::<Vec<_>>()
        .into_iter();
    let mut total = 0;
    let workflow = data.map_images(|asset| {
        control.check()?;
        let entry = names.next().ok_or(AppError::INTERNAL)?;
        if !asset.valid() {
            return Err(AppError::PACKAGE_INVALID);
        }
        total += asset.rgba.len();
        if total > PACKAGE_IMAGE_BYTES {
            return Err(AppError::PACKAGE_INVALID);
        }
        let m = asset.metadata;
        let mut png = Vec::new();
        encode_png(&asset.rgba, m.width, m.height, &mut png).map_err(|_| AppError::PACKAGE_IO)?;
        if png.len() > PNG_LIMIT {
            return Err(AppError::PACKAGE_INVALID);
        }
        writer
            .start_file(&entry, options)
            .map_err(|_| AppError::PACKAGE_IO)?;
        writer.write_all(&png).map_err(|_| AppError::PACKAGE_IO)?;
        Ok(PortableImage { entry, metadata: m })
    })?;
    let manifest = PortableManifest {
        schema_version: PACKAGE_VERSION,
        workflow,
    };
    let json = serde_json::to_vec(&manifest).map_err(|_| AppError::PACKAGE_IO)?;
    if json.len() > MANIFEST_LIMIT {
        return Err(AppError::PACKAGE_INVALID);
    }
    control.check()?;
    writer
        .start_file("manifest.json", options)
        .map_err(|_| AppError::PACKAGE_IO)?;
    writer.write_all(&json).map_err(|_| AppError::PACKAGE_IO)?;
    let bytes = writer
        .finish()
        .map_err(|_| AppError::PACKAGE_IO)?
        .into_inner();
    if bytes.len() > ARCHIVE_LIMIT {
        return Err(AppError::PACKAGE_INVALID);
    }
    Ok(bytes)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    schema_version: u32,
}

fn decode(bytes: &[u8], control: &ExportControl) -> Result<WorkflowData<EncodedPreview>, AppError> {
    control.check()?;
    let names = envelope(bytes)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|_| AppError::PACKAGE_INVALID)?;
    if archive.len() != names.len() {
        return Err(AppError::PACKAGE_INVALID);
    }
    let mut entries = names
        .into_iter()
        .enumerate()
        .map(|(i, name)| (name, i))
        .collect::<BTreeMap<_, _>>();
    let manifest = entries
        .remove("manifest.json")
        .ok_or(AppError::PACKAGE_INVALID)?;
    let json = entry_bytes(&mut archive, manifest, "manifest.json", MANIFEST_LIMIT)?;
    let version: Version = serde_json::from_slice(&json).map_err(|_| AppError::PACKAGE_INVALID)?;
    if version.schema_version != PACKAGE_VERSION {
        return Err(AppError::PACKAGE_VERSION);
    }
    let manifest: PortableManifest =
        serde_json::from_slice(&json).map_err(|_| AppError::PACKAGE_INVALID)?;
    manifest.validate()?;
    if entries.len()
        != manifest
            .workflow
            .steps
            .iter()
            .filter(|step| step.image.is_some())
            .count()
    {
        return Err(AppError::PACKAGE_INVALID);
    }
    let mut retained = 0;
    let mut previews = 0;
    manifest.workflow.map_images(|image| {
        control.check()?;
        let index = entries
            .remove(image.entry.as_str())
            .ok_or(AppError::PACKAGE_INVALID)?;
        let m = image.metadata;
        let raw = checked_image_bytes(m).map_err(|_| AppError::PACKAGE_INVALID)?;
        retained += raw;
        if retained + previews > PACKAGE_IMAGE_BYTES {
            return Err(AppError::PACKAGE_INVALID);
        }
        let png = entry_bytes(&mut archive, index, &image.entry, PNG_LIMIT)?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(m.width);
        limits.max_image_height = Some(m.height);
        limits.max_alloc = Some(PACKAGE_IMAGE_BYTES as u64);
        let decoder = PngDecoder::with_limits(Cursor::new(png), limits)
            .map_err(|_| AppError::PACKAGE_INVALID)?;
        if decoder.dimensions() != (m.width, m.height)
            || decoder.color_type() != image::ColorType::Rgba8
            || decoder.total_bytes() != raw as u64
            || decoder.is_apng().map_err(|_| AppError::PACKAGE_INVALID)?
        {
            return Err(AppError::PACKAGE_INVALID);
        }
        let mut rgba = vec![0; raw];
        decoder
            .read_image(&mut rgba)
            .map_err(|_| AppError::PACKAGE_INVALID)?;
        let asset = ScreenshotAsset { rgba, metadata: m };
        let (width, height) = fit(m.width, m.height, 640, 360);
        let bytes = PngPreviewEncoder
            .thumbnail(&asset, width, height)
            .map_err(|_| AppError::PACKAGE_INVALID)?;
        previews += bytes.len();
        if bytes.len() > 512 * 1024
            || previews > 8 * 1024 * 1024
            || previews + retained > PACKAGE_IMAGE_BYTES
        {
            return Err(AppError::PACKAGE_INVALID);
        }
        Ok(EncodedPreview {
            asset,
            bytes,
            width,
            height,
        })
    })
}

fn entry_bytes(
    archive: &mut ZipArchive<Cursor<&[u8]>>,
    index: usize,
    name: &str,
    limit: usize,
) -> Result<Vec<u8>, AppError> {
    let entry = archive
        .by_index(index)
        .map_err(|_| AppError::PACKAGE_INVALID)?;
    if entry.name().map_err(|_| AppError::PACKAGE_INVALID)? != name || entry.size() > limit as u64 {
        return Err(AppError::PACKAGE_INVALID);
    }
    let size = entry.size() as usize;
    let mut bytes = Vec::with_capacity(size);
    entry
        .take((limit + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| AppError::PACKAGE_INVALID)?;
    if bytes.len() != size {
        return Err(AppError::PACKAGE_INVALID);
    }
    Ok(bytes)
}

// Validate the deliberately narrow v1 ZIP envelope before asking the general
// ZIP reader to interpret it. Every data range must be disjoint and accounted
// for, and only classic, single-disk Stored entries with explicit sizes fit.
fn envelope(bytes: &[u8]) -> Result<Vec<&str>, AppError> {
    let invalid = AppError::PACKAGE_INVALID;
    if !(22..=ARCHIVE_LIMIT).contains(&bytes.len()) {
        return Err(invalid);
    }
    let end = bytes.len() - 22;
    let e = &bytes[end..];
    if &e[..4] != b"PK\x05\x06" || e[4..8] != [0; 4] || e[8..10] != e[10..12] || e[20..22] != [0; 2]
    {
        return Err(invalid);
    }
    let count = u16_at(e, 10);
    let offset = u32_at(e, 16);
    if !(1..=PACKAGE_IMAGES + 1).contains(&count) || offset.checked_add(u32_at(e, 12)) != Some(end)
    {
        return Err(invalid);
    }
    let mut central = offset;
    let mut ranges = Vec::with_capacity(count);
    let mut names = Vec::with_capacity(count);
    let mut unique = BTreeSet::new();
    for _ in 0..count {
        let c = bytes.get(central..central + 46).ok_or(invalid)?;
        let flags = u16_at(c, 8);
        let attrs = u32_at(c, 38);
        if &c[..4] != b"PK\x01\x02"
            || flags & !0x800 != 0
            || u16_at(c, 10) != 0
            || c[30..36] != [0; 6]
            || c[20..24] != c[24..28]
            || attrs & 0x410 != 0
            || !matches!((attrs >> 16) & 0xf000, 0 | 0x8000)
            || u16_at(c, 6) > 20
        {
            return Err(invalid);
        }
        let name_len = u16_at(c, 28);
        if !(1..=32).contains(&name_len) {
            return Err(invalid);
        }
        let name_bytes = bytes
            .get(central + 46..central + 46 + name_len)
            .ok_or(invalid)?;
        let name = std::str::from_utf8(name_bytes).map_err(|_| invalid)?;
        if !valid_name(name) || !unique.insert(name) {
            return Err(invalid);
        }
        let size = u32_at(c, 24);
        if size
            > if name == "manifest.json" {
                MANIFEST_LIMIT
            } else {
                PNG_LIMIT
            }
        {
            return Err(invalid);
        }
        let local = u32_at(c, 42);
        if local >= offset {
            return Err(invalid);
        }
        let l = bytes.get(local..local + 30).ok_or(invalid)?;
        if &l[..4] != b"PK\x03\x04"
            || l[4..26] != c[6..28]
            || u16_at(l, 26) != name_len
            || u16_at(l, 28) != 0
            || bytes.get(local + 30..local + 30 + name_len) != Some(name_bytes)
        {
            return Err(invalid);
        }
        let finish = local + 30 + name_len + size;
        if finish > offset {
            return Err(invalid);
        }
        ranges.push((local, finish));
        names.push(name);
        central += 46 + name_len;
    }
    if central != end {
        return Err(invalid);
    }
    ranges.sort_unstable();
    let mut cursor = 0;
    for (start, end) in ranges {
        if start != cursor {
            return Err(invalid);
        }
        cursor = end;
    }
    if cursor != offset {
        return Err(invalid);
    }
    Ok(names)
}

fn valid_name(name: &str) -> bool {
    name == "manifest.json"
        || name
            .strip_prefix("images/")
            .and_then(|id| id.strip_suffix(".png"))
            .and_then(|id| id.parse::<u64>().ok())
            .is_some_and(|id| id > 0 && image_entry(id) == name)
}

fn u16_at(bytes: &[u8], at: usize) -> usize {
    u16::from_le_bytes([bytes[at], bytes[at + 1]]) as usize
}
fn u32_at(bytes: &[u8], at: usize) -> usize {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]) as usize
}

#[cfg(test)]
mod tests;
