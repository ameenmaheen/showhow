# Production progress

## FND-001 production foundation

- FND-001 is **complete**. Windows 11 desktop acceptance and independent static source review both passed. REC-001 has not started.
- The application launched and closed normally. No `showhow-app` process remained, and the terminal reported `ShowHow exit code: 0`.
- Added the root Cargo workspace, three library crates, minimal local Tauri IPC and React Home. The Rust coordinator reports Idle and the capabilities describe current availability.
- Eight Rust tests passed, with two core tests also passing independently. The workspace metadata check, formatting, Clippy, TypeScript/Vite and offline unbundled Tauri build passed.
- The 27 approved ADRs and 15 Mermaid sources are recorded. SVG rendering and renderer-backed syntax checks await a local Mermaid renderer.
- The Day 1 spike and evidence were preserved. See the [implementation report](reports/FND-001_IMPLEMENTATION_REPORT.md) for commands, acceptance checks and remaining risks.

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
