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

## Deferred product acceptance

Use harmless local windows and explicitly authorized sessions. Test repeated native listener setup and cleanup, mouse target and focus changes, cancellation and independent emergency stop, multiple monitors and DPI, complete selected-region redaction, offline install, integrated PDF and package interchange, invalid and oversized archives, unknown action rejection and absence of arbitrary typed text in persistent data. Track the Day 1 foreground race and unexplained additional click through replay hardening.
