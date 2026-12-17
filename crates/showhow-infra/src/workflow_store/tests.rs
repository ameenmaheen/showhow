use super::*;
use serde_json::json;
use showhow_core::{
    Action, CoordinateSpace, ImageCoordinateSpace, MouseButton, Shortcut, StoredSource, StoredStep,
    TargetPoint,
};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("showhow-pst-test-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    fn repo(&self) -> FileWorkflowRepository {
        FileWorkflowRepository::new(self.0.join("workflows"))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn workflow(title: &str) -> WorkflowData<ScreenshotAsset> {
    let asset = ScreenshotAsset {
        rgba: vec![0, 0, 0, 255, 31, 44, 62, 255],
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
        title: title.into(),
        description: "Café".into(),
        next_step_id: 11,
        steps: vec![
            StoredStep {
                id: 8,
                instruction: "Edited note".into(),
                source: StoredSource::Manual,
                image: None,
            },
            StoredStep {
                id: 3,
                instruction: "Sanitized".into(),
                source: StoredSource::Recorded {
                    sequence: 1,
                    action: Action::Shortcut { key: Shortcut::F8 },
                },
                image: Some(asset),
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
fn distinct_saves_and_updates_survive_repository_restart_with_blank_description() {
    let fixture = Fixture::new();
    let mut draft = workflow("First recording");
    draft.description.clear();
    let first = fixture.repo().save(None, draft.clone()).unwrap();
    draft.title = "Second recording".into();
    let second = fixture.repo().save(None, draft.clone()).unwrap();
    assert_ne!(first.id, second.id);
    draft.title = "Second recording updated".into();
    let update = fixture.repo().save(Some(&second), draft).unwrap();
    assert_eq!(update.id, second.id);
    assert_eq!(update.revision, second.revision + 1);
    let reopened = fixture.repo();
    let rows = reopened.list().unwrap();
    assert_eq!(rows.len(), 2);
    let modified = fs::metadata(reopened.path(&update.id))
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    assert_eq!(
        rows.iter()
            .find(|row| row.id == update.id)
            .unwrap()
            .modified_at_ms,
        Some(modified)
    );
    assert!(
        rows.iter()
            .any(|row| row.title.as_deref() == Some("First recording"))
    );
    assert!(
        rows.iter()
            .any(|row| row.title.as_deref() == Some("Second recording updated"))
    );
    assert!(reopened.load(&update.id).unwrap().1.description.is_empty());
}

#[test]
fn deletion_checks_saved_revision_and_leaves_neighbor_and_export() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let target = repo.save(None, workflow("Delete me")).unwrap();
    let neighbor = repo.save(None, workflow("Keep me")).unwrap();
    let export = fixture.0.join("guide.pdf");
    fs::write(&export, b"synthetic export").unwrap();
    let updated = repo.save(Some(&target), workflow("Updated")).unwrap();
    assert_eq!(repo.delete(&target), Err(AppError::STORE_CONFLICT));
    assert_eq!(repo.load(&updated.id).unwrap().0, updated);
    repo.delete(&updated).unwrap();
    let list = repo.list().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, neighbor.id);
    assert_eq!(fs::read(export).unwrap(), b"synthetic export");
}

#[test]
fn round_trip_preserves_order_identity_and_exact_sanitized_pixels() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let mut source = workflow("Guide");
    source.steps[1]
        .image
        .as_mut()
        .unwrap()
        .metadata
        .click_marker = Some([1, 0]);
    let version = repo.save(None, source).unwrap();
    let (loaded, data) = repo.load(&version.id).unwrap();
    assert_eq!(loaded, version);
    assert_eq!(data.title, "Guide");
    assert_eq!(data.description, "Café");
    assert_eq!(data.next_step_id, 11);
    assert_eq!(
        data.steps.iter().map(|step| step.id).collect::<Vec<_>>(),
        [8, 3, 4]
    );
    assert!(matches!(data.steps[0].source, StoredSource::Manual));
    assert!(matches!(
        data.steps[1].source,
        StoredSource::Recorded {
            sequence: 1,
            action: Action::Shortcut { key: Shortcut::F8 }
        }
    ));
    assert_eq!(
        data.steps[1].image.as_ref().unwrap().asset.rgba,
        [0, 0, 0, 255, 31, 44, 62, 255]
    );
    assert_eq!(
        data.steps[1]
            .image
            .as_ref()
            .unwrap()
            .asset
            .metadata
            .marker_position(),
        Some((0.75, 0.5))
    );
    assert!(data.steps[2].image.is_none());
    let bytes = fs::read_to_string(repo.path(&version.id)).unwrap();
    assert!(!bytes.contains("imageId"));
    assert!(!bytes.contains("sessionId"));
    let updated = repo.save(Some(&version), workflow("Updated")).unwrap();
    assert_eq!(updated.id, version.id);
    assert_eq!(updated.revision, 2);
    assert_eq!(repo.ids().unwrap().len(), 1);
    assert_eq!(repo.load(&version.id).unwrap().1.title, "Updated");
}

#[test]
fn saved_click_qualification_is_optional_and_round_trips() {
    use showhow_core::{ClickProfile, ClickQualification};
    let fixture = Fixture::new();
    let repo = fixture.repo();
    for qualification in [
        None,
        Some(ClickQualification {
            profile: ClickProfile::ExcelWorksheet,
            dpi: 120,
            system_dpi: 96,
        }),
    ] {
        let mut data = workflow("Click");
        let action = Action::Click {
            button: MouseButton::Left,
            point: TargetPoint {
                space: CoordinateSpace::TargetClientPixels,
                x: 20,
                y: 30,
                width: 600,
                height: 400,
                qualification,
            },
        };
        data.steps[2].source = StoredSource::Recorded {
            sequence: 2,
            action,
        };
        let version = repo.save(None, data).unwrap();
        assert!(
            matches!(repo.load(&version.id).unwrap().1.steps[2].source, StoredSource::Recorded { action: restored, .. } if restored == action)
        );
        let json = fs::read_to_string(repo.path(&version.id)).unwrap();
        assert_eq!(json.contains("\"qualification\""), qualification.is_some());
    }
}

#[test]
fn competing_writer_interrupted_staging_and_stale_revision() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let version = repo.save(None, workflow("Original")).unwrap();
    let lock = open_regular(&repo.root.join(".writer-lock"), true).unwrap();
    lock.try_lock().unwrap();
    let stage = repo.root.join(format!(".stage-{}", Uuid::new_v4()));
    fs::write(&stage, b"interrupted").unwrap();
    let unrelated = repo.root.join(".stage-keep");
    fs::write(&unrelated, b"unrelated").unwrap();
    assert_eq!(
        repo.save(Some(&version), workflow("Busy")),
        Err(AppError::STORE_BUSY)
    );
    assert!(stage.exists());
    drop(lock);
    repo.save(Some(&version), workflow("Updated")).unwrap();
    assert!(!stage.exists());
    assert!(unrelated.exists());
    assert_eq!(
        repo.save(Some(&version), workflow("Stale")),
        Err(AppError::STORE_CONFLICT)
    );
    assert_eq!(repo.load(&version.id).unwrap().1.title, "Updated");
}

#[cfg(windows)]
#[test]
fn sharing_failure_leaves_previous_record_and_removes_stage() {
    use std::os::windows::fs::OpenOptionsExt;
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let version = repo.save(None, workflow("Original")).unwrap();
    let target = repo.path(&version.id);
    let original = fs::read(&target).unwrap();
    let reader = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&target)
        .unwrap();
    assert!(repo.save(Some(&version), workflow("Replacement")).is_err());
    assert_eq!(fs::read(&target).unwrap(), original);
    assert_eq!(fs::read_dir(&repo.root).unwrap().count(), 2);
    drop(reader);
    repo.save(Some(&version), workflow("Retry")).unwrap();
}

#[test]
fn corrupt_unsupported_and_oversized_records_are_listed_without_overwriting() {
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let good = repo.save(None, workflow("Good")).unwrap();
    let corrupt = repo.save(None, workflow("Corrupt")).unwrap();
    fs::write(repo.path(&corrupt.id), b"broken").unwrap();
    let future = repo.save(None, workflow("Future")).unwrap();
    fs::write(repo.path(&future.id), br#"{"schemaVersion":99}"#).unwrap();
    let big = repo.save(None, workflow("Big")).unwrap();
    File::create(repo.path(&big.id))
        .unwrap()
        .set_len(FILE_LIMIT + 1)
        .unwrap();
    let list = repo.list().unwrap();
    assert_eq!(list.len(), 4);
    assert_eq!(
        list.iter().find(|row| row.id == good.id).unwrap().error,
        None
    );
    assert_eq!(
        list.iter().find(|row| row.id == future.id).unwrap().error,
        Some(AppError::STORE_VERSION)
    );
    for broken in [corrupt, big] {
        assert_eq!(
            list.iter().find(|row| row.id == broken.id).unwrap().error,
            Some(AppError::STORE_INVALID)
        );
        assert_eq!(
            repo.save(Some(&broken), workflow("Do not overwrite")),
            Err(AppError::STORE_INVALID)
        );
    }
}

#[test]
fn strict_ids_actions_metadata_and_references_reject_invalid_records() {
    assert!(WorkflowId::parse("../guide".into()).is_err());
    assert!(WorkflowId::parse("12345678-1234-1234-8234-123456789abc".into()).is_err());
    let fixture = Fixture::new();
    let repo = fixture.repo();
    let version = repo.save(None, workflow("Guide")).unwrap();
    let path = repo.path(&version.id);
    let original: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for (field, invalid) in [("width", json!(0)), ("height", json!(100000))] {
        let mut record = original.clone();
        record["workflow"]["steps"][1]["image"]["metadata"][field] = invalid;
        fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(matches!(
            repo.load(&version.id),
            Err(AppError::STORE_INVALID)
        ));
    }
    let mut record = original.clone();
    record["workflow"]["steps"][1]["image"]["pngBase64"] = json!("not a png");
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(matches!(
        repo.load(&version.id),
        Err(AppError::STORE_INVALID)
    ));
    let mut record = original;
    record["workflow"]["steps"][1]["source"]["action"]["type"] = json!("execute");
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(matches!(
        repo.load(&version.id),
        Err(AppError::STORE_INVALID)
    ));
    let mut data = workflow("Guide");
    data.steps[1].id = data.steps[0].id;
    assert!(data.validate().is_err());
    let mut data = workflow("Guide");
    data.steps[1].source = StoredSource::Recorded {
        sequence: 1,
        action: Action::Click {
            button: MouseButton::Left,
            point: TargetPoint {
                qualification: None,
                space: CoordinateSpace::TargetClientPixels,
                x: 10,
                y: 1,
                width: 10,
                height: 5,
            },
        },
    };
    assert!(data.validate().is_err());
}

#[test]
fn unsafe_directory_root_is_rejected() {
    assert!(
        FileWorkflowRepository::new(PathBuf::from("relative"))
            .list()
            .is_err()
    );
    let fixture = Fixture::new();
    let actual = fixture.0.join("actual");
    let alias = fixture.0.join("alias");
    fs::create_dir(&actual).unwrap();
    #[cfg(windows)]
    {
        let result = std::process::Command::new("cmd.exe")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&alias)
            .arg(&actual)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result);
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(&actual, &alias).unwrap();
    assert!(FileWorkflowRepository::new(alias).list().is_err());
}
