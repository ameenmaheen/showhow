# Test specification

[ShowHow documentation home](../README.md)

UX-001-FIX adds blank-description and persistent record identity regressions. The isolated WebView fixture is used for visual checks at 880 × 700 and 1280 × 800. See the [FIX report](review-artifacts/2026-12-08/UX-001-FIX_IMPLEMENTATION_REPORT.md).

UX-001 library regression follows the production WebView through save, list, reopen and confirmed delete in an isolated library. Verify the open draft survives removal, pending text and active recording or replay block deletion, Cancel leaves the file intact, and external exports are untouched. See the [UX-001 report](review-artifacts/2026-12-08/UX-001_IMPLEMENTATION_REPORT.md).

RPL-001-FIX2 adds an opt-in integrated test that starts the actual Tauri application and performs Replay actions through the bundled React UI. It verifies that pending editor text blocks preparation and that Save All Changes enables F8 replay without a saved library record. See the [FIX2 verification and acceptance procedure](review-artifacts/2026-12-08/RPL-001-FIX2_IMPLEMENTATION_REPORT.md).

RPL-001-FIX tests display changes without relying on a receiver resize. Coverage includes resolution, active display-path identity, DPI, rotation, failed queries and four Windows notification types. Controlled intervention tests arm a pre-submission dispatch gate so physical input can be reproduced without guessing the timing of SendInput. Follow the [FIX acceptance matrix](review-artifacts/2026-12-08/RPL-001-FIX_IMPLEMENTATION_REPORT.md).

RPL-001 tests cover plan identity and revision, one-use step approval, manual checkpoints, blocked actions, pause and cancellation, and terminal adapter errors. The native receiver tests observed exact tagged and total counts for a normal click/F8 run and cancellation via the production stop latch after one click. Automated tests covered release-only handling for a mocked partial submission and the cross-process desktop mutex. Focus and geometry rejection, physical F10 independent of the WebView, and integrated desktop replay remain user acceptance gates. [RPL-001 report](review-artifacts/2026-12-08/RPL-001_IMPLEMENTATION_REPORT.md)

RPL-D09 mock tests cover an ordered tagged self-event pair, unexpected tags or edges, external synthetic input, each physical-input category, focus loss, target identity or geometry loss, lock, suspend, monitor failure, and cancellation before or during adapter dispatch. The controlled Windows receiver test must separately exercise each intervention, count input in the receiver, confirm that ordinary intervention passes through, and confirm no subsequent replay action or automatic resume. Run matching tagged replay events without interference to check false cancellation. Repeat intervention with the WebView unresponsive. These Windows checks remain pending.

## Foundation acceptance

| ID | Verification | Expected result |
| --- | --- | --- |
| FND-T01 | Isolated core tests | Coordinator is Idle at revision zero; caller mutation of a snapshot cannot alter authoritative state |
| FND-T02 | Adapter unit tests | Windows declares six unimplemented features; fallback declares native features unsupported |
| FND-T03 | App serialization tests | All response names and status values match the TypeScript contract |
| FND-T04 | Cargo metadata and boundary check | Four production members; no reverse or extra internal dependency; spike excluded |
| FND-T05 | Formatting, Clippy, TypeScript/Vite and unbundled debug build | Commands succeed with locked dependencies |
| FND-T06 | Interactive Windows 11 | Distinct ShowHow Home, correct Rust metadata, Idle, six status labels, no recording or replay, normal exit |

See the [implementation report](review-artifacts/2026-12-03/FND-001_IMPLEMENTATION_REPORT.md) for actual results and exact launch commands. The Day 1 fixture evidence remains in the [feasibility report](FEASIBILITY_REPORT.md).

### FND-T06 result

**PASS (user-confirmed Windows 11 desktop acceptance).** ShowHow launched and closed normally. No `showhow-app` process remained. The terminal reported `ShowHow exit code: 0`. Independent static source review **PASS**. The review found no blocking source defects. Windows build and automated test results are from prior Codex verification. Mermaid renderer-backed validation and SVG generation remain deferred.

## REC-001 verification

Automated coverage includes session transitions, duplicate and stale commands, target validation and loss, filtering, ordering, overflow, exclusion, failed teardown, repeated starts, error serialization, typed IPC and workspace boundaries. Windows adapter tests exercise key classification, wheel payload conversion and wrap-safe admission timestamps without starting desktop hooks.

Windows 11 desktop acceptance **PASS**, user-confirmed for all 14 checks in the [REC-001 implementation report](review-artifacts/2026-12-03/REC-001_IMPLEMENTATION_REPORT.md). Live recording, input filtering, stop and repeated start, cross-process exclusion, and closure during active recording all passed. The user confirmed normal process termination with no remaining ShowHow processes. This desktop evidence is separate from the prior automated verification. The original review was conditional. Corrected-source review passed as recorded below.

## REC-001-FIX verification

Mock regression cases cover draft retention after startup failure, explicit revision-bound replacement, indicator startup rejection, pending stop versus target loss or batch fault, and cancellation during failed cleanup. Windows 11 acceptance **PASS**, user-confirmed across basic recording, draft protection, native indicator, synchronized session state, target loss, and cleanup/restart. Active close returned exit code 0 with no remaining process. The next Complete draft contained exactly one F8. The indicator was absent from the tested ordinary Windows screenshot. ChatGPT corrected-source review **PASS**. The separate prior Codex results recorded 25 workspace and 13 isolated core tests passing. The original 14 user-confirmed results apply to the pre-fix REC-001 build. See the [REC-001-FIX report](review-artifacts/2026-12-05/REC-001-FIX_IMPLEMENTATION_REPORT.md) for actual commands and the desktop checklist.

## CAP-001 verification

Automated tests cover authorized accepted-action scheduling, disabled and rejected input, pending cancellation, stale sequence and draft results, failures, queue and byte limits, current-draft preview lookup, metadata wire encoding and Windows geometry predicates. The user passed CAP-T01 on the original build, observing live WGC captures, preview rendering and correct action association. The user later confirmed seven corrected-build desktop checks passed, as recorded in the [CAP-001-FIX report](review-artifacts/2026-12-05/CAP-001-FIX_IMPLEMENTATION_REPORT.md). See the [CAP-001 report](review-artifacts/2026-12-05/CAP-001_IMPLEMENTATION_REPORT.md) for commands and the fixture.

## CAP-001-FIX verification

Seven gated tests cover target-loss cancellation, pause and resume, stop, supersession, expiry, shutdown before teardown and stale in-flight completion. They simulate native preparation and count mock native starts. Corrected-source review passed. User Windows 11 acceptance passed all seven checks on 2026-12-06, with exit code 0 after shutdown. The automated baseline remains 42 workspace tests and 27 isolated core tests. [CAP-001-FIX implementation report](review-artifacts/2026-12-05/CAP-001-FIX_IMPLEMENTATION_REPORT.md)

## EDT-001 verification

Automated cases cover completed recording conversion, title and instruction edits, stable identities across moves and deletions, manual-step action separation, active-state and stale-revision rejection, invalid edit atomicity, thumbnail revocation, image size and combined memory limits. Windows desktop acceptance is pending. See the [EDT-001 implementation report](review-artifacts/2026-12-06/EDT-001_IMPLEMENTATION_REPORT.md).

## Deferred product acceptance

Use harmless local windows and explicitly authorized sessions. Test repeated native listener setup and cleanup, mouse target and focus changes, cancellation and independent emergency stop, multiple monitors and DPI, complete selected-region redaction, offline install, integrated PDF and package interchange, invalid and oversized archives, unknown action rejection and absence of arbitrary typed text in persistent data. Track the Day 1 foreground race and unexplained additional click through replay hardening.


## RED-001 verification and acceptance

Automated coverage includes exact retained RGBA pixels inside and outside the rectangle, PNG decoding including alpha and boundaries, downscaled previews, reverse dragging and letterbox mapping, edge rounding, repeated overlap, removed images, stale revisions, Idle enforcement and encoding failure atomicity. Independent source review passed. The user confirmed six of six Windows 11 desktop acceptance checks passed. Follow the exact synthetic-target procedure in the [RED-001 implementation report](review-artifacts/2026-12-06/RED-001_IMPLEMENTATION_REPORT.md).

## PDF-001 verification and acceptance

Automated tests reopen encoded documents, verify A4 pagination, order and edited Unicode text, and compare decoded lossless PDF image samples with the sanitized source, including a retained 902 × 532 image. Tests cover long text, manual steps, removed images, revision conflicts, active-session rejection, renderer cancellation, destination errors and overwrite protection. The original Windows 11 Save As and end-to-end workflow-to-PDF checks passed as part of the user-confirmed acceptance. See the [PDF-001 implementation report](review-artifacts/2026-12-06/PDF-001_IMPLEMENTATION_REPORT.md) for commands and a controlled fixture.

## PDF-001-FIX verification

The original PDF-001 desktop checks passed 6/6. Independent PDF inspection confirmed edited Unicode, pagination, redaction and screenshot removal. Corrected-build checks cover a first-click batch save, invalid batch retaining every typed field, retry, Home and Recording round-trip, explicit discard, the export gate and the exact long-word wrap fixture. See the [targeted procedure](review-artifacts/2026-12-06/PDF-001-FIX_IMPLEMENTATION_REPORT.md). Independent source review passed. The user confirmed all four corrected-build Windows 11 desktop checks passed.

## PST-001 verification

Regression tests exercise lossless round-trip, stored and runtime identities, redaction and removal, validation limits, corrupt and unsupported records, competing writers, staging recovery, Windows sharing violations and junction rejection, failed load safety and persistence reservations. Windows desktop checks cover the local library, save of pending text, Open and recording replacement, Alt+F4, and sensitive-pixel warnings. The correction adds regressions for recording replacement after deleting the final step and a failed or cancelled startup followed by editing another workflow. Follow the [PST-001 implementation report](review-artifacts/2026-12-06/PST-001_IMPLEMENTATION_REPORT.md) and [targeted correction checks](review-artifacts/2026-12-06/PST-001-FIX_IMPLEMENTATION_REPORT.md). PST-001-FIX2 adds test coverage of confirmation decisions, stale approval, one queued native close, publication failure with pending edits, startup cancellation, first accepted action, and native browser dialog focus and backdrop behavior. [Batch B retest](review-artifacts/2026-12-06/PST-001-FIX2_IMPLEMENTATION_REPORT.md)

### PST-001 final acceptance

Independent source review passed. The user confirmed the following Windows 11 desktop results.

| Check | Accepted build | Result |
| --- | --- | --- |
| T01 Save, restart and reopen | FIX | PASS |
| T02 Update saved workflow | FIX | PASS |
| T03 New recording replacement | FIX2 | PASS |
| T04 Save/Discard/Cancel | FIX2 | PASS |
| T05 Failed startup preserves unsaved work | FIX2 | PASS |
| T06A Redaction persistence | FIX2 | PASS |
| T06B Conflicting-save protection | FIX2 | PASS |
| T07 Corruption isolation and graceful shutdown | FIX2 | PASS |

T07 accepts Continue/Cancel for clean-workflow close. Removing that confirmation is deferred to UX-001.

## PKG-001 verification

Test both export modes, exact sanitized RGBA round-trip, exclusion of removed assets, bounded input, corrupt ZIP rejection, checksum and metadata mismatches, unsupported versions or actions, invalid references, cancelled review, stale revisions, dirty-work protection, and destination collisions. The import regression checks that no input adapter or recording lease activates. [Windows desktop procedure](review-artifacts/2026-12-07/PKG-001_IMPLEMENTATION_REPORT.md)

Independent source review passed. The user confirmed all 10 Windows 11 desktop acceptance scenarios passed. The separate CAP-001 indicator overlap correction closed on 2026-12-07. CAP-001-FIX2 adds checks for independent and invalid indicator topology, normal and maximized geometry, changed client bounds and DPI, focus loss, and cancellation before the native call. An opt-in live WGC test verifies underlying target pixels with an overlapping indicator and test popup display affinity disabled. [FIX2 historical procedure](review-artifacts/2026-12-07/CAP-001-FIX2_IMPLEMENTATION_REPORT.md)

FIX2 user desktop results were TC01 normal without overlap **FAIL**, TC02 normal with overlap **FAIL**, and TC03 maximized **PASS**. FIX3 independent source review **PASS**. The user confirmed all six Windows 11 desktop scenarios **PASS** on FIX3. Separately, the automated live WGC test passed all five decorated-window placements and verified opaque masking beyond the associated monitor. Broader multi-monitor and DPI validation remains open. [FIX3 verification and acceptance](review-artifacts/2026-12-07/CAP-001-FIX3_IMPLEMENTATION_REPORT.md)

## UX-001-FIX2

Verify one page heading in each actual WebView view, the four Library sort choices with search, and one Save All Changes notice. The Library date is sourced from the saved record file modification timestamp. The workflow file schema is unchanged. [Desktop acceptance](review-artifacts/2026-12-10/UX-001-FIX2_IMPLEMENTATION_REPORT.md)

### TC05B physical F10 retest (12 December 2026)

Prior result: repeated FAIL. One attempt timed out waiting for receiver foreground, a later attempt delivered exactly one click and then timed out waiting for F10, and the final retest also failed. A successful latch-only probe supplies separate automated evidence.

Close ShowHow and any earlier receiver. From the repository root in a standard-user **x64 Native Tools PowerShell**, run:

```powershell
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target/ux-verification'
Remove-Item Env:SHOWHOW_TEST_REPLAY_STOP_LATCH -ErrorAction SilentlyContinue
$env:SHOWHOW_TEST_PHYSICAL_F10 = '1'
cargo test -p showhow-platform --locked --offline live_controlled_receiver_exact_counts -- --ignored --nocapture
Remove-Item Env:SHOWHOW_TEST_PHYSICAL_F10
```

1. At **Waiting for focus**, select the receiver using its title bar or taskbar entry and release all keys and mouse buttons. The focus timeout is 90 seconds.
2. At **Click delivered — press physical F10 now**, press unmodified F10 on the keyboard with the receiver still focused. Use the keyboard's Fn mode if necessary to emit F10. The second timeout is 90 seconds.
3. Expect **F10 received** and final counts of one additional click and zero F8 events. The receiver closes after showing the result, and the terminal reports one passing test. If it fails, send the terminal diagnostic showing the failed stage, physical F10 count where applicable, and the foreground result.

To check the toolbar separately, switch among Home, Record, Editor, Library, Replay and Settings while replay awaits step approval. Verify the active badge and **Stop replay · F10** remain visible, then stop with the button. Repeat with recording and **Stop recording · F9**. Check terminal replay states on Replay, and verify save badges appear only on Editor and Library.

### Final corrected-build desktop acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.

These are user-confirmed desktop results. Automated regression results are recorded separately in the dated implementation report.

## RPL-002A qualification

Automated tests cover manual conversion, stale and reused confirmation tokens, pause and cancellation, unknown delivery, each draft origin and unchanged controlled receipt behavior. The opt-in external fixture runs in a separate process and checks one F8, zero clicks and termination on target loss. The ordinary Excel profile requires separate interactive acceptance. See [desktop acceptance batches](review-artifacts/2026-12-12/RPL-002A_IMPLEMENTATION_REPORT.md#desktop-acceptance).

### RPL-002A Windows 11 acceptance results

Independent source review passed. The user confirmed Windows 11 TC01?TC08 passed, including normal controlled-receiver replay and physical F10 exact counts.

The original TC07C run submitted F8 while the Find dialog was visible. Actual worksheet focus was unconfirmed. The Format Cells dialog retest passed with cancellation reason `geometry_change`. This evidence leaves Find-dialog behavior unqualified. Keep this original observation separate from the passing retest. The native stop-latch and dispatch-intervention runs are separate from the physical F10 result.

## RPL-002B worksheet click regression

Test exact client-pixel mapping and boundary rejection, legacy and qualified saved/portable metadata, wrong targets, stale approval reuse, cancellation and separate-process exact click counts. Release requires the [blank Excel acceptance procedure](review-artifacts/2026-12-12/RPL-002B_IMPLEMENTATION_REPORT.md#desktop-acceptance) and independent source review.

### RPL-002B-FIX TC01 handoff retest

The original Excel run stopped twice with `unexpected_input` after Alt+Tab and before the user saw movement or a selection. The corrected build requires a quiet handoff and distinguishes five intervention categories. Test Alt+Tab with the modifier held briefly and then released. Verify one approved click selects the expected blank cell, followed by explicit confirmation. Separately verify F10 remains effective during handoff and unexpected input still cancels an armed dispatch. See [the FIX report](review-artifacts/2026-12-12/RPL-002B-FIX_IMPLEMENTATION_REPORT.md).

### RPL-002B-FIX2 tagged movement and off-center counts

The external click fixture exercises nine distinct off-center client points and asserts nine button-downs, nine releases and zero F8 events. It prints the fixture display mode and verifies the exact cursor position before each click. The fixture covers the Windows adapter and controlled target, while the failing integrated Excel TC01 remains a separate retest. See [the FIX2 report](review-artifacts/2026-12-12/RPL-002B-FIX2_IMPLEMENTATION_REPORT.md).

### RPL-002B-FIX3 transport regression

Test native movement with a wide source seed and exact nine-click receiver counts. The core regression verifies that a truncated received tag remains a mismatch. The opt-in integrated Tauri test targets only an explicitly supplied disposable blank Excel workbook and uses the actual Replay page commands. Run it with the bundled frontend and the Cargo custom-protocol feature. See [FIX3 evidence](review-artifacts/2026-12-12/RPL-002B-FIX3_IMPLEMENTATION_REPORT.md).

### RPL-002B-FIX4 approval-path comparison

Exercise both mouse and keyboard activation through the bundled Replay UI, including an Alt+Tab handoff. A late approval-button release must restart the quiet handoff. Once dispatch is armed, a tagged release without its press must stop, even if Excel selected a cell. The debug-only bounded trace separates approval input from replay edges. See [FIX4 evidence and retest steps](review-artifacts/2026-12-12/RPL-002B-FIX4_IMPLEMENTATION_REPORT.md).

### UX-002 feedback regression

Verify explicit severity, safe failure text, diagnostics, known impact and available recovery. Browser coverage checks inline feedback, modal containment, focus return, Escape and the single OK control. See [the acceptance matrix](09_UI_UX_SPECIFICATION.md#ux-002-actionable-feedback) for screen-specific Windows checks.

## VIS-001 and release acceptance

Automated evidence covers source-frame fraction conversion and bounds, storage and package marker round trips and vector annotation over unchanged decoded PDF image pixels. Desktop coverage remains pending for the actual Editor marker at different preview sizes and DPI, and for the clean offline installer lifecycle. Run the two grouped cases in the dated release readiness report, using harmless synthetic content.

## RPL-003 and UX-003 acceptance

Use [the combined implementation report](review-artifacts/2026-12-17/RPL-003_UX-003_IMPLEMENTATION_REPORT.md) for Calculator qualification, direct Library export and the import confirmation checks.

## RPL-004 debug acceptance

Use the [combined report](review-artifacts/2026-12-17/RPL-004_UX-004_IMPLEMENTATION_REPORT.md) for the exact debug launch and tests for automatic or manually completed foreground handoff. Windows may deny either foreground request.
