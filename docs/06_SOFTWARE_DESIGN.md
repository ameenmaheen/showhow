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

## CAP-001 screenshot slice

A recording start explicitly opts in. Accepted rows enter Pending and are correlated with the original session, lifecycle revision and action sequence. A newer accepted action supersedes a pending result. One worker takes at most two queued requests and associates the latest eligible frame after a 90 ms settle period, expiring the request at 750 ms. These are post-action images. Resizing, moving, geometry or focus uncertainty, and overlap with the native indicator can cause a skip.

The Windows port uses XCap WGC and checks process identity, foreground, DWM window bounds, client geometry, monitor and DPI before and after capture. The worker passes a bounded raw frame to the image encoder port. The coordinator retains up to 24 images, at most 8 MiB of thumbnail bytes, and at most 32 MiB of combined asset and thumbnail bytes. Each PNG thumbnail response is capped at 512 KiB. A separate content revision makes screenshot updates observable without invalidating pending recording controls.

Pause, stop, target loss, supersession and shutdown invalidate pending requests and results. CAP-001-FIX checks authorization on the capture worker before preparation, again after the Windows adapter finishes setup and window enumeration, and after the native call before encoding. The final pre-call decision requires the active Recording phase, matching session, lifecycle revision and newest pending action sequence, a live deadline, and no shutdown request. The coordinator mutex is released before XCap. A cancellation that becomes visible between the final check and the call can still race with native capture. The capture worker has no native recording resources and is never joined during app shutdown. XCap cannot interrupt an active WGC call. Timed-out or cancelled images are discarded and a blocked worker cannot create a second worker or suspend recording. No images are persisted. Persistent saving and an unsaved-work warning remain release requirements. EDT-001 addresses CAP-R02 by retaining each image as separate RGBA8 asset and PNG thumbnail. Assets fit within 1920 × 1080 pixels and thumbnails within 640 × 360 pixels, with no upscaling. The asset metadata carries retained and source dimensions, source window DPI and target-window pixel space. Recorded action coordinates remain target-client pixels. The metadata does not establish a client-to-image transform. Extra resizing and PNG encoding count toward the existing 750 ms expiry, so high-resolution or busy windows can produce more skipped captures.

## EDT-001 workflow review

Successful completion creates a workflow in the same coordinator-owned draft. The recorded rows remain provenance. Workflow order and inclusion are represented by stable per-draft step IDs and typed sources. A recorded source is immutable action data with its original sequence. A documentation-only manual source has no action. Incomplete recordings remain available in read-only review.

One Idle-only transaction takes the draft session ID and content revision. It applies bounded edits and advances content and Idle lifecycle revisions, invalidating older edits and replacement confirmations. Pending or failed recording startup keeps the existing workflow. Screenshot removal or step deletion revokes lookup and releases both stored buffers. Images already delivered to the UI may remain until the preview unmounts and its blob URL is revoked. No asset bytes are exposed through IPC.

## Approved design and deferred behavior

Future replay will use the same reservation boundary. REC-001 uses closed recording actions, structured errors and deterministic instructions. CAP-001 window capture passed corrected Windows acceptance. EDT-001 editor and asset handling await desktop acceptance. Storage, redaction and replay retain their own future acceptance criteria.

Use bounded queues between native callbacks and workers. Callbacks admit allowlisted signals and return promptly. Define a fail-safe overflow policy before enabling a listener. On cancellation or error, stop admission and processing, release native resources, join workers and publish the authoritative snapshot. Emergency stop must trigger cooperative cancellation without relying on UI event delivery. Repeated listener cleanup, multi-monitor and DPI handling, the Windows foreground race, and the earlier unexplained click require tests.

Use local, versioned workflow files. Generate PDF and portable archives from reviewed data. Validate archive paths, limits, wire schema and action types before any imported content reaches workflow services. Test full selected-region redaction and offline packaging in feature milestones.

[Session state](diagrams/state/session-state.mmd) · [Recording flow](diagrams/sequence/recording-flow.mmd) · [Recording states](diagrams/state/recording-state.mmd) · [Replay flow](diagrams/sequence/replay-flow.mmd) · [Replay states](diagrams/state/replay-state.mmd) · [Export flow](diagrams/sequence/export-flow.mmd)


## RED-001 redaction transaction

The selection is in CSS pixels relative to the image viewport. React and Rust use centered contain geometry. Rust derives the drawn rectangle from the trusted thumbnail dimensions, rejects coordinates outside it, normalizes reverse drags, maps to the retained image and rounds leading edges down and trailing edges up. DPI conversion is unnecessary because the viewport and pointer offsets share CSS units. The retained dimensions and coordinate-space metadata stay unchanged.

The service permits one redaction job at a time. It stages a bounded RGBA copy and encodes the replacement thumbnail off the coordinator lock. Before publication the coordinator checks the same Idle session, content revision, step and image version again. The retained allocation is overwritten with the sanitized pixels and the thumbnail and identifier are replaced together. Validation and encoding failures leave both unchanged. A successful edit advances the content revision and makes the previous preview ID inaccessible through IPC. The UI discards stale fetch responses and revokes obsolete blob URLs.

Existing caps remain 1920 × 1080 per retained image, 512 KiB per preview, 8 MiB for thumbnails and 32 MiB for all draft image data. One in-flight edit adds at most 8,294,400 bytes of staged RGBA plus temporary thumbnail encoding allocations. Draft data stays in memory. There is no application-managed unredacted history or undo, and previously delivered preview bytes and system-managed memory cannot be recalled.

## PDF-001 snapshot, layout and file publication

The core copies the current ordered step instructions, workflow title and description, and each still-referenced retained asset into a bounded export snapshot. The existing 32 MiB image budget bounds the snapshot. A lease blocks mutations and new recording while that revision is being exported. Rendering uses printpdf with no HTML or image optimization features. Each current image is embedded at retained size in a single lossless RGB stream. Transparent pixels are composited onto white to avoid hidden RGB values or soft masks. Removed screenshots and superseded assets are excluded.

A4 layout uses 48-point side margins, proportional images, measured text wrapping and numbered pages and steps. Noto Sans is embedded for offline coverage of supported Unicode text. The renderer normalizes canonical combinations and reports unsupported text before creating an output file. Coverage includes Latin, Greek and Cyrillic. Scripts that need additional fonts, complex shaping or bidirectional layout are outside this implementation. Layout is limited to 1,200 pages and the encoded PDF to 80 MiB.

The worker writes a same-directory temporary file, flushes it, then atomically publishes the full PDF under a new name using a no-replacement hard link. Filesystems without hard-link support fail safely. Cancellation wins until publication begins. The renderer serialization and OS filesystem calls are synchronous, so cancellation takes effect at the next checkpoint. Controlled errors and cancellation remove staging files. A forced shutdown, crash or failed filesystem cleanup can leave a temporary file.

## PDF-001-FIX pending edits and wrapping

The application-level hook holds pending text by draft identity and stable field or step ID. A background refresh or navigation between Home and Recording does not clear it. Save All submits the displayed content revision for backend validation even while a background refresh runs. A rejected batch remains visible with its error. If the latest snapshot has an unrelated change, the next manual retry can use the refreshed revision. A concurrent change to the same field that differs from the intended text produces a conflict. Core publishes one new revision for an accepted batch. New manual step text retains its separate Add or Clear action.

Export and draft replacement stay unavailable while text is pending. Structural edits and redaction wait until pending text is resolved. Saved changes remain in memory and closing ShowHow still ends the draft. The PDF layout rechecks remaining line width after carrying a word across a whitespace boundary, before appending the glyph that triggered the break.
