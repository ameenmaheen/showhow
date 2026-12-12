# RPL-001-FIX3 implementation report

2026-12-08 · feature/workflow-replay

## Findings

The original TC01A code collapsed unrelated cancellations into replay_cancelled. The original first trigger cannot be recovered. FIX3 latches the first monitor event atomically. Codes distinguish unexpected_input, focus_changed, f10, geometry_change, display_change, desktop_locked, suspend, monitoring_failed, user_stop, shutdown, replay_held_input, replay_focus_timeout and replay_session_timeout. Focus handoff now waits until the controlled receiver is foreground and input is released before starting its stability interval. The native dispatch still checks held input independently and no action is retried.

Saving previously launched a library refresh without awaiting it and silently ignored list failures. FIX3 awaits refresh, surfaces a refresh failure separately from a successful save, and prevents an older startup listing from overwriting a newer result. The original TC01B failure was not reproduced. A replay lease is dropped after native teardown and desktop lease release before terminal status is published.

## Integrated test evidence

The opt-in Tauri test passed through the bundled React UI using two synthetic F8 steps seeded in memory by the import service. It exercised pending editor text, Save All Changes, two separate step approvals, native delivery to the controlled receiver, Save Workflow, and reopening from the refreshed Saved workflows list. It used a separate temporary library and test-driven focus. Physical recording and user-driven focus were not executed in this automated run. A separate test verifies first-reason retention and allowed interactive focus restoration. The original reports remain historical evidence.

## Repeat TC01A and TC01B on Windows 11

1. Launch target/debug/showhow-app.exe from the repository root on one active display. Open a harmless external window. In Recording select it, disable screenshots, start, then focus it. Press and release F8 twice, then F9. Wait for a complete workflow with exactly two F8 steps.
2. Edit the title. Click Save All Changes. For TC01A, leave the workflow in memory. For TC01B, click Save Workflow and stay in Recording. Check the title under Saved workflows. If refresh fails, note the visible error and use Refresh library. Open the saved title to verify it reloads.
3. Prepare the plan in Replay, approve the plan and approve only the first F8. Switch focus to the ShowHow controlled receiver within ten seconds. Release keys and buttons and wait for step 2. Return to ShowHow, approve step 2, and restore focus again. Expect Replay complete. If it stops, preserve the first bracketed code and step number.
4. Start a fresh plan, cancel with F10, wait for Replay stopped, then return to Recording. Save Workflow and verify the updated row can be reopened. The replay operation must not hold the library reservation after terminal cleanup.
5. From the x64 MSVC developer shell, run npm.cmd run build and cargo test -p showhow-app --features custom-protocol --locked --offline live_tauri_replays_unsaved_f8_workflow -- --ignored --nocapture. Set CARGO_HOME to the repository .cargo-cache beforehand. Set SHOWHOW_TEST_MANUAL_FOCUS=1 if testing the harness with manual focus restoration.

All approvals, target verification, native receipt checks and the controlled receiver restriction remain in force. Physical user acceptance and independent review remain pending.

## Automated verification

The locked offline workspace and isolated core suites, formatting, Clippy with warnings denied, workspace boundary checks, 14 Node regressions, Edge dialog regression, frontend build, offline x64 Windows debug build, and Git whitespace check passed.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.
