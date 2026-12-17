use super::*;
use lopdf::{Document, Object};
use showhow_core::{AssetMetadata, ExportStep, ImageCoordinateSpace};

fn sample() -> ExportSnapshot {
    ExportSnapshot {
        title: "Café review — Καλημέρα".into(),
        description: "A local guide. Résumé and Привет.".into(),
        steps: vec![
            ExportStep {
                instruction: "Inspect the sanitized screenshot.".into(),
                image: Some(ScreenshotAsset {
                    rgba: vec![
                        0, 0, 0, 255, 20, 40, 60, 255, 255, 0, 137, 0, 60, 70, 80, 255,
                    ],
                    metadata: AssetMetadata {
                        click_marker: None,
                        width: 2,
                        height: 2,
                        source_width: 2,
                        source_height: 2,
                        dpi: 96,
                        coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
                    },
                }),
            },
            ExportStep {
                instruction: format!(
                    "Edited instructions\n{}\nEnd of edited instructions.",
                    "A long instruction wraps over several lines. ".repeat(130)
                ),
                image: None,
            },
            ExportStep {
                instruction: "Manual verification follows.".into(),
                image: None,
            },
        ],
    }
}

#[test]
fn pdf_reads_in_order_across_a4_pages_and_preserves_unicode() {
    let bytes = render_pdf(&sample(), &ExportControl::default(), |_, _| {}).unwrap();
    let doc = Document::load_mem(&bytes).unwrap();
    let pages = doc.get_pages();
    assert!(pages.len() > 1);
    let keys: Vec<_> = pages.keys().copied().collect();
    let text = doc.extract_text(&keys).unwrap();
    for phrase in ["ShowHow", "Café review", "Καλημέρα", "Résumé", "Привет"] {
        assert!(text.contains(phrase), "missing {phrase:?}");
    }
    assert!(text.contains(&format!("1 / {}", pages.len())));
    let mut previous = 0;
    for phrase in [
        "Step 1",
        "Inspect the sanitized",
        "Step 2",
        "Edited instructions",
        "End of edited instructions",
        "Step 3",
        "Manual verification",
    ] {
        let offset = text
            .find(phrase)
            .unwrap_or_else(|| panic!("missing {phrase:?}"));
        assert!(offset >= previous);
        previous = offset;
    }
    for id in pages.values() {
        let page = doc.get_dictionary(*id).unwrap();
        let media_box = page.get(b"MediaBox").unwrap().as_array().unwrap();
        assert!((media_box[2].as_float().unwrap() - WIDTH).abs() < 0.01);
        assert!((media_box[3].as_float().unwrap() - HEIGHT).abs() < 0.01);
    }
}

#[test]
fn pdf_contains_only_one_lossless_rgb_image_without_hidden_original_or_alpha() {
    let bytes = render_pdf(&sample(), &ExportControl::default(), |_, _| {}).unwrap();
    let document = Document::load_mem(&bytes).unwrap();
    let images: Vec<_> = document
        .objects
        .values()
        .filter_map(|object| match object {
            Object::Stream(stream)
                if stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image") =>
            {
                Some(stream)
            }
            _ => None,
        })
        .collect();
    assert_eq!(images.len(), 1);
    let image = images[0];
    assert_eq!(image.dict.get(b"Width").unwrap().as_i64().unwrap(), 2);
    assert_eq!(image.dict.get(b"Height").unwrap().as_i64().unwrap(), 2);
    assert_eq!(
        image.dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
        b"DeviceRGB"
    );
    assert!(image.dict.get(b"SMask").is_err());
    assert!(image.dict.get(b"Mask").is_err());
    assert_eq!(
        image.decompressed_content().unwrap(),
        [0, 0, 0, 20, 40, 60, 255, 255, 255, 60, 70, 80]
    );
    assert!(document.catalog().unwrap().get(b"OCProperties").is_err());
}

#[test]
fn retained_resolution_and_all_sanitized_pixels_survive_pdf_compression() {
    let mut workflow = sample();
    let asset = workflow.steps[0].image.as_mut().unwrap();
    let (width, height) = (902, 532);
    asset.metadata.width = width;
    asset.metadata.height = height;
    asset.metadata.source_width = width;
    asset.metadata.source_height = height;
    asset.rgba.clear();
    let mut expected = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let rgb = if (100..470).contains(&x) && (40..110).contains(&y) {
                [0, 0, 0]
            } else {
                [32, (x % 256) as u8, (y % 256) as u8]
            };
            asset.rgba.extend(rgb);
            asset.rgba.push(255);
            expected.extend(rgb);
        }
    }
    let bytes = render_pdf(&workflow, &ExportControl::default(), |_, _| {}).unwrap();
    let document = Document::load_mem(&bytes).unwrap();
    let mut images = document.objects.values().filter_map(|object| {
        let stream = object.as_stream().ok()?;
        (stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))
            .then_some(stream)
    });
    let image = images.next().unwrap();
    assert_eq!(
        image.dict.get(b"Width").unwrap().as_i64().unwrap(),
        i64::from(width)
    );
    assert_eq!(
        image.dict.get(b"Height").unwrap().as_i64().unwrap(),
        i64::from(height)
    );
    assert_eq!(image.decompressed_content().unwrap(), expected);
    assert!(images.next().is_none());
}

#[test]
fn long_unbroken_text_wraps_without_losing_characters() {
    let font = ParsedFont::from_bytes(FONT, 0, &mut Vec::new()).unwrap();
    let text = "W".repeat(2_000);
    let lines = wrap(&font, &text, 11.0).unwrap();
    let glyph = font.codepoint_to_glyph[&u32::from('W')];
    let advance = f32::from(font.glyph_widths[&glyph]) * 11.0 / f32::from(font.units_per_em);
    assert!(lines.len() > 1);
    assert!(
        lines
            .iter()
            .all(|line| line.len() as f32 * advance <= BODY_WIDTH)
    );
    assert_eq!(lines.concat(), text);
}

#[test]
fn unsupported_text_and_cancellation_abort_instead_of_creating_a_degraded_pdf() {
    let mut workflow = sample();
    workflow.steps[1].instruction = "Unsupported emoji 🦄".into();
    assert_eq!(
        render_pdf(&workflow, &ExportControl::default(), |_, _| {}),
        Err(AppError::EXPORT_TEXT)
    );
    let control = ExportControl::default();
    assert_eq!(
        render_pdf(&sample(), &control, |done, _| {
            if done == 1 {
                assert!(control.cancel());
            }
        }),
        Err(AppError::EXPORT_CANCELLED)
    );
}

#[test]
fn final_pdf_is_only_published_to_a_new_approved_path() {
    let dir = std::env::temp_dir().join(format!(
        "showhow-pdf-test-{}-{}",
        std::process::id(),
        TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    let original = dir.join("guide.pdf");
    let bytes = render_pdf(&sample(), &ExportControl::default(), |_, _| {}).unwrap();
    let control = ExportControl::default();
    control.cancel();
    assert_eq!(
        save_pdf(&original, &bytes, &control),
        Err(AppError::EXPORT_CANCELLED)
    );
    assert!(!original.exists());
    assert_eq!(
        save_pdf(
            &dir.join("missing/guide.pdf"),
            &bytes,
            &ExportControl::default()
        ),
        Err(AppError::EXPORT_DESTINATION)
    );
    assert_eq!(
        save_pdf(&dir.join("guide.txt"), &bytes, &ExportControl::default()),
        Err(AppError::EXPORT_DESTINATION)
    );
    fs::write(&original, b"keep").unwrap();
    assert_eq!(
        save_pdf(&original, &bytes, &ExportControl::default()),
        Err(AppError::EXPORT_EXISTS)
    );
    assert_eq!(fs::read(&original).unwrap(), b"keep");
    let target = dir.join("new.pdf");
    let control = ExportControl::default();
    save_pdf(&target, &bytes, &control).unwrap();
    assert!(!control.cancel());
    assert_eq!(fs::read(target).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}

#[test]
fn carried_word_is_rechecked_before_appending_the_overflowing_glyph() {
    let font = ParsedFont::from_bytes(FONT, 0, &mut Vec::new()).unwrap();
    let word = format!("{}W", "i".repeat(173));
    let lines = wrap(&font, &format!("i {word}"), 11.0).unwrap();
    assert_eq!(lines.concat(), format!("i{word}"));
    assert_eq!(lines.first().unwrap(), "i");
    assert!(lines.len() > 2);
    for line in lines {
        let width = line
            .chars()
            .map(|ch| {
                let gid = font.codepoint_to_glyph[&u32::from(ch)];
                f32::from(font.glyph_widths[&gid]) * 11.0 / f32::from(font.units_per_em)
            })
            .sum::<f32>();
        assert!(
            width <= BODY_WIDTH,
            "line width {width} exceeds {BODY_WIDTH}"
        );
    }
}

#[test]
fn marker_is_drawn_as_pdf_strokes_without_altering_image_pixels() {
    let mut snapshot = sample();
    let asset = snapshot.steps[0].image.as_mut().unwrap();
    asset.metadata.width = 100;
    asset.metadata.height = 100;
    asset.metadata.source_width = 200;
    asset.metadata.source_height = 200;
    asset.metadata.click_marker = Some([139, 61]);
    asset.rgba = [0, 0, 0, 255].repeat(10_000);
    let pdf = render_pdf(&snapshot, &ExportControl::default(), |_, _| {}).unwrap();
    let doc = Document::load_mem(&pdf).unwrap();
    let page = doc.get_pages()[&1];
    let content = doc.get_and_decode_page_content(page).unwrap();
    assert!(content.operations.iter().any(|op| op.operator == "S"));
    let image = doc
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .find(|stream| stream.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image"))
        .unwrap();
    assert_eq!(image.decompressed_content().unwrap(), vec![0; 30_000]);
}
