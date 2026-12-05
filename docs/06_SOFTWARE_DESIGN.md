# Software design

## Application shell

Tauri manages `AppState` with platform metadata and the Windows recording service. The service owns the single mutable coordinator. Home reads static metadata and capabilities through `useFoundation`. Home, the sidebar and Recording consume the same revision-checked application-level session reader. Periodic queries recover from missed events. Failed or overdue reads display unavailable session status.

[Domain models](diagrams/class/domain-models.mmd) · [Backend services](diagrams/class/backend-services.mmd) · [Platform interface](diagrams/class/platform-interfaces.mmd) · [Startup](diagrams/sequence/application-startup.mmd) · [Foundation IPC](diagrams/sequence/foundation-ipc.mmd)

## Implemented recording design

The production Windows app delegates to one `RecordingService`. A coordinator mutex protects the latest snapshot and draft. The worker serializes lifecycle controls and native input without holding that lock during platform calls. The catalog issues generation-scoped target tokens, and the Windows adapter resolves and checks window and process identity before setup. The input adapter tests foreground and client hit at callback time, using the selected window root and client-relative coordinates.

A worker owns its Win32 hook handles, destruction watcher and named mutex lease. Starting precedes setup, and Recording begins only after hooks report readiness. Stop, terminal failure and app cancellation close input admission and run teardown. Stopping holds the reservation until hook teardown and mutex release succeed. A cleanup error marks the draft incomplete and keeps the session reserved while retries run. App shutdown signals cancellation and joins the worker.

The native batch holds up to 64 actions. At 1,000 actions or 15 minutes, the session stops with an incomplete draft. An eight-entry command channel is separate from native actions, and native controls occupy their own slot with F9 priority. Shutdown uses a separate flag. The worker drains the current batch in order before applying its native control. The adapter disarms later input in that batch and rejects old hook timestamps when rearming. React uses session notifications to refresh snapshots, with periodic reads as fallback.

## REC-001-FIX lifecycle corrections

Reservation clears the previous attempt error and preserves the draft. Replacing a nonempty draft requires approval bound to the Idle revision. A new draft becomes authoritative only after the desktop lease, identity, hooks and status indicator are ready. Startup errors are published on the snapshot without writing into the previous draft.

The owner thread creates and destroys a native indicator with no WebView. Its pointer rectangle is excluded from admission. Win32 capture exclusion is requested as best effort. A later capture feature must verify isolation before relying on it. Active target validation uses a retained process handle with a verified creation timestamp. The callback still uses inexpensive foreground and target checks.

Each worker iteration checks target liveness, pumps input, preserves the first detected fault, then revalidates before honoring shutdown or stop. Stop drains the observed batch through the worker boundary. An intentional stop with no detected fault completes after teardown and mutex release. Cleanup retries preserve the earlier termination cause. Unexpected listener unwinds enter teardown with native owners still in scope. UI controls have a two-second deadline.

## Approved design and deferred behavior

Future replay will use the same reservation boundary. REC-001 uses closed recording actions, structured errors and deterministic instructions. Screenshot capture, image review, storage and replay retain their own future acceptance criteria.

Use bounded queues between native callbacks and workers. Callbacks admit allowlisted signals and return promptly. Define a fail-safe overflow policy before enabling a listener. On cancellation or error, stop admission and processing, release native resources, join workers and publish the authoritative snapshot. Emergency stop must trigger cooperative cancellation without relying on UI event delivery. Repeated listener cleanup, multi-monitor and DPI handling, the Windows foreground race, and the earlier unexplained click require tests.

Use local, versioned workflow files. Generate PDF and portable archives from reviewed data. Validate archive paths, limits, wire schema and action types before any imported content reaches workflow services. Test full selected-region redaction and offline packaging in feature milestones.

[Session state](diagrams/state/session-state.mmd) · [Recording flow](diagrams/sequence/recording-flow.mmd) · [Recording states](diagrams/state/recording-state.mmd) · [Replay flow](diagrams/sequence/replay-flow.mmd) · [Replay states](diagrams/state/replay-state.mmd) · [Export flow](diagrams/sequence/export-flow.mmd)
