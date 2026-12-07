# Test specification

## Foundation acceptance

| ID | Verification | Expected result |
| --- | --- | --- |
| FND-T01 | Isolated core tests | Coordinator is Idle at revision zero; caller mutation of a snapshot cannot alter authoritative state |
| FND-T02 | Adapter unit tests | Windows declares six unimplemented features; fallback declares native features unsupported |
| FND-T03 | App serialization tests | All response names and status values match the TypeScript contract |
| FND-T04 | Cargo metadata and boundary check | Four production members; no reverse or extra internal dependency; spike excluded |
| FND-T05 | Formatting, Clippy, TypeScript/Vite and unbundled debug build | Commands succeed with locked dependencies |
| FND-T06 | Interactive Windows 11 | Distinct ShowHow Home, correct Rust metadata, Idle, six status labels, no recording or replay, normal exit |

See the [implementation report](reports/FND-001_IMPLEMENTATION_REPORT.md) for actual results and exact launch commands. The Day 1 fixture evidence remains in the [feasibility report](FEASIBILITY_REPORT.md).

### FND-T06 result

**PASS (user-confirmed Windows 11 desktop acceptance).** ShowHow launched and closed normally. No `showhow-app` process remained. The terminal reported `ShowHow exit code: 0`. Independent static source review **PASS**. The review found no blocking source defects. Windows build and automated test results are from prior Codex verification. Mermaid renderer-backed validation and SVG generation remain deferred.

## REC-001 verification

Automated coverage includes session transitions, duplicate and stale commands, target validation and loss, filtering, ordering, overflow, exclusion, failed teardown, repeated starts, error serialization, typed IPC and workspace boundaries. Windows adapter tests exercise key classification, wheel payload conversion and wrap-safe admission timestamps without starting desktop hooks.

Windows 11 desktop acceptance **PASS**, user-confirmed for all 14 checks in the [REC-001 implementation report](reports/REC-001_IMPLEMENTATION_REPORT.md). Live recording, input filtering, stop and repeated start, cross-process exclusion, and closure during active recording all passed. The user confirmed normal process termination with no remaining ShowHow processes. This desktop evidence is separate from the prior automated verification. The original review was conditional. Corrected-source review passed as recorded below.

## REC-001-FIX verification

Mock regression cases cover draft retention after startup failure, explicit revision-bound replacement, indicator startup rejection, pending stop versus target loss or batch fault, and cancellation during failed cleanup. Windows 11 acceptance **PASS**, user-confirmed across basic recording, draft protection, native indicator, synchronized session state, target loss, and cleanup/restart. Active close returned exit code 0 with no remaining process. The next Complete draft contained exactly one F8. The indicator was absent from the tested ordinary Windows screenshot. ChatGPT corrected-source review **PASS**. The separate prior Codex results recorded 25 workspace and 13 isolated core tests passing. The original 14 user-confirmed results apply to the pre-fix REC-001 build. See the [REC-001-FIX report](reports/REC-001-FIX_IMPLEMENTATION_REPORT.md) for actual commands and the desktop checklist.

## CAP-001 verification

Automated tests cover authorized accepted-action scheduling, disabled and rejected input, pending cancellation, stale sequence and draft results, failures, queue and byte limits, current-draft preview lookup, metadata wire encoding and Windows geometry predicates. The user passed CAP-T01 on the original build, observing live WGC captures, preview rendering and correct action association. The user later confirmed seven corrected-build desktop checks passed, as recorded in the [CAP-001-FIX report](reports/CAP-001-FIX_IMPLEMENTATION_REPORT.md). See the [CAP-001 report](reports/CAP-001_IMPLEMENTATION_REPORT.md) for commands and the fixture.

## CAP-001-FIX verification

Seven gated tests cover target-loss cancellation, pause and resume, stop, supersession, expiry, shutdown before teardown and stale in-flight completion. They simulate native preparation and count mock native starts. Corrected-source review passed. User Windows 11 acceptance passed all seven checks on 2026-12-06, with exit code 0 after shutdown. The automated baseline remains 42 workspace tests and 27 isolated core tests. [CAP-001-FIX implementation report](reports/CAP-001-FIX_IMPLEMENTATION_REPORT.md)

## EDT-001 verification

Automated cases cover completed recording conversion, title and instruction edits, stable identities across moves and deletions, manual-step action separation, active-state and stale-revision rejection, invalid edit atomicity, thumbnail revocation, image size and combined memory limits. Windows desktop acceptance is pending. See the [EDT-001 implementation report](reports/EDT-001_IMPLEMENTATION_REPORT.md).

## Deferred product acceptance

Use harmless local windows and explicitly authorized sessions. Test repeated native listener setup and cleanup, mouse target and focus changes, cancellation and independent emergency stop, multiple monitors and DPI, complete selected-region redaction, offline install, integrated PDF and package interchange, invalid and oversized archives, unknown action rejection and absence of arbitrary typed text in persistent data. Track the Day 1 foreground race and unexplained additional click through replay hardening.


## RED-001 verification and acceptance

Automated coverage includes exact retained RGBA pixels inside and outside the rectangle, PNG decoding including alpha and boundaries, downscaled previews, reverse dragging and letterbox mapping, edge rounding, repeated overlap, removed images, stale revisions, Idle enforcement and encoding failure atomicity. Independent source review passed. The user confirmed six of six Windows 11 desktop acceptance checks passed. Follow the exact synthetic-target procedure in the [RED-001 implementation report](reports/RED-001_IMPLEMENTATION_REPORT.md).

## PDF-001 verification and acceptance

Automated tests reopen encoded documents, verify A4 pagination, order and edited Unicode text, and compare decoded lossless PDF image samples with the sanitized source, including a retained 902 × 532 image. Tests cover long text, manual steps, removed images, revision conflicts, active-session rejection, renderer cancellation, destination errors and overwrite protection. The original Windows 11 Save As and end-to-end workflow-to-PDF checks passed as part of the user-confirmed acceptance. See the [PDF-001 implementation report](reports/PDF-001_IMPLEMENTATION_REPORT.md) for commands and a controlled fixture.

## PDF-001-FIX verification

The original PDF-001 desktop checks passed 6/6. Independent PDF inspection confirmed edited Unicode, pagination, redaction and screenshot removal. Corrected-build checks cover a first-click batch save, invalid batch retaining every typed field, retry, Home and Recording round-trip, explicit discard, the export gate and the exact long-word wrap fixture. See the [targeted procedure](reports/PDF-001-FIX_IMPLEMENTATION_REPORT.md). Independent source review passed. The user confirmed all four corrected-build Windows 11 desktop checks passed.

## PST-001 verification

Regression tests exercise lossless round-trip, stored and runtime identities, redaction and removal, validation limits, corrupt and unsupported records, competing writers, staging recovery, Windows sharing violations and junction rejection, failed load safety and persistence reservations. Windows desktop checks cover the local library, save of pending text, Open and recording replacement, Alt+F4, and sensitive-pixel warnings. The correction adds regressions for recording replacement after deleting the final step and a failed or cancelled startup followed by editing another workflow. Follow the [PST-001 implementation report](reports/PST-001_IMPLEMENTATION_REPORT.md) and [targeted correction checks](reports/PST-001-FIX_IMPLEMENTATION_REPORT.md). PST-001-FIX2 adds test coverage of confirmation decisions, stale approval, one queued native close, publication failure with pending edits, startup cancellation, first accepted action, and native browser dialog focus and backdrop behavior. [Batch B retest](reports/PST-001-FIX2_IMPLEMENTATION_REPORT.md)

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

Test both export modes, exact sanitized RGBA round-trip, exclusion of removed assets, bounded input, corrupt ZIP rejection, checksum and metadata mismatches, unsupported versions or actions, invalid references, cancelled review, stale revisions, dirty-work protection, and destination collisions. The import regression checks that no input adapter or recording lease activates. [Windows desktop procedure](reports/PKG-001_IMPLEMENTATION_REPORT.md)

Independent source review passed. The user confirmed all 10 Windows 11 desktop acceptance scenarios passed. The separate CAP-001 indicator overlap correction closed on 2026-12-07. CAP-001-FIX2 adds checks for independent and invalid indicator topology, normal and maximized geometry, changed client bounds and DPI, focus loss, and cancellation before the native call. An opt-in live WGC test verifies underlying target pixels with an overlapping indicator and test popup display affinity disabled. [FIX2 historical procedure](reports/CAP-001-FIX2_IMPLEMENTATION_REPORT.md)

FIX2 user desktop results were TC01 normal without overlap **FAIL**, TC02 normal with overlap **FAIL**, and TC03 maximized **PASS**. FIX3 independent source review **PASS**. The user confirmed all six Windows 11 desktop scenarios **PASS** on FIX3. Separately, the automated live WGC test passed all five decorated-window placements and verified opaque masking beyond the associated monitor. Broader multi-monitor and DPI validation remains open. [FIX3 verification and acceptance](reports/CAP-001-FIX3_IMPLEMENTATION_REPORT.md)
