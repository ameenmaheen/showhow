use printpdf::{
    Color, FontId, Line, LinePoint, Mm, Op, ParsedFont, PdfDocument, PdfFontHandle, PdfPage,
    PdfParseErrorSeverity, PdfSaveOptions, Point, Pt, RawImage, RawImageData, RawImageFormat, Rgb,
    TextItem, XObjectTransform,
};
use showhow_core::{AppError, ExportControl, ExportSnapshot, ScreenshotAsset};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use unicode_normalization::{UnicodeNormalization, char::canonical_combining_class};

const FONT: &[u8] = include_bytes!("../fonts/NotoSans-Regular.ttf");
const WIDTH: f32 = 595.276;
const HEIGHT: f32 = 841.89;
const MARGIN: f32 = 48.0;
const BODY_WIDTH: f32 = WIDTH - 2.0 * MARGIN;
const TOP: f32 = HEIGHT - 93.0;
const BOTTOM: f32 = 64.0;
const MAX_PAGES: usize = 1_200;
const MAX_PDF_BYTES: usize = 80 * 1024 * 1024;

struct Layout<'a> {
    font: &'a ParsedFont,
    font_id: FontId,
    pages: Vec<Vec<Op>>,
    ops: Vec<Op>,
    y: f32,
}

impl Layout<'_> {
    fn line(&mut self, x: f32, y: f32, size: f32, accent: bool, text: &str) {
        if text.is_empty() {
            return;
        }
        let (r, g, b) = if accent {
            (0.07, 0.34, 0.41)
        } else {
            (0.11, 0.16, 0.22)
        };
        self.ops.extend([
            Op::SetFillColor {
                col: Color::Rgb(Rgb::new(r, g, b, None)),
            },
            Op::StartTextSection,
            Op::SetFont {
                font: PdfFontHandle::External(self.font_id.clone()),
                size: Pt(size),
            },
            Op::SetTextCursor {
                pos: Point { x: Pt(x), y: Pt(y) },
            },
            Op::ShowText {
                items: vec![TextItem::Text(text.to_owned())],
            },
            Op::EndTextSection,
        ]);
    }

    fn space(&mut self, height: f32) -> Result<(), AppError> {
        if self.y - height < BOTTOM {
            if self.pages.len() + 1 >= MAX_PAGES {
                return Err(AppError::EXPORT_FAILED);
            }
            self.pages.push(std::mem::take(&mut self.ops));
            self.y = TOP;
        }
        Ok(())
    }

    fn text(&mut self, text: &str, size: f32, advance: f32, accent: bool) -> Result<(), AppError> {
        for line in wrap(self.font, text, size)? {
            self.space(advance)?;
            self.line(MARGIN, self.y, size, accent, &line);
            self.y -= advance;
        }
        Ok(())
    }

    fn image(
        &mut self,
        pdf: &mut PdfDocument,
        asset: &ScreenshotAsset,
        step: usize,
    ) -> Result<(), AppError> {
        let image = opaque_image(asset)?;
        let (width, height) = (image.width as f32, image.height as f32);
        let scale = (BODY_WIDTH / width).min(324.0 / height).min(1.0);
        let shown_height = height * scale;
        self.space(shown_height + 28.0)?;
        self.line(
            MARGIN,
            self.y - 4.0,
            9.0,
            true,
            &format!("Step {step} screenshot"),
        );
        self.y -= 16.0;
        self.y -= shown_height + 8.0;
        self.ops.push(Op::UseXobject {
            id: pdf.add_image(&image),
            transform: XObjectTransform {
                translate_x: Some(Pt(MARGIN)),
                translate_y: Some(Pt(self.y)),
                dpi: Some(72.0 / scale),
                ..Default::default()
            },
        });
        if let Some((x, y)) = asset.metadata.marker_position() {
            self.click_marker(x, y, width * scale, shown_height);
        }
        self.y -= 4.0;
        Ok(())
    }

    fn click_marker(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let radius = 7.0_f32.min(width / 4.0).min(height / 4.0);
        let points: Vec<_> = (0..=32)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / 32.0;
                let px = x * width + angle.cos() * radius;
                let py = (1.0 - y) * height + angle.sin() * radius;
                ((2.0..=width - 2.0).contains(&px) && (2.0..=height - 2.0).contains(&py)).then_some(
                    LinePoint {
                        p: Point {
                            x: Pt(MARGIN + px),
                            y: Pt(self.y + py),
                        },
                        bezier: false,
                    },
                )
            })
            .collect();
        self.ops.push(Op::SaveGraphicsState);
        for (thickness, r, g, b) in [(4.0, 1.0, 1.0, 1.0), (2.0, 0.0, 0.42, 0.78)] {
            self.ops.push(Op::SetOutlineThickness { pt: Pt(thickness) });
            self.ops.push(Op::SetOutlineColor {
                col: Color::Rgb(Rgb {
                    r,
                    g,
                    b,
                    icc_profile: None,
                }),
            });
            for run in points.split(Option::is_none).filter(|run| run.len() > 1) {
                self.ops.push(Op::DrawLine {
                    line: Line {
                        points: run.iter().flatten().cloned().collect(),
                        is_closed: false,
                    },
                });
            }
        }
        self.ops.push(Op::RestoreGraphicsState);
    }

    fn finish(mut self) -> Vec<PdfPage> {
        self.pages.push(std::mem::take(&mut self.ops));
        let pages = std::mem::take(&mut self.pages);
        let count = pages.len();
        pages
            .into_iter()
            .enumerate()
            .map(|(index, body)| {
                self.line(MARGIN, HEIGHT - 54.0, 14.0, true, "ShowHow");
                self.ops.extend(body);
                self.line(MARGIN, 36.0, 9.0, true, "Workflow guide");
                self.line(
                    WIDTH - MARGIN - 76.0,
                    36.0,
                    9.0,
                    true,
                    &format!("{} / {count}", index + 1),
                );
                PdfPage::new(Mm(210.0), Mm(297.0), std::mem::take(&mut self.ops))
            })
            .collect()
    }
}

fn wrap(font: &ParsedFont, text: &str, size: f32) -> Result<Vec<String>, AppError> {
    let normalized = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ")
        .nfc()
        .collect::<String>();
    let mut result = Vec::new();
    for paragraph in normalized.split('\n') {
        let mut start = 0;
        let mut width = 0.0;
        let mut boundary = None;
        let mut after_boundary = 0.0;
        for (index, ch) in paragraph.char_indices() {
            if ch.is_control() || canonical_combining_class(ch) != 0 {
                return Err(AppError::EXPORT_TEXT);
            }
            let glyph = font
                .codepoint_to_glyph
                .get(&u32::from(ch))
                .filter(|gid| **gid != 0)
                .and_then(|gid| font.glyph_widths.get(gid))
                .ok_or(AppError::EXPORT_TEXT)?;
            let advance = f32::from(*glyph) * size / f32::from(font.units_per_em);
            if advance > BODY_WIDTH {
                return Err(AppError::EXPORT_TEXT);
            }
            while width + advance > BODY_WIDTH {
                let (end, resume, carried) = boundary
                    .filter(|(end, _)| *end > start)
                    .map_or((index, index, 0.0), |(end, resume)| {
                        (end, resume, after_boundary)
                    });
                result.push(paragraph[start..end].to_owned());
                start = resume;
                width = carried;
                boundary = None;
                after_boundary = 0.0;
            }
            width += advance;
            after_boundary += advance;
            if ch == ' ' {
                boundary = Some((index, index + 1));
                after_boundary = 0.0;
            }
        }
        result.push(paragraph[start..].to_owned());
    }
    Ok(result)
}

fn opaque_image(asset: &ScreenshotAsset) -> Result<RawImage, AppError> {
    let (width, height) = (
        asset.metadata.width as usize,
        asset.metadata.height as usize,
    );
    if width == 0
        || height == 0
        || width > showhow_core::MAX_ASSET_WIDTH as usize
        || height > showhow_core::MAX_ASSET_HEIGHT as usize
        || asset.rgba.len() != width * height * 4
    {
        return Err(AppError::EXPORT_FAILED);
    }
    // Flatten onto white. An opaque image has no soft mask, hidden RGB values
    // under transparent pixels, encoded source image, or editable masking layer.
    let mut rgb = Vec::with_capacity(width * height * 3);
    for &[r, g, b, a] in asset.rgba.as_chunks::<4>().0 {
        let alpha = u32::from(a);
        rgb.extend(
            [r, g, b].map(|sample| {
                ((u32::from(sample) * alpha + 255 * (255 - alpha) + 127) / 255) as u8
            }),
        );
    }
    Ok(RawImage {
        pixels: RawImageData::U8(rgb),
        width,
        height,
        data_format: RawImageFormat::RGB8,
        tag: Vec::new(),
    })
}

pub fn render_pdf(
    workflow: &ExportSnapshot,
    control: &ExportControl,
    progress: impl Fn(usize, usize),
) -> Result<Vec<u8>, AppError> {
    control.check()?;
    let font = ParsedFont::from_bytes(FONT, 0, &mut Vec::new()).ok_or(AppError::EXPORT_FAILED)?;
    let mut pdf = PdfDocument::new("ShowHow workflow guide");
    let mut layout = Layout {
        font: &font,
        font_id: pdf.add_font(&font),
        pages: Vec::new(),
        ops: Vec::new(),
        y: TOP,
    };
    layout.text(&workflow.title, 27.0, 34.0, true)?;
    if !workflow.description.is_empty() {
        layout.y -= 6.0;
        layout.text(&workflow.description, 11.0, 16.0, false)?;
    }
    layout.y -= 20.0;
    for (index, step) in workflow.steps.iter().enumerate() {
        control.check()?;
        layout.space(45.0)?;
        layout.text(&format!("Step {}", index + 1), 14.0, 20.0, true)?;
        layout.text(&step.instruction, 11.0, 16.0, false)?;
        if let Some(image) = &step.image {
            layout.image(&mut pdf, image, index + 1)?;
        }
        layout.y -= 19.0;
        progress(index + 1, workflow.steps.len());
    }
    control.check()?;
    let options = PdfSaveOptions {
        subset_fonts: false,
        image_optimization: None,
        ..Default::default()
    };
    let mut warnings = Vec::new();
    let bytes = pdf
        .with_pages(layout.finish())
        .save(&options, &mut warnings);
    control.check()?;
    if warnings
        .iter()
        .any(|warning| warning.severity == PdfParseErrorSeverity::Error)
        || !bytes.starts_with(b"%PDF-")
        || bytes.len() > MAX_PDF_BYTES
        || !bytes.trim_ascii_end().ends_with(b"%%EOF")
    {
        return Err(AppError::EXPORT_FAILED);
    }
    Ok(bytes)
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TemporaryPdf(PathBuf);

impl TemporaryPdf {
    fn create(parent: &Path) -> io::Result<(Self, File)> {
        for _ in 0..64 {
            let serial = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".showhow-pdf-{}-{serial}.tmp", std::process::id()));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => return Ok((Self(path), file)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::from(io::ErrorKind::AlreadyExists))
    }
}

impl Drop for TemporaryPdf {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn save_pdf(destination: &Path, pdf: &[u8], control: &ExportControl) -> Result<(), AppError> {
    publish_new_file(destination, pdf, "pdf", control)
}

pub(crate) fn publish_new_file(
    destination: &Path,
    bytes: &[u8],
    extension: &str,
    control: &ExportControl,
) -> Result<(), AppError> {
    control.check()?;
    let parent = destination
        .parent()
        .filter(|path| destination.is_absolute() && path.is_dir())
        .ok_or(AppError::EXPORT_DESTINATION)?;
    if !destination
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
        || destination
            .file_name()
            .is_none_or(|name| name.to_string_lossy().contains(':'))
    {
        return Err(AppError::EXPORT_DESTINATION);
    }
    if destination.exists() {
        return Err(AppError::EXPORT_EXISTS);
    }
    let (temporary, mut file) =
        TemporaryPdf::create(parent).map_err(|_| AppError::EXPORT_DESTINATION)?;
    let written = (|| {
        for chunk in bytes.chunks(256 * 1024) {
            control.check()?;
            file.write_all(chunk)
                .map_err(|_| AppError::EXPORT_DESTINATION)?;
        }
        file.sync_all().map_err(|_| AppError::EXPORT_DESTINATION)
    })();
    drop(file);
    written?;
    control.begin_publication()?;
    // The final name appears only after the complete file was written. Linking
    // fails if another process already created that name, including a symlink.
    fs::hard_link(&temporary.0, destination).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            AppError::EXPORT_EXISTS
        } else {
            AppError::EXPORT_DESTINATION
        }
    })
}

#[cfg(test)]
mod tests;
