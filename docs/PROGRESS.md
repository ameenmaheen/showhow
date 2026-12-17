# Production progress

[ShowHow documentation home](../README.md)

## Milestone Definition of Done

- Record independent source review and desktop results separately from automation. After closure, verify that accepted main and annotated milestone tags match origin GitHub refs. Record the synchronization result.

## PKG-001 portable workflow packages — complete

- Implemented versioned .showhow import and export with optional screenshots on `feature/portable-workflow-packages`. Import validates a candidate in memory and requires review before replacing the draft. Independent source review passed. The user confirmed that all 10 Windows 11 desktop scenarios passed. The milestone closes under `milestone/pkg-001-portable-workflow-packages`. [Implementation report](review-artifacts/2026-12-07/PKG-001_IMPLEMENTATION_REPORT.md)

## PST-001 workflow persistence — complete

- Implemented the app-managed workflow library on `feature/workflow-persistence` from `milestone/pdf-001-pdf-export`. The library writes one current versioned record per workflow and restores it with fresh runtime identities. Independent review passed seven of eight persistence decisions and identified unsaved-work protection defects. PST-001-FIX uses authoritative dirty state for recording replacement, binds deferred discard to the acknowledged recording attempt, and clarifies the screenshot notice. Windows desktop Batch A passed. Batch B exposed recording and confirmation problems. PST-001-FIX2 adds a revision-bound modal, queues overlapping native close, preserves pending edits on failed save, and distinguishes startup from the final action count. The final independent source review passed. The user confirmed eight Windows 11 checks passed across FIX and FIX2. T07 accepts Continue/Cancel when closing a clean workflow. The milestone closes under `milestone/pst-001-workflow-persistence`. [Implementation report](review-artifacts/2026-12-06/PST-001_IMPLEMENTATION_REPORT.md) · [First correction](review-artifacts/2026-12-06/PST-001-FIX_IMPLEMENTATION_REPORT.md) · [Batch B correction](review-artifacts/2026-12-06/PST-001-FIX2_IMPLEMENTATION_REPORT.md)

## CAP-001 correction backlog

- Day 9 closed on 2026-12-07. The combined CAP-001 indicator capture correction passed independent source review. FIX2 Windows 11 desktop acceptance was TC01 (normal Notepad without overlap) and TC02 (normal Notepad with overlap) **FAIL**, TC03 (maximized) **PASS**. FIX3 passed all six user-confirmed Windows 11 desktop scenarios and five automated live decorated-window placements. The milestone is `milestone/cap-001-indicator-capture-fix`. Cancellation remains cooperative, secondary-monitor regions are masked, and broader multi-monitor and DPI validation remains open. RPL-001 is the next planned milestone. [FIX2 report](review-artifacts/2026-12-07/CAP-001-FIX2_IMPLEMENTATION_REPORT.md) · [FIX3 report](review-artifacts/2026-12-07/CAP-001-FIX3_IMPLEMENTATION_REPORT.md)

## Day 10 — RPL-001

- Implemented RPL-001 on `feature/workflow-replay` from `c8773f2`. RPL-D10 uses Win32 SendInput with exact submission counts and release-only partial cleanup. Replay supports a controlled receiver, one-use plan and step approval, desktop exclusion and native F10 and intervention monitoring. Independent source review and user desktop acceptance remain pending. [RPL-001 report](review-artifacts/2026-12-08/RPL-001_IMPLEMENTATION_REPORT.md)

- RPL-001-FIX adds active display-path validation and latches cancellation on display changes even when the receiver geometry is unchanged. Broader application replay remains outstanding. [FIX report](review-artifacts/2026-12-08/RPL-001-FIX_IMPLEMENTATION_REPORT.md)
- RPL-001-FIX2 reproduces TC01 in the actual Tauri WebView. Windows accepted both F8 events and the controlled receiver confirmed both tagged edges, but the native hook missed them with Tao's unused raw device events registered. Tauri now filters those device events on Windows. [FIX2 report](review-artifacts/2026-12-08/RPL-001-FIX2_IMPLEMENTATION_REPORT.md)

## UX-001 immediate next development priority

UX-001-FIX applies the light Windows workspace design and separates editor actions from Home and other views. Library Open navigates after Rust confirms a successful replacement. The library listing validates workflow records without generating every screenshot preview. Full image validation remains on Open. RPL-001 desktop acceptance remains paused.

FIX3 TC01A passed on the user desktop. TC01B failed because the user could not see a saved workflow. The remaining RPL-001 desktop acceptance is paused. UX-001 puts the library on its own page and shows the returned record as soon as Save Workflow succeeds. See the [UX-001 report](review-artifacts/2026-12-08/UX-001_IMPLEMENTATION_REPORT.md).

- Separate Home, Record, Editor, Library, Replay and Settings.
- Provide persistent navigation and a fixed operation toolbar with accessible major actions.
- Make the step list and selected-step editor independently scrollable.
- Navigate automatically to Editor after recording.
- Use modal errors and confirmations with window attention handling.
- Use a single OK button for informational error dialogs. Keep Continue/Cancel for decisions.
- Show a persistent dirty-state indication.
- Remove the redundant clean-workflow exit confirmation.
- Required: automatically show colored click indicators in screenshot previews and PDF exports. Keep indicators non-destructive, accurately mapped across DPI and resizing, toggleable, and compatible with permanent redaction.

## RPL-002 backlog

- High priority: offline OCR, Windows UI Automation, image matching, and adaptive replay.

## PDF-001 offline workflow export — complete

- The user confirmed all six original Windows 11 acceptance checks passed. Independent PDF inspection confirmed edited Unicode, pagination, redaction and screenshot removal. [PDF-001 implementation report](review-artifacts/2026-12-06/PDF-001_IMPLEMENTATION_REPORT.md)
- PDF-001-FIX adds atomic Save All, retains pending text during Home and Recording navigation, gates export on saving or discarding pending edits, and fixes an overwide wrapped line. Independent source review passed. The user confirmed all four corrected-build Windows 11 desktop checks passed. PDF-001 and PDF-001-FIX close together under `milestone/pdf-001-pdf-export`. [PDF-001-FIX implementation report](review-artifacts/2026-12-06/PDF-001-FIX_IMPLEMENTATION_REPORT.md)

## RED-001 permanent screenshot redaction

- RED-001 closed at `42fd45b`. GitHub `main` and the six annotated Day 1 through RED-001 milestone tags match their verified local refs. The PDF branch starts from that accepted commit.

- Implemented permanent opaque-black replacement of selected retained screenshot pixels and sanitized thumbnail regeneration. Independent source review passed. The user confirmed all six Windows 11 desktop acceptance checks passed. See the [RED-001 implementation report](review-artifacts/2026-12-06/RED-001_IMPLEMENTATION_REPORT.md).

## EDT-001 workflow editor

- Accepted on 2026-12-06. Independent source review passed. User Windows 11 acceptance passed T01–T06, including a 902 × 532 retained asset. Prior automated evidence was 49 workspace and 32 isolated core tests.
- Completed recordings become editable in-memory workflows. Rust checks draft revision and Idle state and keeps manual steps documentation-only. CAP-R02 now retains bounded higher-quality assets separately from thumbnails.
- See the [EDT-001 implementation report](review-artifacts/2026-12-06/EDT-001_IMPLEMENTATION_REPORT.md) for results and the Windows checklist.

## CAP-001 acceptance, 2026-12-06

- ChatGPT corrected-source review passed. The user confirmed Windows 11 desktop acceptance PASS (7/7): capture and association, pause/resume/cancellation, off-target isolation, rapid-action supersession, indicator overlap and target closure, disabled capture, and cleanup with exit code 0.
- Automated baseline was 42 workspace tests and 27 isolated core tests. The native check-to-call race and non-interruptible XCap calls remain.

## 2026-12-05 checkpoint (historical)

- ChatGPT independently verified that CAP-R01 is addressed in source. The original CAP-T01 desktop check passed. Corrected-build Windows 11 acceptance and CAP-001 milestone acceptance remain pending.
- Prior Codex verification passed 42 workspace tests, 27 isolated core tests, formatting, Clippy, workspace boundaries, TypeScript/Vite and the offline Tauri debug build.
- Resume with the corrected-build checklist in the [CAP-001-FIX report](review-artifacts/2026-12-05/CAP-001-FIX_IMPLEMENTATION_REPORT.md). Check preview association and isolation, indicator exclusion, pause/resume/stop, supersession, target loss and shutdown.
- CAP-R02 remains pending before production redaction and PDF export. Retain bounded higher-quality screenshot assets separately from the thumbnails.

## CAP-001-FIX authorization correction

- ChatGPT reviewed the original CAP-001 source and identified a mandatory final authorization check. The user passed CAP-T01 for live window capture, preview rendering and action association on that build.
- CAP-R01 now checks session authorization at the native call boundary. The seven new regressions passed, for 42 workspace tests and 27 isolated core tests. Corrected-source review passed. Targeted desktop checks remain pending.
- CAP-R02 remains deferred. Retain bounded higher-quality assets separately from thumbnails before production redaction and PDF export. [Correction report](review-artifacts/2026-12-05/CAP-001-FIX_IMPLEMENTATION_REPORT.md)

## CAP-001 screenshot capture

- Implemented on `feature/screenshot-capture` from the local REC-001 milestone. The original CAP-T01 desktop check passed. The later CAP-001 closure above records corrected-build desktop acceptance.
- Codex verification passed 35 workspace tests, 20 isolated core tests, formatting, Clippy, workspace boundaries, TypeScript/Vite and the offline Tauri debug build.
- Optional post-action capture uses a bounded worker and a guarded XCap Windows window. Preview bytes remain in memory and are fetched separately from snapshots. [CAP-001 implementation report](review-artifacts/2026-12-05/CAP-001_IMPLEMENTATION_REPORT.md)

## REC-001-FIX independent review corrections

- REC-001 is accepted. ChatGPT corrected-source review passed. The user passed all six REC-001-FIX Windows 11 checks. Prior Codex verification passed 25 workspace and 13 isolated core tests, formatting, Clippy, workspace boundaries and both frontend and desktop builds.
- Draft replacement is explicit and revision-bound. The native worker owns the status indicator and prioritizes known faults over successful completion. Home and Recording use one session reader. [Correction report](review-artifacts/2026-12-05/REC-001-FIX_IMPLEMENTATION_REPORT.md)

- Active-recording shutdown returned exit code 0. No process remained, and after relaunch a fresh Complete draft contained exactly one F8. The native indicator was visible and absent from the tested ordinary Windows screenshot. Unsaved drafts are memory-only. Persistent saving and an unsaved-work warning are required before release.

## REC-001 native recording

- Implementation complete on `feature/recording-engine`. Windows 11 desktop acceptance **PASS** (all 14 checks user-confirmed). Independent static review found targeted corrections, now tracked in REC-001-FIX.
- The Recording workspace supports target discovery, native recording controls, in-memory action review and recoverable status. Windows hooks and a named desktop mutex are owned by each recording worker.
- Future usability improvement: make target windows easier to distinguish while preserving privacy. Discovery currently shows executable names and window ordinals.
- See the [implementation report](review-artifacts/2026-12-03/REC-001_IMPLEMENTATION_REPORT.md) for test evidence, desktop acceptance and deferred risks.

## FND-001 production foundation

- FND-001 is **complete**. Windows 11 desktop acceptance and independent static source review both passed at milestone closure.
- The application launched and closed normally. No `showhow-app` process remained, and the terminal reported `ShowHow exit code: 0`.
- Added the root Cargo workspace, three library crates, minimal local Tauri IPC and React Home. The Rust coordinator reports Idle and the capabilities describe current availability.
- Eight Rust tests passed, with two core tests also passing independently. The workspace metadata check, formatting, Clippy, TypeScript/Vite and offline unbundled Tauri build passed.
- The 27 approved ADRs and 15 Mermaid sources are recorded. SVG rendering and renderer-backed syntax checks await a local Mermaid renderer.
- The Day 1 spike and evidence were preserved. See the [implementation report](review-artifacts/2026-12-03/FND-001_IMPLEMENTATION_REPORT.md) for commands, acceptance checks and remaining risks.

# Feasibility progress

## Windows spike closure

- Windows core technical feasibility passed at prototype level. The final interactive retests passed for live redaction and PDF preservation, off-target F8 exclusion with exactly one recorded F8, and F10 with one tagged click and zero F8 events.
- Selected Tauri 2, Rust, React, and TypeScript. Retained the source under `spike/` as technical reference. Product implementation awaits the finalized product architecture and implementation instructions.
- Production work must address full user-selected-region redaction and the foreground-to-injection timing race. The earlier second click did not recur and its cause remains unexplained. Windows installer packaging and Linux X11 validation are deferred development milestones.

## Evidence before the final retests

- User-confirmed live XCap capture, normal external replay at `0,0` to `1,1`, approval rejection, separate focus and geometry stops at `0,0`, stop on close through the focus guard, and cross-process mutual exclusion. Paused clicks and F8 and off-target clicks were rejected.
- Added a two-level per-channel RGB tolerance for the synthetic marker, full-opacity and solid-rectangle validation, and automated coverage of both colors found in the saved diagnostic. The PNG export still compares every decoded pixel with the exact expected value.
- Passed nine Rust tests, formatting and Clippy for both Rust manifests, and the TypeScript/Vite and Tauri debug build. Offline export of the saved live capture passed exact decoded-pixel verification. The debug app is under `src-tauri/target/closure` inside the spike.
- Investigated the F10 result of two clicks and zero F8 events. Added a receiver-side input tag and message time to help isolate the extra click in a controlled retest. Off-target F8, the revised live redaction export and exact F10 click delivery remain outstanding.
- Recorded a conditional Windows core GO recommendation for user review. Windows NSIS packaging and offline install, and Linux X11 validation, are deferred development milestones. Full development awaits approval.

## Earlier Windows spike work

- Verified Windows 11 x64 MSVC and Windows SDK linking. Populated offline npm and Cargo caches and retained lockfiles. The sandbox WebView launch failed with access denied before the interactive Windows IPC run passed.
- Built the isolated Tauri smoke app and Rust candidate probe. Earlier interactive evidence covered WebView IPC, clicks and F8, F6/F7/F9, JSON/PDF generation and semantic replay with F10, focus and geometry guards. One earlier recording contained ten clicks, two F8 events and no arbitrary typed text. NSIS downloads failed or timed out and installer verification remained pending.

- Recorded the latest user-reported Enigo execution, approval rejection, emergency stop, guard stop, failed screenshot validation and extra recording click.
- Added the capture-only WebView fixture, XCap diagnostics, recorder trace, receiver count checks and distinct replay guard errors. Added an interactive procedure with a PowerShell one-liner for recorder/replay exclusion.
- Seven candidate tests, both Rust formatting and Clippy checks, decoded-pixel verification, TypeScript/Vite build, and the Tauri debug build passed. PowerShell parsed the one-liner without errors. The feasibility report lists the commands and results.
- Windows desktop confirmation remains pending for live capture, recording isolation, target-observed counts, separate geometry protection and cross-process exclusion. No full product work started.

## RPL-001-FIX3

The actual Tauri regression exercised two synthetic F8 steps, editor save, library save and reopen. The original cancellation reason is unavailable. FIX3 retains the first cancellation cause and exposes library refresh failures. Physical recording, user-driven focus, and the save-after-F10 acceptance sequence remain pending. [FIX3 report](review-artifacts/2026-12-08/RPL-001-FIX3_IMPLEMENTATION_REPORT.md)

## UX-001-FIX2 · 2026-12-10

User-confirmed Windows acceptance: UX-001 and UX-001-FIX passed, including Library persistence after restart. UX-001-FIX2 adds persisted modification-date sorting and a single-OK confirmation for Save All Changes. RPL-001 remains unaccepted. [FIX2 report and remaining desktop checklist](review-artifacts/2026-12-10/UX-001-FIX2_IMPLEMENTATION_REPORT.md)

### 12 December 2026 desktop checkpoint

- User desktop acceptance: UX-001-FIX2 all PASS. Replay TC03, TC04, TC05A and TC06 PASS.
- TC05B FAIL on repeated tests. The first attempt timed out waiting for foreground (previous line 834). A later attempt passed the exact-count click assertion and timed out waiting for F10 (previous line 875). The final retest also failed. RPL-001 remains open.
- The updated receiver prompts the tester at each stage and checks hook-observed physical F10, the first cancellation reason, and exact receiver delivery counts. Corrected physical F10 desktop retest and independent review remain pending. See [the verification report](review-artifacts/2026-12-12/RPL-001-TC05B-UI-STATUS_IMPLEMENTATION_REPORT.md).

## RPL-001 and UX-001 closure ? 2026-12-12

- User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.
- User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.
- Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.
- Milestones: `milestone/rpl-001-controlled-replay` and `milestone/ux-001-workspace-redesign`. RPL-002 has not started.

## RPL-002A attended external replay

Implemented on feature/external-application-replay. The external profile is limited to an eligible Windows desktop Excel worksheet. It sends individually approved F8 input and waits for the user to confirm the effect. External clicks are manual. Real Excel acceptance remains a release gate. Controlled replay and its prior acceptance remain intact. [Implementation report](review-artifacts/2026-12-12/RPL-002A_IMPLEMENTATION_REPORT.md)

### RPL-002A corrected-build acceptance

Independent source review passed. The user confirmed Windows 11 TC01?TC08 passed, including normal controlled-receiver replay and physical F10 exact counts. The original TC07C run submitted F8 while the Find dialog was visible. Actual worksheet focus was unconfirmed. The Format Cells dialog retest passed with cancellation reason `geometry_change`. This evidence leaves Find-dialog behavior unqualified. External replay remains restricted to individually approved F8 in the qualified single-workbook Excel profile. The user confirms each effect. Hook observation cannot establish app receipt or the intended effect. Foreground verification and dispatch can race, and accepted Windows input cannot be recalled. External click injection remains deferred. [Implementation report](review-artifacts/2026-12-12/RPL-002A_IMPLEMENTATION_REPORT.md)

## RPL-002B qualified external left-click

Implemented on `feature/external-click-replay` from `05c7543`. External click approval is restricted to the existing Excel worksheet profile and compatible per-action metadata. Legacy and incompatible clicks remain manual. Source review and blank Excel desktop acceptance are pending. [Implementation report](review-artifacts/2026-12-12/RPL-002B_IMPLEMENTATION_REPORT.md)

### RPL-002B-FIX TC01

User reproduced two Excel Alt+Tab handoff stops with the original generic `unexpected_input` reason. The correction drains handoff input before dispatch, requires a quiet foreground interval and exposes the first bounded intervention category. Corrected Excel desktop acceptance remains pending. [FIX report](review-artifacts/2026-12-12/RPL-002B-FIX_IMPLEMENTATION_REPORT.md)

### RPL-002B-FIX2 synthetic input diagnostics

TC01 still failed in Excel on the prior corrected build with `unexpected_synthetic_input`. The native fixture exercised nine off-center clicks at 1920?1080 with 96 DPI and did not reproduce rounding. Preserve exact cursor and worksheet-hit checks. The next Excel retest uses separate tag, pointer and edge diagnostics. [FIX2 report](review-artifacts/2026-12-12/RPL-002B-FIX2_IMPLEMENTATION_REPORT.md)

### RPL-002B-FIX3 transport correction

The user reported `synthetic_tag_mismatch` in FIX2 Excel TC01. A production-shaped wide seed reproduced the mismatch at the exact pointer pixel in the native fixture. FIX3 constrains outgoing tags to the positive Windows transport range and retains exact comparison. Integrated desktop acceptance remains pending. [FIX3 report](review-artifacts/2026-12-12/RPL-002B-FIX3_IMPLEMENTATION_REPORT.md)

### RPL-002B-FIX4 approval-path investigation

The user reported three FIX3 keyboard approvals passed, mouse approval still failed, and F10 passed. Integrated probes reproduced an intermittent missing tagged press after Alt+Tab with both activation methods. The approval events were observed before submission. FIX4 identifies the unobserved press and reports that Excel may already have received the click. The source of the missing hook callback is still undetermined, and dispatch remains fail-closed. [FIX4 report](review-artifacts/2026-12-12/RPL-002B-FIX4_IMPLEMENTATION_REPORT.md)

### FIX5 geometry and DPI diagnostics

Show exact recorded and current client dimensions, window DPI and system DPI when replay has verified measurements. Explain why incompatible automatic clicks become manual or stop during live replay. FUT-001 tracks explicit resize consent, validated saved/imported dimensions and post-resize geometry and DPI revalidation. FIX5 leaves target window sizes unchanged.

### UX-002 actionable feedback

Added shared severity, diagnostic codes and recovery guidance across Home, Recording, Editor, Library, Redaction, PDF export, Replay and Settings. Critical failures use a single-OK notice. Recoverable conditions remain inline. Desktop verification remains pending. [UI and UX specification](09_UI_UX_SPECIFICATION.md)

## 2026-12-17 release preparation

VIS-001 adds presentation-only click markers to the Editor and PDF with optional asset metadata carried through storage and packages. The release candidate uses per-user NSIS and an offline WebView2 installation mode. See the dated release readiness report for verified results and remaining gates. Prior RPL-002B and UX-002 evidence remains in the dated milestone reports.

The Windows x64 per-user NSIS candidate was produced with the embedded offline WebView2 installer. Automated verification passed 124 workspace tests and 65 isolated core tests. Clean offline install, launch and uninstall, integrated desktop acceptance and release approval remain pending.

## Competition submission preparation

Feature development is frozen. Documentation and the local submission packet were prepared from the existing 0.1.0 installer and frozen source snapshot. A follow-up registry audit reports three RustSec findings in locked serde_json 1.0.154. See the [submission report](review-artifacts/2026-12-17/COMPETITION_SUBMISSION_REPORT.md). Candidate desktop acceptance and clean-machine offline install remain **NOT TESTED**.

## Calculator replay and workflow sharing candidate

RPL-003 adds a narrowly qualified Windows Calculator profile and manual review for unqualified applications. UX-003 adds dedicated sharing navigation and saved-revision exports. See the [combined review and acceptance report](review-artifacts/2026-12-17/RPL-003_UX-003_IMPLEMENTATION_REPORT.md). The earlier competition candidate and security findings remain recorded separately.

## serde_json security update

The 0.1.0 Calculator replay and workflow sharing candidate now pins serde_json 1.0.157. See the [security report, dependency re-audit and rebuilt artifacts](review-artifacts/2026-12-17/SERDE_JSON_SECURITY_UPDATE.md). Earlier candidate scans and checksums remain historical.

## RPL-004 and UX-004 debug verification

The [debug review report](review-artifacts/2026-12-17/RPL-004_UX-004_IMPLEMENTATION_REPORT.md) tracks focus handoff and desktop checks. The security-patched release installer remains historical.

## ShowHow 0.1.0 final handoff

The user confirmed desktop acceptance of the RPL-004 and UX-004 source. The final Windows installer and local competition packet are tracked in the [distribution report](review-artifacts/2026-12-17/FINAL_DISTRIBUTION_REPORT.md). Clean-machine install, launch and uninstall are **NOT TESTED**. No feature changes or publication were made in this handoff.
