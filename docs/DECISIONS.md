# Feasibility decisions

## Windows spike closure

| Decision | Rationale | Status |
|---|---|---|
| Select Tauri 2, Rust, React, and TypeScript for ShowHow. | The Windows core passed at prototype level, including the three final interactive retests. | Selected. Product implementation awaits finalized architecture and implementation instructions. |
| Use the complete user-selected region for production redaction. | The synthetic locator passed pixel verification, but a thin colored marker boundary remained outside its rectangle. | Production requirement. |
| Retain the foreground-to-injection timing race as a production safety concern. | The fixture passed F10 with one tagged click and zero F8 events. Foreground can still change between verification and desktop input delivery. | Open for production. The earlier extra-click cause remains unresolved. |
| Retain `spike/` as technical reference and defer Windows installer packaging and Linux X11 validation. | The source records the tested fixtures. Packaging, offline install and X11 still need development milestone validation. | Spike closed. Milestones deferred. |

## Decisions before the final retests

| Decision | Rationale | Status |
|---|---|---|
| Recommend a conditional GO for Windows core development. | The controlled Windows results demonstrate the core paths. Off-target F8, exact F10 delivery, live redaction export and production replay safeguards still require acceptance evidence. | Awaiting user approval before development. |
| Allow a maximum difference of two per RGB channel for locating the synthetic marker. | The saved Windows capture confirms the variation. Keep full opacity, a single solid rectangle and the existing region and size limits. Keep exact decoded-pixel verification for redaction. | Implemented and tested. Revised live export acceptance pending. |
| Treat the external F10 extra click and the foreground-to-injection interval as replay safety evidence. | F10 blocked F8 but the receiver counted two clicks. The new input tag aids diagnosis. Foreground verification and OS delivery can race. | Extra-click cause unresolved. Production safety concern open. |
| Defer Windows installer verification and Linux X11 validation to development milestones. | NSIS staging and offline install remain pending. An X11 desktop was never tested. | Deferred, with primary Windows and secondary Linux X11 priorities retained. |

## Established project and spike decisions

- ShowHow is free and offline-first, with no mandatory AI or server. The portable workflow extension is `.showhow`. Approval-controlled workflow replay, screenshot guides and PDF export retain the requirements in the product requirements and architecture documents.
- Tauri 2, Rust, React, TypeScript and Vite were accepted conditionally on feasibility. Windows is primary and Linux X11 secondary. The 20-day development plan and three-day buffer remain in effect. The project license and submission date remain open.
- Keep toolchain, dependency and Tauri IPC probes separate, use offline project caches and lockfiles, and use NSIS with the offline WebView2 installer for the packaging milestone. Distinguish automated and interactive evidence. The spike fixtures limit recording to allowed actions and replay to a dedicated test receiver.

## Earlier Windows follow-up

| Date | Decision | Rationale | Status |
|---|---|---|---|
| 2026-11-29 | Use a dedicated, static ShowHow capture window and retain a pre-validation diagnostic image. | Compare actual pixels, DPI and bounds against the fixture with the same redaction acceptance criteria. | Implemented. Live retest pending. |
| 2026-11-29 | Trace recorder state and target matches in the console for the existing allowlist. | Distinguish an active-state click from an action admitted while paused or off target. Workflow actions remain unchanged. | Implemented. Interactive attribution pending. |
| 2026-11-29 | Verify replay with the receiving process's counters and report individual guard failures. | Enigo return values and the previous combined guard error cannot establish actual delivery or a geometry-specific stop. | Implemented. Desktop evidence pending. |
| 2026-11-29 | Keep the feasibility gate open. | The latest evidence leaves the live capture, recording isolation and external replay checks unresolved. | Full development pending user review. |
