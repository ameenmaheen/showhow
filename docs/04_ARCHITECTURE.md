# Provisional architecture
React + TypeScript + Vite UI -> Tauri 2 commands/events -> Rust application core -> platform adapters (Windows, Linux X11). No separate server or Python sidecar. Tailwind is optional, not a gate.

Core modules: recorder, screenshot processing/redaction, workflow model/validation, storage/import/export, PDF renderer, replay executor, safety policy, platform adapter. Keep domain types independent of Tauri and OS APIs. Use bounded queues and cancellable worker threads for blocking capture; UI must remain responsive. State machine: Idle / Recording / Paused / Reviewing / AwaitingApproval / Replaying / Stopping / Error. Recording and replay are mutually exclusive.

Candidate crates (not pinned or tested): rdev or native hooks; xcap; enigo; image; printpdf; serde/serde_json; zip; optional uiautomation for Windows selectors. Use JSON/files first; SQLite only if justified. Verify maintenance, licenses and compatibility before selecting versions.

Workflow package (.showhow archive): manifest.json, actions.json, screenshots/, optional guide.pdf. Version schema; use an allowlisted tagged action enum and bounded fields. Include platform, display geometry, DPI, target window identity, step ID, description, screenshot reference and action-specific target. Risk supplied by sender is advisory only; enforce independent local policy. Reject unsafe archives, path traversal, oversized data and unknown actions. Do not auto-execute imported content.

For MVP, coordinate replay is limited to compatible geometry and validated target window; stop when target cannot be confirmed. No claim that matching a window alone guarantees a safe click. Sensitive/unknown steps need individual approval or manual completion. Do not store secrets; screenshots need explicit review/redaction. Secure deletion is not guaranteed by ordinary file removal.

Tauri permissions: minimize exposed commands, avoid arbitrary filesystem/shell access, use local assets, validate all IPC inputs and keep policy enforcement in Rust. Define native emergency stop independent of UI before shipping replay.
