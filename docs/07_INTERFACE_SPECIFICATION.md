# Interface specification

[ShowHow documentation home](../README.md)

## Implemented commands

UX-001 adds `delete_workflow` for the trusted local main WebView. It requires an explicit confirmation flag, a validated library workflow ID, stored revision and current coordinator revision. Paths and export destinations are absent from the request. The backend rejects conflicting operations and stale versions.

Foundation commands take no arguments. Recording requests are listed below. Rust DTO fields use snake_case and Serde writes camelCase on the wire. The local `main` WebView has the foundation and recording command grants plus event listen and unlisten. Remote origins have no capability entry. Startup restricts navigation to the bundled origin and denies new WebView windows. Bundled assets and the Tauri IPC transport are allowlisted by the CSP.

| Command | Response |
| --- | --- |
| `get_app_info` | `name`, Cargo `version`, Rust target OS `platform`, Rust target CPU `architecture` |
| `get_platform_capabilities` | `recording`, `replay`, `screenshotCapture`, `redaction`, `pdfExport`, `workflowImport` |
| `get_session_state` | Current state and process-monotonic revision. Active snapshots include `sessionId`. Nonzero counts include `actionCount`. |

Status values are `available` for implemented and usable, `notImplemented` for absent product behavior, `unsupported` for incompatible targets, and `unavailable` for an implemented capability temporarily blocked by its environment. The snapshot reads are infallible after state construction. The UI handles transport rejections with a safe retry message. Application errors use `{ code, message }`. The current `startup_failed` failure is reported outside IPC.

## Implemented recording commands

| Command | Request and response |
| --- | --- |
| `discover_recording_targets` | No arguments. Returns up to 128 `{ id, displayName }` entries. Refresh replaces earlier target tokens. |
| `start_recording` | `{ targetId, revision, replaceDraft, screenshots }` at Idle. A nonempty draft requires explicit `replaceDraft: true` at its current Idle revision. The boolean screenshots is explicit for each session and defaults off in React. Returns Starting. Setup failure populates snapshot `error` and preserves the previous draft. |
| `pause_recording`, `resume_recording`, `stop_recording` | `{ command: { sessionId, revision } }`. Returns the resulting authoritative snapshot. Stop can return Stopping while cleanup runs. |
| `get_recording_draft` | No arguments. Returns an atomic `{ snapshot, draft, requiresReplacement }`; the draft is nullable and bounded to 1,000 recorded actions. Completed drafts include an editable workflow with up to 1,000 steps. Screenshot metadata can be pending, captured, skipped or failed. |
| `edit_workflow` | `{ command: { sessionId, contentRevision, edit } }`. Idle only. Returns the same atomic shape as `get_recording_draft`. Closed edits are `setDetails`, `setInstruction`, `addManual`, `move` (up/down), `delete` and `removeScreenshot`. Step mutations identify the stable `stepId`. |
| `get_screenshot_preview` | `{ sessionId, imageId }`. Returns at most 512 KiB of binary PNG for an image in the current draft. Invalid, removed and foreign identifiers return `preview_unavailable`. |

The coordinator advances lifecycle revision on every transition across all sessions in a process. Capture updates advance `contentRevision` without invalidating control commands. Workflow edits advance both revisions while Idle to invalidate stale edits and replacement offers. A recorded step source includes its original sequence and action. A manual source contains only its kind. Image removal leaves `removed` status and revokes lookup, even if the opaque ID is known. Snapshots never include pixel bytes. Preview fetches can use local blob image URLs in the main WebView. Action counts only increase within a Recording revision. A draft includes its session ID, ordered actions, and a nullable outcome. An incomplete outcome carries an error. Commands reject stale session IDs and revisions. A control that is not acknowledged within two seconds reports `control_timeout`. Query current state after a timeout. A snapshot can carry an `error` until a new reservation. Its first terminal error survives cleanup retries.

Implemented notifications target the local main WebView. `showhow:session-changed` and `showhow:recording-progress` carry a snapshot. `showhow:operation-failed` carries `{ snapshot, error }`. The frontend refreshes snapshots on session notifications and uses periodic queries to recover from missed notifications. It compares revisions and action counts before accepting a response.

FIX3 adds bounded camelCase capture failure reasons for target identity, foreground, outer window, DWM frame, client, monitor and DPI validation, geometry change, indicator isolation, XCap target and bounds, and captured frame dimensions. The review UI displays the reason code alongside a short message. No diagnostic contains window handles, titles, coordinates, process details, captured pixels, or native error strings.

## Implemented replay commands

The `get_replay_status` error remains an application error with a stable code. Delivery diagnostics distinguish rejected submission, partial submission, hook deadline, receiver deadline, and unexpected receiver events. The response contains no native tag values or raw input.

RPL-001 implements `prepare_replay`, `approve_replay`, `approve_replay_step`, `get_replay_status`, `pause_replay`, `resume_replay`, and `cancel_replay`. Preparation accepts the current draft and content revision and the single controlled receiver selector. Plan approval consumes a server-owned plan ID. Step approval uses the current plan ID, step ID and version. The bounded asynchronous worker publishes `showhow:replay-progress` to the main WebView, and polling the status command recovers missed notifications. The worker and backend enforce all checks.

## Planned command contracts

The names and payload outlines below describe future work. IDs are opaque, paths are mediated by approved storage or dialog flows, and commands that mutate state will validate input and recheck lifecycle and policy in Rust.

| Planned commands | Contract outline |
| --- | --- |
| `redact_screenshot` | Validate workflow revision, screenshot ID and image-space rectangles; cover the full selected regions |

## Planned events

Events are notifications. Consumers use authoritative backend snapshots for recovery and initialization. Session events carry `sessionId` and monotonically increasing `revision` within that session. Ignore stale revisions and updates for inactive session IDs. Standalone operations and capability updates use their own identities or revision domains.

| Event | Planned payload beyond its identity and revision |
| --- | --- |
| `showhow:step-recorded` | Step reference and safe summary |
| `showhow:replay-progress` | Step reference, status and progress |
| `showhow:export-progress` | Operation ID, phase and optional completion count |
| `showhow:capabilities-changed` | Capability snapshot and capability revision |

CAP-001 adds the current-draft preview command, and EDT-001 adds the revision-checked edit command. High-quality image bytes remain in Rust memory.


## RED-001 implemented IPC

The trusted local main webview invokes `redact_screenshot` with a `command` containing `sessionId`, `contentRevision`, `stepId`, `imageId`, `confirmed: true` and `selection`. Selection contains `viewport: { width, height }`, `start: { x, y }` and `end: { x, y }` in viewport-relative CSS pixels. Rust uses the current thumbnail dimensions to derive the contain rectangle and validates the draft, ownership and selection. Successful responses return the updated recording review snapshot and a new image ID. Preview requests must use that new ID. Structured errors cover invalid selections, stale or missing images, busy state and encoding failure. None of these errors publishes a partial edit.

## PDF-001 implemented IPC

The local main WebView invokes `export_pdf` with `request: { sessionId, contentRevision }`, `jobId` and a Tauri progress channel. There is no destination path field. A native Windows save dialog supplies the path and export revalidates the revision after the dialog returns. Progress is `{ stage: "render", completed, total }` or `{ stage: "save" }`. Success returns no filesystem path. Structured errors identify stale, active, incomplete or empty drafts, unsupported text, cancellation, rendering or destination failures, and an existing destination.

`cancel_pdf_export` takes `jobId`. It returns true if cancellation won the reservation to publish, otherwise false. The export promise reports the outcome. This channel and the existing session state have separate lifetimes. PDF export does not edit the workflow.

## PDF-001-FIX text batch

The existing `edit_workflow` command accepts `edit: { type: "saveText", title?, description?, instructions: [{ stepId, instruction }] }` along with `sessionId` and `contentRevision`. At least one field change is required. Duplicate or missing step IDs, invalid text, and stale or blocked revisions reject the full batch with no revision advance. A successful response returns the authoritative workflow review with one updated revision. The frontend keeps pending values until acknowledgement or explicit discard and guards the existing export IPC entry point.

## PST-001 implemented IPC

- get_persistence_status returns lifecycle revision, content revision, durable stored ID and revision when present, dirty, busy, canSave, and previousPixelsMayBeSensitive.
- list_workflows returns UUID, title, stored revision or a structured record error.
- save_workflow accepts request { revision, contentRevision, edit? } and returns persistence status. Optional edit must be a text batch. Rust applies the staged edit to the open draft after publication succeeds.
- load_workflow accepts request { id, revision, discard }. Rust requires explicit discard for a dirty draft and swaps only after validation.
- showhow:close-requested is targeted at the main WebView. resolve_window_close accepts revision and decision (close, discard or cancel) only following a native request.
- The existing saveText workflow edit accepts optional manualInstruction so Save Workflow can stage valid pending text and a new manual step together.
- request_confirmation_attention is restricted to the main window. It requests restore and focus or taskbar attention. Native-close attention requires a pending native close. Recording and Open prompts request focus only while Idle.
- Session snapshots include startupFailed on an attempt failure before the replacement draft activates. Completed workflow reviews retain the accepted actions even when the Idle live count resets.

These commands are local-only and accept no filesystem paths.

## PKG-001 local IPC

- export_workflow accepts revision, contentRevision and includeScreenshots plus a job ID and progress channel. The native Save dialog selects the path. The existing cancel_pdf_export job command also cancels package exports.
- import_workflow opens a native file picker and returns an opaque review ID, title, stepCount and screenshotCount for a validated candidate.
- discard_package_review drops only the matching review ID.
- apply_package_review accepts the matching ID, current runtime revision and explicit discard flag. A dirty draft requires Save or Discard through the existing modal. The result is an independent unsaved workflow.

These commands accept no renderer-supplied file paths or replay authority.

Library entries now expose nullable modifiedAtMs as milliseconds since Unix epoch from the saved record file. Unknown timestamps sort after known ones for both date orders. Save acknowledgements without a refreshed listing show no fabricated timestamp.

## RPL-002A target and outcome IPC

- `discover_replay_targets` returns qualified external window selectors and display names. A refresh invalidates previous selectors.
- `prepare_replay` accepts the controlled receiver or a current external selector. The window identity and profile remain backend-owned. Plan and step approval keep their existing revision semantics.
- `confirm_replay_outcome` accepts a plan ID, step ID and version in `confirmation`, plus the user's boolean `confirmed`. A false value stops the run as uncertain. This command never dispatches input.
- Replay status adds `external`, phase `awaitingOutcome`, an optional `confirmation`, and outcome values `submittedAndObserved`, `userConfirmed`, and `failedOrUncertain`. The existing progress event and periodic status reads carry the same fields.

## RPL-002B optional click metadata

The existing left-click point keeps physical client coordinates and dimensions and may include `qualification: { profile: "excelWorksheet", dpi: number, systemDpi: number }`. Replay preview uses the same step-approval and outcome-confirmation commands. Preview shows the client pixel for an executable click. Absence, an unfamiliar profile or incompatible runtime geometry produces a manual checkpoint. Imported metadata remains untrusted and cannot authorize input or bypass runtime checks. Existing records and packages remain readable. Older builds with strict readers may reject new qualified records or packages.

### Replay intervention diagnostics

First-fault input reasons are bounded codes: `unexpected_keyboard`, `unexpected_mouse_move`, `unexpected_mouse_button`, `unexpected_mouse_wheel` and `unexpected_synthetic_input`. If input or focus changed in the final pre-submission handoff check, `replay_handoff_unstable` means no input was submitted. No key code, input text, event coordinates or native metadata are exposed in these diagnostic codes.

### RPL-002B-FIX2 synthetic input diagnostics

A synthetic event with no active native expectation reports `unexpected_synthetic_input`. During an expected submission, zero tag reports `synthetic_tag_missing` and a different nonzero tag reports `synthetic_tag_mismatch`. A matching movement tag with a different pixel reports `synthetic_pointer_mismatch`. An invalid, out-of-order or duplicate edge reports `synthetic_edge_mismatch`. A different tag can reflect an unrelated injector or a corrupted tag. The diagnostic cannot distinguish those origins. No tag values, cursor coordinates or raw key codes are returned.

### RPL-002B-FIX3 synthetic failure stage

Synthetic intervention codes retain their existing identifiers. Their user-safe messages identify whether the first mismatch was observed before native submission, during pointer movement, before the click pair, during the click pair or during the keyboard pair. When an expected wide tag and a rejected received tag share only their low 32 bits, the diagnostic can report that fact. No tag values or event payloads are exposed.

### RPL-002B-FIX4 release observed without press

The backend reports `synthetic_click_down_unobserved` when the release carries the exact active click tag but arrives without the expected press. This is terminal, and the click may already have affected the target. The status grants no outcome confirmation and never retries.

### FIX5 replay compatibility diagnostics

An external click converted into a manual checkpoint can include `clickMismatch` on the preview step. If live revalidation stops an active click and a numeric mismatch can be measured, the stopped status carries the same detail. It contains a stable reason and the recorded and current client width, height, window DPI and system DPI. Unknown readings are displayed as unavailable. These fields are diagnostic and grant no replay authorization. FUT-001 tracks a separate future resize approval flow.

## RPL-003 and UX-003 contracts

- Replay status includes the backend target display name. Calculator records can carry the optional `windowsCalculator` profile. Older packages without a profile and unrecognized profiles remain importable, with incompatible clicks shown as manual. Manual review has an explicit selector and creates a plan without dispatchable operations.
- `export_pdf` accepts either the existing draft request or a saved request with `revision`, `id`, and `storedRevision`. `export_workflow` accepts the existing request with an optional `saved` object of that shape. The coordinator checks session and stored revisions after the native dialog. Destination remains dialog-owned.
- `import_workflow` reports a validating phase via the progress channel after the native picker returns. Candidate preview and revision-checked approval still precede publication.
