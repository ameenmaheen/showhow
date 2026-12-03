# Software design

## Implemented foundation

The application builds a single `AppState` from a `PlatformInfo` trait implementation and a `SessionCoordinator`. Tauri manages that state for its process lifetime. The coordinator owns a private snapshot and returns a copy. The revision is zero at startup and remains zero throughout this milestone. There is no session mutation route.

The Windows module identifies the compiled Windows target and reports unimplemented capabilities. The fallback identifies the actual compiled OS and reports native feature capabilities as unsupported. The adapter owns no native handles. The app returns naturally through Tauri's window lifecycle. Startup failure reports a stable application error and a diagnostic to stderr.

React renders its Home feature in the app shell. `useFoundation` queries the three typed calls in `src/lib/ipc.ts` and owns loading, ready and error states. Retry repeats the same read-only queries. The view derives labels from Rust responses. It offers no feature execution controls.

[Domain models](diagrams/class/domain-models.mmd) · [Backend services](diagrams/class/backend-services.mmd) · [Platform interface](diagrams/class/platform-interfaces.mmd) · [Startup](diagrams/sequence/application-startup.mmd) · [Foundation IPC](diagrams/sequence/foundation-ipc.mmd)

## Approved design and deferred behavior

The coordinator will arbitrate recording and replay so only one can be active. Add concrete enums and legal transitions with feature specifications. Use structured errors with stable codes and safe IPC messages, and use deterministic templates to create editable descriptions from validated actions.

Use bounded queues between native callbacks and workers. Callbacks admit allowlisted signals and return promptly. Define a fail-safe overflow policy before enabling a listener. On cancellation or error, stop admission and processing, release native resources, join workers and publish the authoritative snapshot. Emergency stop must trigger cooperative cancellation without relying on UI event delivery. Repeated listener cleanup, multi-monitor and DPI handling, the Windows foreground race, and the earlier unexplained click require tests.

Use local, versioned workflow files. Generate PDF and portable archives from reviewed data. Validate archive paths, limits, wire schema and action types before any imported content reaches workflow services. Test full selected-region redaction and offline packaging in feature milestones.

[Session state](diagrams/state/session-state.mmd) · [Recording flow](diagrams/sequence/recording-flow.mmd) · [Recording states](diagrams/state/recording-state.mmd) · [Replay flow](diagrams/sequence/replay-flow.mmd) · [Replay states](diagrams/state/replay-state.mmd) · [Export flow](diagrams/sequence/export-flow.mmd)
