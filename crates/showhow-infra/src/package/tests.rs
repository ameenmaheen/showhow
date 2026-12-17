use super::*;
use showhow_core::{
    Action, AssetMetadata, ImageCoordinateSpace, Shortcut, StoredSource, StoredStep,
};
use std::{fs, path::PathBuf};

fn workflow(with_image: bool) -> WorkflowData<ScreenshotAsset> {
    let asset = ScreenshotAsset {
        rgba: vec![0, 0, 0, 255, 8, 44, 90, 255],
        metadata: AssetMetadata {
            click_marker: None,
            width: 2,
            height: 1,
            source_width: 2,
            source_height: 1,
            dpi: 96,
            coordinate_space: ImageCoordinateSpace::TargetWindowPixels,
        },
    };
    WorkflowData {
        title: "Café".into(),
        description: "Portable notes".into(),
        next_step_id: 10,
        steps: vec![
            StoredStep {
                id: 8,
                instruction: "Manual".into(),
                source: StoredSource::Manual,
                image: None,
            },
            StoredStep {
                id: 3,
                instruction: "Sanitized screenshot".into(),
                source: StoredSource::Recorded {
                    sequence: 1,
                    action: Action::Shortcut { key: Shortcut::F8 },
                },
                image: with_image.then_some(asset),
            },
            StoredStep {
                id: 4,
                instruction: "Removed image".into(),
                source: StoredSource::Recorded {
                    sequence: 2,
                    action: Action::Shortcut { key: Shortcut::F8 },
                },
                image: None,
            },
        ],
    }
}

#[test]
fn round_trip_preserves_order_actions_and_exact_sanitized_pixels() {
    let control = ExportControl::default();
    for include in [true, false] {
        let mut source = workflow(include);
        if let Some(image) = &mut source.steps[1].image {
            image.metadata.click_marker = Some([1, 0]);
        }
        let bytes = encode(source, &control).unwrap();
        let names = envelope(&bytes).unwrap();
        assert_eq!(names.len(), if include { 2 } else { 1 });
        assert!(!names.contains(&"images/4.png"));
        let result = decode(&bytes, &control).unwrap();
        assert_eq!(result.title, "Café");
        assert_eq!(result.description, "Portable notes");
        assert_eq!(result.next_step_id, 10);
        assert_eq!(
            result.steps.iter().map(|step| step.id).collect::<Vec<_>>(),
            [8, 3, 4]
        );
        assert_eq!(result.steps[0].instruction, "Manual");
        assert!(matches!(result.steps[0].source, StoredSource::Manual));
        assert!(matches!(
            result.steps[1].source,
            StoredSource::Recorded {
                sequence: 1,
                action: Action::Shortcut { key: Shortcut::F8 },
            }
        ));
        if let Some(image) = &result.steps[1].image {
            assert!(include);
            assert_eq!(image.asset.rgba, [0, 0, 0, 255, 8, 44, 90, 255]);
            assert!(!image.bytes.is_empty());
            assert_eq!(image.asset.metadata.marker_position(), Some((0.75, 0.5)));
        } else {
            assert!(!include);
        }
        assert!(result.steps[2].image.is_none());
    }
}

#[test]
fn portable_clicks_preserve_optional_qualification_and_read_legacy_json() {
    use showhow_core::{ClickProfile, ClickQualification, MouseButton, TargetPoint};
    let legacy = r#"{"type":"click","button":"left","point":{"space":"targetClientPixels","x":10,"y":12,"width":800,"height":600}}"#;
    let Action::Click { point, .. } = serde_json::from_str(legacy).unwrap() else {
        panic!("expected left-click")
    };
    assert_eq!(point.qualification, None);
    let mut unknown: serde_json::Value = serde_json::from_str(legacy).unwrap();
    unknown["point"]["qualification"] =
        serde_json::json!({"profile":"futureProfile","dpi":120,"systemDpi":96});
    let Action::Click {
        point: unfamiliar, ..
    } = serde_json::from_value(unknown).unwrap()
    else {
        panic!("expected left-click")
    };
    assert_eq!(
        unfamiliar.qualification.unwrap().profile,
        ClickProfile::Unknown
    );
    for qualification in [
        None,
        Some(ClickQualification {
            profile: ClickProfile::ExcelWorksheet,
            dpi: 120,
            system_dpi: 96,
        }),
        Some(ClickQualification {
            profile: ClickProfile::WindowsCalculator,
            dpi: 96,
            system_dpi: 96,
        }),
    ] {
        let action = Action::Click {
            button: MouseButton::Left,
            point: TargetPoint {
                qualification,
                ..point
            },
        };
        let mut source = workflow(false);
        source.steps[1].source = StoredSource::Recorded {
            sequence: 1,
            action,
        };
        let control = ExportControl::default();
        let bytes = encode(source, &control).unwrap();
        assert!(
            matches!(decode(&bytes, &control).unwrap().steps[1].source, StoredSource::Recorded { action: restored, .. } if restored == action)
        );
        let json = serde_json::to_value(action).unwrap();
        assert_eq!(
            json["point"].get("qualification").is_some(),
            qualification.is_some()
        );
    }
}

fn archive(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )
            .unwrap();
        writer.write_all(bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn invalid_names_and_inconsistent_headers_are_rejected() {
    let control = ExportControl::default();
    for name in [
        "../manifest.json",
        "/manifest.json",
        "images\\3.png",
        "images/03.png",
        "guide.pdf",
    ] {
        let bytes = archive(&[(name, b"{}")]);
        assert!(matches!(
            decode(&bytes, &control),
            Err(AppError::PACKAGE_INVALID)
        ));
    }
    let good = encode(workflow(false), &control).unwrap();
    let end = good.len() - 22;
    let central = u32_at(&good[end..], 16);
    for (at, bytes) in [
        (6, &[1][..]),
        (8, &[8][..]),
        (30, b"x"),
        (central + 24, &[0][..]),
        (central + 40, &[0, 0xa0][..]),
        (central + 42, &[1][..]),
        (end + 8, &[25, 0][..]),
    ] {
        let mut damaged = good.clone();
        damaged[at..at + bytes.len()].copy_from_slice(bytes);
        assert!(
            matches!(decode(&damaged, &control), Err(AppError::PACKAGE_INVALID)),
            "offset {at}"
        );
    }
    let mut crc = good.clone();
    let title = crc.windows(3).position(|bytes| bytes == b"Caf").unwrap();
    crc[title] = b'D';
    assert!(matches!(
        decode(&crc, &control),
        Err(AppError::PACKAGE_INVALID)
    ));
    let mut duplicate = archive(&[("images/3.png", b""), ("images/4.png", b"")]);
    let offsets = duplicate
        .windows(12)
        .enumerate()
        .filter_map(|(i, value)| (value == b"images/4.png").then_some(i))
        .collect::<Vec<_>>();
    assert_eq!(offsets.len(), 2);
    for at in offsets {
        duplicate[at + 7] = b'3';
    }
    assert!(matches!(
        decode(&duplicate, &control),
        Err(AppError::PACKAGE_INVALID)
    ));
    let mut trailing = good;
    trailing.push(0);
    assert!(decode(&trailing, &control).is_err());
}

#[test]
fn unsupported_action_version_and_image_references_are_rejected() {
    let control = ExportControl::default();
    let future = archive(&[("manifest.json", br#"{"schemaVersion":99}"#)]);
    assert!(matches!(
        decode(&future, &control),
        Err(AppError::PACKAGE_VERSION)
    ));
    let good = encode(workflow(true), &control).unwrap();
    let mut zip = ZipArchive::new(Cursor::new(good.as_slice())).unwrap();
    let mut bytes = Vec::new();
    zip.by_name("manifest.json")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let source: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    for (path, value) in [
        ("action", serde_json::json!({"type":"shell"})),
        (
            "image",
            serde_json::json!({"entry":"images/4.png","metadata":source["workflow"]["steps"][1]["image"]["metadata"]}),
        ),
    ] {
        let mut invalid = source.clone();
        if path == "image" {
            invalid["workflow"]["steps"][1]["image"] = value;
        } else {
            invalid["workflow"]["steps"][1]["source"]["action"] = value;
        }
        let json = serde_json::to_vec(&invalid).unwrap();
        let data = archive(&[("manifest.json", &json), ("images/3.png", b"invalid png")]);
        assert!(matches!(
            decode(&data, &control),
            Err(AppError::PACKAGE_INVALID)
        ));
    }
    let missing = archive(&[("manifest.json", &bytes)]);
    assert!(decode(&missing, &control).is_err());
    let bad_png = archive(&[("manifest.json", &bytes), ("images/3.png", b"not a png")]);
    assert!(decode(&bad_png, &control).is_err());
}

#[test]
fn no_overwrite_cancellation_and_oversize() {
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let dir = Cleanup(std::env::temp_dir().join(format!("showhow-pkg-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&dir.0).unwrap();
    let path = dir.0.join("workflow.showhow");
    let control = ExportControl::default();
    export_package(&path, workflow(true), &control).unwrap();
    let original = fs::read(&path).unwrap();
    assert_eq!(
        export_package(&path, workflow(false), &ExportControl::default()),
        Err(AppError::EXPORT_EXISTS)
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    let cancelled = ExportControl::default();
    cancelled.cancel();
    assert!(matches!(
        read_package(&path, &cancelled),
        Err(AppError::EXPORT_CANCELLED)
    ));
    let other = dir.0.join("other.showhow");
    assert_eq!(
        export_package(&other, workflow(false), &cancelled),
        Err(AppError::EXPORT_CANCELLED)
    );
    assert!(!other.exists());
    File::create(&other)
        .unwrap()
        .set_len((ARCHIVE_LIMIT + 1) as u64)
        .unwrap();
    assert!(matches!(
        read_package(&other, &ExportControl::default()),
        Err(AppError::PACKAGE_INVALID)
    ));
}
