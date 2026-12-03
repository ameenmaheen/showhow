# Interface specification

## Implemented commands

All commands take no arguments. Rust DTO fields use snake_case and Serde writes camelCase on the wire. The local `main` WebView has exactly the three custom command permissions. Remote origins have no capability entry. Startup restricts navigation to the bundled origin and denies new WebView windows. Bundled assets and the Tauri IPC transport are allowlisted by the CSP.

| Command | Response |
| --- | --- |
| `get_app_info` | `name`, Cargo `version`, Rust target OS `platform`, Rust target CPU `architecture` |
| `get_platform_capabilities` | `recording`, `replay`, `screenshotCapture`, `redaction`, `pdfExport`, `workflowImport` |
| `get_session_state` | `state: "idle"` and `revision: 0` from the coordinator |

Status values are `available` for implemented and usable, `notImplemented` for absent product behavior, `unsupported` for incompatible targets, and `unavailable` for an implemented capability temporarily blocked by its environment. The snapshot reads are infallible after state construction. The UI handles transport rejections with a safe retry message. Application errors use `{ code, message }`. The current `startup_failed` failure is reported outside IPC.

## Planned command contracts

The names and payload outlines below describe future work. IDs are opaque, paths are mediated by approved storage or dialog flows, and commands that mutate state will validate input and recheck lifecycle and policy in Rust.

| Planned commands | Contract outline |
| --- | --- |
| `discover_recording_targets` | Return candidate target IDs, safe display names and supported capture options |
| `start_recording`, `pause_recording`, `resume_recording`, `stop_recording` | Start with a validated target ID and explicit user action; subsequent operations require current session identity and revision; return authoritative snapshots |
| `get_workflow`, `edit_workflow`, `save_workflow`, `load_workflow` | Read, edit via bounded typed operations and expected revision, or persist and open via app-mediated references |
| `redact_screenshot` | Validate workflow revision, screenshot ID and image-space rectangles; cover the full selected regions |
| `export_pdf`, `export_workflow` | Use reviewed workflow revision and approved destination; return a cancellable operation reference |
| `import_workflow` | Validate an untrusted package from an approved source; return reviewable metadata and steps |
| `prepare_replay`, `approve_replay`, `approve_replay_step` | Preview validated actions and target; bind explicit session and individual approvals to their plan and revision |
| `pause_replay`, `resume_replay`, `cancel_replay` | Use current session identity and revision; resume only after revalidation; cancellation is cooperative |

## Planned events

Events are notifications. Consumers use authoritative backend snapshots for recovery and initialization. Session events carry `sessionId` and monotonically increasing `revision` within that session. Ignore stale revisions and updates for inactive session IDs. Standalone operations and capability updates use their own identities or revision domains.

| Event | Planned payload beyond its identity and revision |
| --- | --- |
| `showhow:session-changed` | Session snapshot |
| `showhow:step-recorded` | Step reference and safe summary |
| `showhow:recording-progress` | Accepted-step count and status |
| `showhow:replay-progress` | Step reference, status and progress |
| `showhow:operation-failed` | Operation or session ID and structured error |
| `showhow:export-progress` | Operation ID, phase and optional completion count |
| `showhow:capabilities-changed` | Capability snapshot and capability revision |

Foundation registers no future commands or events.
