# RPL-001-FIX2 implementation report

**2026-12-08 · feature/workflow-replay · independent review and user TC01 retest pending**

## TC01 reproduction and root cause

The failure reproduced in the actual Tauri application with its bundled React WebView and production Replay commands. The regression seeded one synthetic F8 action through the normal import service and did not read or write a workflow library record. Windows accepted both SendInput events. The target receiver matched both tagged events. The low-level keyboard hook reported zero of two expected events, so the safety deadline stopped replay. Testing the standalone controlled receiver alone did not reveal the problem.

The integrated result was unchanged with a bounded test tag, a separate hook thread, or an explicit F8 scan code. Removing the process's raw-input registrations in an isolated diagnostic run restored delivery. The supported Tauri correction sets the Windows device event filter to Always, which Tao implements by removing its unused raw-device subscriptions. The integrated test passed with the original Win32 hook setup and the supported filter in place. ShowHow consumes standard WebView input and its own Win32 recording/replay hooks. The correction does not relax target checks, tagged receipts, the hook deadline, or the no-retry policy.

## Bounded delivery diagnostics

The UI shows a safe message and stable code. No native input tags, keyboard streams, window metadata, or receiver contents are included.

| Code | Meaning |
| --- | --- |
| replay_submit_rejected | Windows did not accept the expected submission. |
| replay_submit_partial | Windows accepted only part of the pair. Replay attempts only release cleanup, then stops. |
| replay_hook_timeout | The native hook missed one or more expected events before the deadline. |
| replay_receiver_timeout | The native hook matched the events but the receiver did not acknowledge all of them before the deadline. |
| replay_receiver_mismatch | The receiver saw an unexpected event in the guarded delivery window. |

## Save prerequisites and TC01 retest

Replay accepts a complete, nonempty workflow on the current revision. It blocks preparation while React holds unapplied text or an unfinished manual note. Save Workflow writes a local library copy and applies pending editor text, which explains why it can appear necessary. The observed user's exact pending editor state is unknown. The integrated regression confirmed the preparation gate with pending text, applied Save All Changes, then replayed F8 successfully without any library record.

1. Run `Start-Process .\target\debug\showhow-app.exe` from the repository root on Windows 11. Use a local interactive desktop with one active display.
2. In Recording, start a session against a harmless synthetic window. Focus it, press unmodified F8 once, then F9. Wait for a Complete workflow and check that the executable action is F8. Right-click or wheel actions block the whole plan.
3. If you edited title, description, or instructions, choose **Save All Changes** in Recording. Add any pending manual note as a step or clear it. Use **Save Workflow** to persist to the local library if the scenario requires saving or reopening. An in-memory workflow with applied edits can replay in the same app session.
4. Open Replay and choose **Prepare for controlled receiver**. Review the plan, approve it, and approve the F8 step. Switch focus to the controlled receiver within ten seconds and release all keys and buttons. Verify **Replay complete**. Repeat once with a saved/reopened workflow and once without saving to the library.
5. For a failure, report the bracketed code and the step type. Never rerun an uncertain action automatically.

To run the integrated regression from a standard-user x64 MSVC developer PowerShell:

```powershell
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
$env:CARGO_NET_OFFLINE = 'true'
npm.cmd run build
cargo test -p showhow-app --features custom-protocol --locked --offline live_tauri_replays_unsaved_f8_workflow -- --ignored --nocapture
```

The test uses the real React buttons and Tauri IPC, starts the real controlled receiver, and expects the worker's completed state. The test temporarily focuses only its own receiver. Production continues to require user-driven focus.

## Verification

- 103 default workspace tests and 54 isolated core tests passed.
- Formatting, warnings-denied Clippy, workspace boundaries, 14 Node regressions, headless Edge confirmation checks, TypeScript/Vite, offline x64 Tauri debug build, and Git whitespace checks passed.
- The opt-in actual Tauri F8 regression passed after failing on the original configuration.
- The opt-in native checks passed for exact click/F8 counts, the emergency-stop latch after one click, display notifications with unchanged receiver geometry, and cancellation of unrelated synthetic input. This does not establish a physical F10 press or cover all physical interruption timings.
- No manifest dependency or lockfile changes. Day 1 spike and feasibility evidence are unchanged.

RPL-D01 through RPL-D10 remain in force. The check-to-injection race, possible silent hook removal, and controlled receiver restriction remain. UX-001 now records a single OK button for informational errors. Broader application replay is outstanding.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.
