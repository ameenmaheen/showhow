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

Windows 11 desktop acceptance **PASS**, user-confirmed for all 14 checks in the [REC-001 implementation report](reports/REC-001_IMPLEMENTATION_REPORT.md). Live recording, input filtering, stop and repeated start, cross-process exclusion, and closure during active recording all passed. The user confirmed normal process termination with no remaining ShowHow processes. This desktop evidence is separate from the prior automated verification. Independent static source review is pending.

## REC-001-FIX verification

Mock regression cases cover draft retention after startup failure, explicit revision-bound replacement, indicator startup rejection, pending stop versus target loss or batch fault, and cancellation during failed cleanup. Windows 11 acceptance **PASS**, user-confirmed across basic recording, draft protection, native indicator, synchronized session state, target loss, and cleanup/restart. Active close returned exit code 0 with no remaining process. The next Complete draft contained exactly one F8. The indicator was absent from the tested ordinary Windows screenshot. ChatGPT corrected-source review **PASS**. The separate prior Codex results recorded 25 workspace and 13 isolated core tests passing. The original 14 user-confirmed results apply to the pre-fix REC-001 build. See the [REC-001-FIX report](reports/REC-001-FIX_IMPLEMENTATION_REPORT.md) for actual commands and the desktop checklist.

## Deferred product acceptance

Use harmless local windows and explicitly authorized sessions. Test repeated native listener setup and cleanup, mouse target and focus changes, cancellation and independent emergency stop, multiple monitors and DPI, complete selected-region redaction, offline install, integrated PDF and package interchange, invalid and oversized archives, unknown action rejection and absence of arbitrary typed text in persistent data. Track the Day 1 foreground race and unexplained additional click through replay hardening.
