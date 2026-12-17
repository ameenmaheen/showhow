use super::*;
use crate::{
    EncodedPreview, LibraryEntry, ScreenshotAsset, StoredVersion, WorkflowData, WorkflowId,
    WorkflowRepository,
};

struct Repository<'a> {
    stored: Mutex<Option<(StoredVersion, WorkflowData<ScreenshotAsset>)>>,
    on_save: &'a (dyn Fn() -> Result<(), AppError> + Sync),
    fail_load: AtomicBool,
}

impl WorkflowRepository for Repository<'_> {
    fn list(&self) -> Result<Vec<LibraryEntry>, AppError> {
        Ok(Vec::new())
    }
    fn load(
        &self,
        _: &WorkflowId,
    ) -> Result<(StoredVersion, WorkflowData<EncodedPreview>), AppError> {
        if self.fail_load.load(Ordering::Acquire) {
            return Err(AppError::STORE_INVALID);
        }
        let (version, data) = lock(&self.stored).clone().ok_or(AppError::STORE_IO)?;
        Ok((
            version,
            data.map_images(|asset| {
                Ok(EncodedPreview {
                    width: asset.metadata.width,
                    height: asset.metadata.height,
                    asset,
                    bytes: vec![1, 2, 3],
                })
            })?,
        ))
    }
    fn save(
        &self,
        previous: Option<&StoredVersion>,
        data: WorkflowData<ScreenshotAsset>,
    ) -> Result<StoredVersion, AppError> {
        (self.on_save)()?;
        let version = StoredVersion {
            id: WorkflowId::parse("12345678-1234-4234-8234-123456789abc".into())?,
            revision: previous.map_or(1, |old| old.revision + 1),
        };
        *lock(&self.stored) = Some((version.clone(), data));
        Ok(version)
    }
}

#[test]
fn persistence_round_trip_replaces_runtime_identity_and_preserves_sanitized_assets() {
    use crate::workflow::WorkflowEdit;
    let (service, _, _) = redaction_fixture(2);
    let old = redaction_command(&service, 0);
    let original_session = old.session_id;
    service.redact_screenshot(old).unwrap();
    let image = redaction_command(&service, 0);
    let old_step = redaction_command(&service, 1).step_id;
    edit(
        &service,
        WorkflowEdit::RemoveScreenshot { step_id: old_step },
    )
    .unwrap();
    edit(
        &service,
        WorkflowEdit::AddManual {
            instruction: "Manual note".into(),
        },
    )
    .unwrap();
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let status = service.persistence_status();
    assert!(status.dirty);
    let saved = service
        .save_workflow(
            &repository,
            status.revision,
            status.content_revision,
            Some(WorkflowEdit::SaveText {
                title: Some("Published title".into()),
                description: None,
                instructions: Vec::new(),
                manual_instruction: None,
            }),
        )
        .unwrap();
    assert!(!saved.dirty);
    assert_eq!(saved.content_revision, status.content_revision + 1);
    assert_eq!(
        service.draft().unwrap().workflow.unwrap().title,
        "Published title"
    );
    let identity = saved.stored.unwrap();
    {
        let saved = lock(&repository.stored);
        let workflow = &saved.as_ref().unwrap().1;
        assert!(workflow.steps[1].image.is_none());
        assert_eq!(workflow.steps[2].instruction, "Manual note");
        let source = &workflow.steps[0].image.as_ref().unwrap().rgba;
        let original = original_rgba();
        for (index, pixel) in source.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (index % 7, index / 7);
            let expected = if (1..6).contains(&x) && (1..4).contains(&y) {
                &[0, 0, 0, 255]
            } else {
                &original[index * 4..index * 4 + 4]
            };
            assert_eq!(pixel, expected);
        }
    }
    let fresh = service
        .load_workflow(&repository, &identity.id, saved.revision, false)
        .unwrap();
    assert_eq!(fresh.stored.unwrap(), identity);
    assert!(!fresh.dirty);
    let updated = redaction_command(&service, 0);
    assert_ne!(updated.session_id, original_session);
    assert_ne!(updated.image_id, image.image_id);
    assert_eq!(updated.step_id, image.step_id);
    assert!(service.preview(original_session, &image.image_id).is_err());
    service.redact_screenshot(updated).unwrap();
    assert!(
        service
            .persistence_status()
            .previous_pixels_may_be_sensitive
    );
}

#[test]
fn reservations_exclude_mutations_and_failed_io_keeps_current_draft() {
    use crate::workflow::WorkflowEdit;
    let (service, _, _) = redaction_fixture(1);
    let status = service.persistence_status();
    let redaction = redaction_command(&service, 0);
    let load_id = crate::WorkflowId::parse("12345678-1234-4234-8234-123456789abc".into()).unwrap();
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| {
            assert!(service.persistence_status().busy);
            assert_eq!(
                edit(
                    &service,
                    WorkflowEdit::AddManual {
                        instruction: "Blocked".into()
                    }
                ),
                Err(AppError::STORE_BUSY)
            );
            assert_eq!(
                service.prepare_close(status.revision, true),
                Err(AppError::STORE_BUSY)
            );
            assert!(matches!(
                service.start_with_capture(target(), status.revision, true, false),
                Err(AppError::STORE_BUSY)
            ));
            Err(AppError::STORE_IO)
        },
        fail_load: AtomicBool::new(true),
    };
    let unchanged = service.draft().unwrap().workflow.unwrap();
    assert!(matches!(
        service.save_workflow(
            &repository,
            status.revision,
            status.content_revision,
            Some(WorkflowEdit::SaveText {
                title: Some("Unpublished title".into()),
                description: None,
                instructions: Vec::new(),
                manual_instruction: Some("Unpublished note".into()),
            })
        ),
        Err(AppError::STORE_IO)
    ));
    let retained = service.draft().unwrap().workflow.unwrap();
    assert_eq!(retained.title, unchanged.title);
    assert_eq!(retained.steps.len(), unchanged.steps.len());
    assert_eq!(service.snapshot().content_revision, status.content_revision);
    assert!(matches!(
        service.load_workflow(&repository, &load_id, status.revision, false),
        Err(AppError::STORE_DIRTY)
    ));
    assert!(matches!(
        service.load_workflow(&repository, &load_id, status.revision, true),
        Err(AppError::STORE_INVALID)
    ));
    assert!(!service.persistence_status().busy);
    assert!(service.persistence_status().dirty);
    assert_eq!(service.snapshot().revision, status.revision);
    assert!(
        service
            .preview(redaction.session_id, &redaction.image_id)
            .is_ok()
    );
    assert_eq!(
        service.prepare_close(status.revision, false),
        Err(AppError::STORE_DIRTY)
    );
    assert_eq!(
        service.prepare_close(status.revision - 1, true),
        Err(AppError::STALE)
    );
    service.prepare_close(status.revision, true).unwrap();
    assert_eq!(
        edit(
            &service,
            WorkflowEdit::AddManual {
                instruction: "Blocked".into()
            }
        ),
        Err(AppError::STORE_BUSY)
    );
    service.release_close();
    edit(
        &service,
        WorkflowEdit::AddManual {
            instruction: "Allowed after close abort".into(),
        },
    )
    .unwrap();
}

#[test]
fn recording_replacement_uses_saved_revision_even_after_deleting_the_final_step() {
    use crate::workflow::WorkflowEdit;
    let (service, fake) = setup();
    completed_draft(&service, &fake);
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let status = service.persistence_status();
    let saved = service
        .save_workflow(&repository, status.revision, status.content_revision, None)
        .unwrap();
    let identity = saved.stored.unwrap();
    let loaded = service
        .load_workflow(&repository, &identity.id, saved.revision, false)
        .unwrap();
    let draft = service.draft().unwrap();
    let final_step = draft.workflow.unwrap().steps[0].id;
    // A clean, nonempty saved workflow needs no discard approval either.
    service
        .start(TargetId("invalid".into()), loaded.revision, false)
        .unwrap();
    await_worker(&service);
    assert_eq!(service.draft().unwrap().session_id, draft.session_id);
    assert!(!service.persistence_status().dirty);
    edit(
        &service,
        WorkflowEdit::Delete {
            step_id: final_step,
        },
    )
    .unwrap();

    let dirty = service.persistence_status();
    assert!(dirty.dirty);
    assert!(!service.draft().unwrap().requires_replacement());
    assert_eq!(
        service.start(target(), loaded.revision, true),
        Err(AppError::STALE)
    );
    assert_eq!(
        service.start(target(), dirty.revision, false),
        Err(AppError::REPLACE_REQUIRED)
    );

    // Approval authorizes the attempt. A failed startup keeps the dirty draft.
    service
        .start(TargetId("invalid".into()), dirty.revision, true)
        .unwrap();
    await_worker(&service);
    assert_eq!(service.snapshot().error, Some(AppError::INVALID_TARGET));
    assert_eq!(service.draft().unwrap().session_id, draft.session_id);
    assert!(service.persistence_status().dirty);

    let status = service.persistence_status();
    let saved = service
        .save_workflow(&repository, status.revision, status.content_revision, None)
        .unwrap();
    assert!(!saved.dirty);
    service.start(target(), saved.revision, false).unwrap();
    wait(|| service.snapshot().state == SessionState::Recording);
    assert_ne!(service.draft().unwrap().session_id, draft.session_id);
    assert!(service.persistence_status().stored.is_none());
}

#[test]
fn replacement_startup_cancellation_preserves_saved_workflow_and_success_collects_first_action() {
    let (service, fake) = setup();
    completed_draft(&service, &fake);
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let status = service.persistence_status();
    let saved = service
        .save_workflow(&repository, status.revision, status.content_revision, None)
        .unwrap();
    let first = service.draft().unwrap().session_id;

    // Hold native initialization just before the first non-accepting poll.
    let (entered, ready) = mpsc::sync_channel(1);
    let (release, resume) = mpsc::sync_channel(1);
    *lock(&fake.poll_gate) = Some((entered, resume));
    let starting = service.start(target(), saved.revision, false).unwrap();
    ready.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(service.snapshot().state, SessionState::Starting);
    assert_ne!(starting.session_id, Some(first));
    push(
        &fake,
        InputBatch {
            control: Some(RecordingControl::Stop),
            ..InputBatch::default()
        },
    );
    release.send(()).unwrap();
    await_worker(&service);
    assert_eq!(service.snapshot().state, SessionState::Idle);
    assert!(!service.snapshot().startup_failed);
    assert_eq!(service.draft().unwrap().session_id, first);
    assert_eq!(service.persistence_status().stored, saved.stored);

    // Reject off-target input and include the first admitted action in the new draft.
    let active = start(&service);
    push(
        &fake,
        InputBatch {
            actions: vec![sample(false), sample(true)],
            control: Some(RecordingControl::Stop),
            ..InputBatch::default()
        },
    );
    await_worker(&service);
    let draft = service.draft().unwrap();
    assert_eq!(Some(draft.session_id), active.session_id);
    assert_ne!(draft.session_id, first);
    assert_eq!(draft.actions.len(), 1);
    assert_eq!(
        draft.actions[0].action,
        Action::Shortcut { key: Shortcut::F8 }
    );
    assert_eq!(draft.workflow.unwrap().steps.len(), 1);
    assert!(service.persistence_status().dirty);
    assert!(service.persistence_status().stored.is_none());
}

#[test]
fn package_import_checks_revision_and_dirty_state_and_never_starts_input() {
    let (service, fake) = setup();
    let recorded = completed_draft(&service, &fake);
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let status = service.persistence_status();
    let saved = service
        .save_workflow(&repository, status.revision, status.content_revision, None)
        .unwrap();
    let version = saved.stored.as_ref().unwrap();
    let (_, package) = repository.load(&version.id).unwrap();
    assert!(matches!(
        service.export_package(saved.revision - 1, saved.content_revision, true, |_| Ok(())),
        Err(AppError::STALE)
    ));
    assert_eq!(
        service.export_package(saved.revision, saved.content_revision, false, |data| {
            assert!(data.steps.iter().all(|step| step.image.is_none()));
            Ok(data.steps.len())
        }),
        Ok(1)
    );
    edit(
        &service,
        crate::workflow::WorkflowEdit::AddManual {
            instruction: "Unsaved".into(),
        },
    )
    .unwrap();
    let dirty = service.persistence_status();
    assert!(matches!(
        service.import_package(saved.revision, true, package.clone()),
        Err(AppError::STALE)
    ));
    assert!(matches!(
        service.import_package(dirty.revision, false, package.clone()),
        Err(AppError::STORE_DIRTY)
    ));
    assert_eq!(service.draft().unwrap().session_id, recorded.session_id);
    assert_eq!(service.draft().unwrap().workflow.unwrap().steps.len(), 2);
    let mut invalid = package.clone();
    invalid.next_step_id = 0;
    assert!(matches!(
        service.import_package(dirty.revision, true, invalid),
        Err(AppError::STORE_INVALID)
    ));
    assert_eq!(service.draft().unwrap().session_id, recorded.session_id);
    let imported = service
        .import_package(dirty.revision, true, package)
        .unwrap();
    assert_eq!(imported.state, SessionState::Idle);
    assert!(imported.dirty && imported.stored.is_none());
    let current = service.draft().unwrap();
    assert_ne!(current.session_id, recorded.session_id);
    assert!(current.actions.is_empty());
    assert_eq!(current.workflow.unwrap().steps.len(), 1);
    assert!(!fake.opened.load(Ordering::Acquire));
    assert!(!fake.leased.load(Ordering::Acquire));
    assert_eq!(repository.load(&version.id).unwrap().0, *version);
}

#[test]
fn external_replay_requires_fresh_plan_after_library_load_and_package_import() {
    use crate::{
        ReplayDispatch, ReplayError, ReplayInput, ReplayIntervention, ReplayRevision, ReplayState,
    };

    #[derive(Default)]
    struct Observer(usize);
    impl ReplayDispatch for Observer {
        fn dispatch_once(
            &mut self,
            target: &TargetId,
            input: ReplayInput,
            _: &ReplayIntervention,
        ) -> Result<(), ReplayError> {
            assert_eq!(target.0, "qualified-fixture");
            assert_eq!(input, ReplayInput::F8);
            self.0 += 1;
            Ok(())
        }
    }

    let (service, fake) = setup();
    completed_draft(&service, &fake);
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let prepare = || {
        let snapshot = service.snapshot();
        service
            .prepare_replay_plan(
                ReplayRevision {
                    draft: service.draft().unwrap().session_id,
                    content_revision: snapshot.content_revision,
                },
                TargetId("qualified-fixture".into()),
            )
            .unwrap()
            .for_external_target(None)
    };

    let mut previous_confirmation = None;
    let mut observer = Observer::default();
    for origin in 0..3 {
        let plan = prepare();
        let id = plan.id();
        let (mut replay, lease) = service.reserve_replay(plan, id).unwrap();
        let latch = ReplayIntervention::default();
        replay
            .approve_step(replay.next_approval().unwrap(), &mut observer, &latch)
            .unwrap();
        let token = replay.outcome_confirmation().unwrap();
        if let Some(stale) = previous_confirmation {
            assert_eq!(
                replay.confirm_outcome(stale, &latch),
                Err(ReplayError::Stale)
            );
        }
        replay.confirm_outcome(token, &latch).unwrap();
        assert_eq!(replay.state(), ReplayState::Complete);
        previous_confirmation = Some(token);
        drop(lease);
        let current = service.persistence_status();
        if origin == 0 {
            let saved = service
                .save_workflow(
                    &repository,
                    current.revision,
                    current.content_revision,
                    None,
                )
                .unwrap();
            service
                .load_workflow(
                    &repository,
                    &saved.stored.unwrap().id,
                    saved.revision,
                    false,
                )
                .unwrap();
        } else if origin == 1 {
            let (_, package) = repository.load(&current.stored.unwrap().id).unwrap();
            service
                .import_package(current.revision, false, package)
                .unwrap();
        }
    }
    assert_eq!(observer.0, 3);
}

#[test]
fn saved_export_validates_revision_and_blocks_pre_redaction_pixels_without_replacing_draft() {
    let (service, _, _) = redaction_fixture(1);
    let repository = Repository {
        stored: Mutex::new(None),
        on_save: &|| Ok(()),
        fail_load: AtomicBool::new(false),
    };
    let status = service.persistence_status();
    let saved = service
        .save_workflow(&repository, status.revision, status.content_revision, None)
        .unwrap();
    let version = saved.stored.unwrap();
    let command = redaction_command(&service, 0);
    let session = command.session_id;
    service.redact_screenshot(command).unwrap();
    let current = service.persistence_status();
    assert!(current.previous_pixels_may_be_sensitive);
    assert_eq!(
        service
            .export_saved(&repository, current.revision, &version, true, |_| Ok(()))
            .unwrap_err()
            .code,
        "export_saved_pixels"
    );
    let stale = StoredVersion {
        revision: version.revision + 1,
        ..version.clone()
    };
    assert_eq!(
        service.export_saved(&repository, current.revision, &stale, false, |_| Ok(())),
        Err(AppError::STALE)
    );
    service
        .export_saved(&repository, current.revision, &version, false, |workflow| {
            assert!(workflow.steps.iter().all(|step| step.image.is_none()));
            assert!(service.persistence_status().busy);
            Ok(())
        })
        .unwrap();
    assert!(!service.persistence_status().busy);
    assert_eq!(service.draft().unwrap().session_id, session);
    assert!(service.persistence_status().dirty);
    let saved = service
        .save_workflow(
            &repository,
            current.revision,
            current.content_revision,
            None,
        )
        .unwrap();
    service
        .export_saved(
            &repository,
            saved.revision,
            &saved.stored.unwrap(),
            true,
            |workflow| {
                let asset = workflow.steps[0].image.as_ref().unwrap();
                assert_eq!(&asset.rgba[(7 + 1) * 4..(7 + 2) * 4], &[0, 0, 0, 255]);
                Ok(())
            },
        )
        .unwrap();
}
