# PST-001-FIX2 implementation report

The user confirmed Windows desktop Batch A passed and Batch B failed. The correction is on `feature/workflow-persistence`, based on PDF-001 commit `007ebda747f172064b4b1229e185b86baa659573`. Independent corrected-source review passed. The user confirmed T03 New recording replacement, T04 Save/Discard/Cancel, T05 Failed startup preserves unsaved work, T06A Redaction persistence, T06B Conflicting-save protection, and T07 Corruption isolation and graceful shutdown passed on FIX2. T07 accepts Continue/Cancel on clean close. Removing that confirmation is deferred to UX-001. See the [final acceptance matrix](../../08_TEST_SPECIFICATION.md#pst-001-final-acceptance).

## Recording investigation

The previous dirty Start path set an inline confirmation above the recording workspace and intentionally did not invoke `start_recording` until confirmation. At a deep scroll position it could remain offscreen while the selected target and Idle state remained visible. A native close could also replace an outstanding confirmation, and a later click obtained a fresh revision without checking that it was the revision presented to the user. These were concrete control-flow defects. Save could apply and clear pending editor text before a disk failure, leaving a dirty draft and changed inputs in memory.

After a successful start IPC, Rust reserves Starting and returns its runtime session ID. The worker acquires the desktop mutex, resolves the selected HWND identity, initializes hooks and the indicator, and checks target validity and cancellation before activating the new independent draft. Activation clears the stored workflow association. Windows admission still requires the selected external window to be foreground and unmodified F8 or allowed mouse input after arming. A worker regression passed with one rejected off-target input, one accepted on-target F8, and a one-step unsaved workflow after Stop. Startup failure and cancellation tests preserve the previous workflow.

Idle resets the live action count. A successful stop with no accepted input also yields an empty editable workflow. Consequently, the reported Idle and empty-workflow screenshot alone cannot identify whether the original attempt was waiting for confirmation, failed before activation, or finished without accepted input. The corrected UI distinguishes Starting, Recording with target-switch instructions, startup failure with its reason, and the last completed action count or zero-input result. This investigation did not reproduce the user's original Windows input sequence.

## Corrections

- A native HTML modal stays centered in the viewport, blocks the background, and defaults focus to Cancel. Escape cancels when no operation is running. The dialog displays progress, errors and the previous saved-pixels warning.
- Each modal choice checks the presented revision before continuing. One native close can wait behind another intent or operation. Duplicate close events do not replace the current confirmation. The main ShowHow window requests normal Tauri restore and focus once per prompt, with taskbar attention if focus is denied. The recording target is switched by the user.
- Save validates a staged text candidate under the existing reservation. It publishes disk state before changing the open draft or clearing the editor buffer. Failed publication preserves both. Discard still waits for successful Open or acknowledgement of the exact recording activation. Cancel performs no workflow mutation. A clean saved workflow can start a separate recording without confirmation.

## Verification

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 80 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 44 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs scripts/test-replacement-discard.mjs scripts/test-workflow-intent.mjs` | PASS, 11 tests |
| `node scripts/test-confirmation-dialog.mjs` | PASS, headless Edge at deep scroll |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

The browser test exercises viewport geometry, default Cancel focus, Tab and Shift+Tab, blocked background click, busy Escape handling, and focus restoration. It does not exercise Windows foreground activation or physical keyboard hooks. No dependencies, storage schema or Day 1 evidence changed. Existing [storage and close limitations](PST-001_IMPLEMENTATION_REPORT.md#remaining-limits) still apply.

## Windows 11 Batch B retest

Launch the rebuilt `target\debug\showhow-app.exe` and use the [synthetic target](PST-001_IMPLEMENTATION_REPORT.md#windows-11-desktop-acceptance).

1. **Clean replacement and first action.** Open a clean saved workflow. Select the fixture and click Start recording. Verify no discard prompt. Wait for Recording, switch to the exact selected external window, release all modifiers, press F8 once, then F9. Verify one accepted action and a new unsaved workflow containing one step.
2. **Modal and decisions.** Create pending edits and scroll the recording page down. Trigger Start, Open and Alt+F4 separately. Verify the prompt is centered, focus starts on Cancel, Tab and Shift+Tab stay within the modal, background controls do not respond, and Escape preserves pending work. Try a second Alt+F4 while a prompt is already open. Verify a single Close prompt waits behind the first rather than replacing it.
3. **Save and failure retry.** Select Save & Continue with invalid text and confirm the active draft and typed values remain. Correct the text and retry. For a previously saved synthetic workflow, an external file handle that disallows replacement can also exercise the disk-failure path. Verify the prompt gives an error and the editor and saved file remain intact. Release the handle and retry. Verify the redaction warning still appears for unsaved screenshot changes.
4. **Failed or cancelled startup.** Close the selected target before approving Discard for a new recording. Verify the startup error and retained pending work. Open a different saved workflow with explicit Discard, enter new pending text, and verify a subsequent refresh preserves it. If Starting can be intercepted, stop there and verify the original draft remains. Finally close normally and verify exit code 0.

If no action is accepted on the valid fixture, record the displayed phase and error, the fixture window selected, and whether the native Recording indicator appeared before F8.
