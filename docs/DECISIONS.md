# Feasibility decisions

[ShowHow documentation home](../README.md)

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

## Approved production architecture

| ADR | Decision | Rationale | Consequences | Approval | FND-001 status |
| --- | --- | --- | --- | --- | --- |
| ADR-001 | Clean Architecture and Ports and Adapters | Keep business rules independent of desktop frameworks. | Define ports in core; place framework and OS integrations at the boundary. | Approved | Platform information port wired. |
| ADR-002 | Modular monolith application | Keep deployment and local operation simple. | Ship one desktop application with internal module boundaries. | Approved | Workspace composed into one app. |
| ADR-003 | Platform-independent Rust business core | Test state and policy without the desktop runtime. | Core contains domain types and services; keep OS handles out. | Approved | Idle coordinator and models implemented. |
| ADR-004 | Windows-first native platform adapters | Focus native validation on Windows 11. | Isolate Windows code; add other adapters only with separate acceptance. | Approved | Windows identification and capability reporting implemented. |
| ADR-005 | Event-driven recording and replay | Decouple asynchronous input and progress from the UI. | Workers use bounded messages and publish observations. | Approved | Planned. |
| ADR-006 | Backend-enforced safety and state management | IPC clients cannot be trusted to enforce policy. | Rust owns session and future approval checks. | Approved | Read-only session ownership implemented; feature policies planned. |
| ADR-007 | Shared React and TypeScript frontend | Keep one UI for supported platforms. | Adapt platform behavior via typed IPC responses. | Approved | Home shell implemented. |
| ADR-008 | Declarative workflows instead of arbitrary scripts | Restrict execution to auditable action kinds. | Version and validate actions and block unsupported operations. | Approved | Planned. |
| ADR-009 | Local filesystem storage without a database | Support offline use and portable workflows with fewer components. | Use local files and explicit versioned formats. | Approved | Planned. |
| ADR-010 | 10-day MVP target within the 20-day deadline | Protect time for Windows hardening and integration. | Treat Day 10 as an internal goal and Day 20 as the hard development deadline. | Approved | Plan recorded. |
| ADR-011 | Single repository with a Cargo workspace | Keep packages and dependency versions reviewable together. | Coordinate production Rust builds from the root. | Approved | Implemented. |
| ADR-012 | Three reusable Rust library crates and one Tauri application crate | Assign clear ownership to core, native adapters and infrastructure. | Keep composition in the application crate. | Approved | Crates established. |
| ADR-013 | One-way dependencies toward showhow-core | Prevent coupling domain rules to integration details. | Adapters depend on core; the app assembles them. | Approved | Implemented. |
| ADR-014 | Feature-based React frontend organization | Keep related views and view state close together. | Share IPC and wire types outside feature directories. | Approved | Home feature implemented. |
| ADR-015 | Separate runtime user data from repository source files | Keep captured material out of source control. | Store future application data in an OS-appropriate app data location. | Approved | No workflow storage in this milestone. |
| ADR-016 | Incremental vertical-slice implementation | Validate each usable path before adding scope. | Build and test end-to-end slices as features are authorized. | Approved | Foundation slice implemented. |
| ADR-017 | Preserve Day 1 spike outside the production workspace | Keep repeatable feasibility evidence separate. | Exclude its Rust manifests and preserve independent builds. | Approved | Implemented. |
| ADR-018 | Single authoritative session coordinator | Avoid conflicting lifecycle transitions. | Read session snapshots from one shared Rust owner. | Approved | Idle-only coordinator implemented. |
| ADR-019 | Rust enums for domain actions and session states | Make valid cases explicit and exhaustively matchable. | Introduce closed, versioned action variants as specifications are finalized. | Approved | Idle enum implemented; action enum planned. |
| ADR-020 | Manual constructor-based dependency injection using traits | Allow concrete adapters to be substituted in tests. | Construct and inject implementations in the app. | Approved | Platform port injected through AppState::new. |
| ADR-021 | Bounded event queues and nonblocking native callbacks | Limit memory growth and hook latency. | Define overload behavior and move blocking work to workers. | Approved | Planned. |
| ADR-022 | Independent cooperative cancellation and emergency stop | Preserve stop behavior even if the WebView stalls. | Workers observe cancellation; native emergency stop operates independently. | Approved | Planned. |
| ADR-023 | Structured error handling and graceful resource cleanup | Make failures actionable and release resources predictably. | Use stable error codes and cooperative teardown. | Approved | Startup error and normal Tauri lifecycle implemented; worker cleanup planned. |
| ADR-024 | Deterministic instruction generation without AI | Ensure reproducible offline instructions. | Use templates over validated actions and editable metadata. | Approved | Planned. |
| ADR-025 | Mock platform adapters for independent core testing | Verify business logic without real desktop input. | Use test doubles for ports where services require them. | Approved | Test platform injected in app DTO test; coordinator tests need no adapter. |
| ADR-026 | Documentation-as-Code using Markdown, Mermaid and Git | Review design alongside source. | Track editable Markdown and Mermaid sources. | Approved | Implemented. |
| ADR-027 | Documentation and diagram maintenance as part of Definition of Done | Keep implementation and integration contracts traceable. | Update affected docs and diagrams with each milestone. | Approved | Applied to FND-001. |

## REC-001 native listener implementation

The locked rdev 0.5.3 Windows listener installs process-global callback state, translates keypresses to names before application filtering, and enters GetMessageA without exposing hook handles or an unhook-and-join contract. Day 1 stopped by exiting its process. Keeping rdev or wrapping it in a child process would either retain this lifecycle constraint or add process supervision. REC-001 chooses worker-owned Win32 hooks behind the approved ports so filtering precedes domain event creation and the worker can explicitly close hooks before releasing the desktop session. The 27 architecture decisions remain in effect.

## REC-001-FIX review corrections

The recording worker owns a small Win32 status window with no WebView capabilities. Readiness is required before activating the draft. This keeps the indicator lifecycle on the hook owner thread and avoids focus-dependent UI status. Draft replacement uses the current Idle revision and an explicit approval bit. Startup errors remain on the session snapshot. The first known terminal fault takes priority over clean completion. These corrections preserve ADR-001 through ADR-027.

## CAP-001 implementation decisions

Use the pinned XCap 0.9.11 Windows Graphics Capture feature for window-only capture. Day 1 validated XCap using its GDI backend, which can fall back to a device-context blit. Production selects CreateForWindow and does not call the monitor API. Verify geometry, physical pixels, foreground and identity before and after. Reject indicator overlap independently of display affinity. Interactive acceptance of the WGC path is pending.

Use a 90 ms settle period, a 750 ms freshness cutoff, one capture worker, two waiting jobs and per-draft preview limits. New actions supersede pending requests. Session transitions invalidate pending results. A blocked XCap operation cannot hold the recording mutex or delay shutdown. Keep previews memory-only, allow explicit opt-in each session and validate preview IDs against the current draft. No ADR is replaced.

## CAP-001-FIX review decisions

CAP-R01 adds a read-only authorization port to the capture worker. The adapter checks after native preparation and immediately before invoking XCap. The check holds the coordinator mutex only while reading the current request state. It does not atomically cancel a concurrent native call, and stale results are still discarded. Queue and memory policies remain in force.

CAP-R02 is deferred. Production redaction and PDF export require bounded higher-quality screenshots retained separately from review thumbnails.

## EDT-001 implementation decisions

The recording coordinator remains the only draft authority. Clean completion derives ordered workflow steps with stable IDs. Recorded action data and editable instructions have separate fields. Manual steps carry no action. An Idle-only edit advances content and lifecycle revisions and invalidates stale replacement approval.

CAP-R02 retains a bounded RGBA8 asset separately from its PNG thumbnail. The combined draft budget includes both representations. Removing a screenshot or its step evicts both buffers and the preview ID in the same edit. Existing XCap authorization, isolation, expiry and cancellation remain. No ADR is replaced.


## RED-001 implementation decision

Apply permanent redaction by replacing every selected retained RGBA pixel with opaque black. An overlay leaves the underlying pixels available, and blur does not reliably remove sensitive information. Regenerate the thumbnail from the sanitized asset and rotate the image ID in one revision-checked edit. This removes access through the old ID and provides no undo. Previously delivered preview bytes cannot be recalled. The 27 approved ADRs remain in force.

## PDF-001 implementation decisions

Keep the approved printpdf stack and reuse Day 1's image XObject placement. A bounded read lease closes the race between exporting a reviewed revision and later redacting it. Flatten current pixels to a single lossless RGB image and omit erased assets and workflow actions to make the PDF a static guide. The native save dialog approves a path. A same-directory staging file and no-replacement publication keep existing files intact and prevent partial final PDFs.

Use printpdf 0.13.0 (MIT), unicode-normalization 0.1.26 ((MIT OR Apache-2.0) AND Unicode-3.0), the existing windows-sys 0.61.2 (MIT OR Apache-2.0) for the native dialog, and lopdf 0.47.0 (MIT) for PDF decode tests. The bundled Noto Sans Regular is SIL OFL 1.1 with its notice included. Existing dependency versions were retained.

## PDF-001-FIX save decision

Use one atomic, text-only edit on the current backend revision. Keep controlled pending values across in-app navigation and require an acknowledged save or explicit discard before export. This avoids exporting stale text while preserving the existing export lease, recording guards and redaction checks.

## PST-001 approved persistence decisions

| ID | Approved decision | Implementation |
| --- | --- | --- |
| PST-D01 | Application-managed workflow library | Tauri supplies the local app data workflows root. IPC uses an opaque UUID. |
| PST-D02 | Single versioned record per workflow | One schema-v1 JSON record holds ordered steps and Base64 lossless PNG assets. |
| PST-D03 | Dedicated persistence DTOs | Store durable IDs and revisions independently of runtime drafts and preview IDs. |
| PST-D04 | Revision-checked atomic replacement | Validate expected stored revision under a cross-process file lock. Flush a sibling stage before publishing. |
| PST-D05 | Coordinator-owned persistence reservations | Rust reserves Idle state and releases the reservation on success or failure. I/O runs off the lock. |
| PST-D06 | Save, Discard and Cancel protection | Guard Open, recording replacement and native close using frontend pending state plus backend dirty state. |
| PST-D07 | No autosave or historical revisions | Save is explicit and replaces the current record. A failed update can leave earlier pixels in the previously saved file. |
| PST-D08 | Separate persistence and portable package formats | Library JSON is private application storage. Portable .showhow packaging remains deferred. |

ADR-001 through ADR-027 remain in force.

## PKG-001 approved package decisions

Use a ZIP with Stored entries, a separate versioned manifest and optional lossless PNG files. Export snapshots the revision and current sanitized retained assets, and reuses the staged no-overwrite publication path. A validated in-memory candidate requires confirmation and unsaved-work protection before opening as a new unsaved workflow. Import grants no replay authorization. ADR-001 through ADR-027 and PST-D08 remain in force.

## RPL-001 approved requirements

ADR-001 through ADR-027 remain in force. RPL-D01 through RPL-D08 were approved for RPL-001. The table summarizes the replay decisions from the implementation brief.

| Decision | Requirement |
| --- | --- |
| RPL-D01 | Use platform-independent policy and a Windows-only controlled-receiver adapter. |
| RPL-D02 | Bind an immutable plan to the current workflow revision and selected runtime target. |
| RPL-D03 | Require one-use plan approval and individual approval for each executable step, regardless of workflow origin. |
| RPL-D04 | Allow left-click, F8, and manual checkpoints. Block right-click, scroll, and unsupported actions. |
| RPL-D05 | Use the shared lifecycle and exclusive desktop reservation. Require native F10 independent of the WebView. |
| RPL-D06 | Validate target, physical client geometry, foreground, DPI, hit-test, and held inputs at dispatch. Never scale coordinates or steal focus. |
| RPL-D07 | Attempt each action once. Treat partial or uncertain delivery as terminal, and permit only narrowly scoped partial-input cleanup. |
| RPL-D08 | Require controlled-receiver delivery evidence and preserve the residual focus race as an explicit limitation. Off-target delivery or unexplained extra input blocks acceptance. |
| RPL-D09 | Latch and stop on intervention during dispatch, target loss, desktop lock or suspend, and detected monitoring failure. Allow ordinary interaction during approvals, focus restoration, manual checkpoints, and pause. Match expected ShowHow input by native metadata and event order. Never suppress ordinary input or resume automatically. |

| RPL-D10 | Use direct Win32 SendInput through the existing windows-sys dependency for the controlled Windows receiver. Check the exact submission count and allow only release-only cleanup for a confirmed partial button or key pair. |

Enigo 0.6.1 collapses zero and partial Windows submissions into one error. Its drop cleanup cannot identify a partially submitted Click operation. RPL-D10 approves the direct Win32 adapter while keeping replay policy independent of Windows.

## RPL-002A approved decisions

| Decision | Scope |
| --- | --- |
| RPL2-D01 | Separate backend catalog for qualified external windows. Select a single standard-user desktop Excel worksheet through an opaque, generation-bound ID. |
| RPL2-D02 | Bind the plan to the workflow revision and backend-resolved window and profile. Re-resolve at approval and worker startup. |
| RPL2-D03 | External execution permits F8. Left-clicks become manual checkpoints. Right-click, scroll and invalid points remain blocked. |
| RPL2-D04 | Keep exact receipt verification for the controlled receiver. External hook observation establishes submission evidence. |
| RPL2-D05 | Require explicit user confirmation with a separate one-use token before advancing an observed external action. Uncertain outcomes stop the run. |
| RPL2-D06 | Preserve the desktop lease, native monitoring, display and geometry validation, foreground handoff, F10 and bounded cleanup. |
| RPL2-D07 | Show target, limits, outcomes and stop state in Replay and the shared toolbar. |
| RPL2-D08 | Qualify with a separate exact-count fixture and a single ordinary app. Keep click injection, OCR, UI Automation and adaptive replay deferred. |

ADR-001 through ADR-027 remain in force. RPL-D01 through RPL-D10 continue to govern the controlled-receiver path.

## RPL-002B implementation decision

Store optional Excel worksheet profile and DPI with the existing client-pixel point. Missing or incompatible qualification preserves the manual fallback. Treat portable metadata as data and recheck actual target, worksheet hit, geometry, DPI and input before native movement and click submission. Keep the controlled receiver and previously approved ADRs intact.

## VIS-001 presentation decision

Attach an optional verified source-frame click pixel to screenshot metadata. Draw the marker independently in the Editor and PDF to preserve retained pixels, exact redaction and replay payloads. Omit markers when bounds or mapping cannot be verified. This implementation adds no runtime dependency and retains support for historical images without markers.
