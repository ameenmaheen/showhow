# REC-001-FIX implementation report

**Accepted. ChatGPT corrected-source review PASS. User Windows 11 desktop acceptance PASS (6/6).**

The correction work started on `feature/recording-engine` at `d30ab162f7b2cc037e05735fae23d00be7d9cbe0`. The original REC-001 report retains 19 passing automated Rust tests and the user's 14/14 desktop acceptance for the earlier build. Independent review of that build was conditional on these corrections. The four-package Cargo workspace and ADR-001 through ADR-027 remain in effect. The only dependency change enables `Win32_System_SystemServices` on the already pinned `windows-sys` 0.61.2, MIT OR Apache-2.0. No package or version was added.

## Findings and evidence

Paths in the table are relative to the production workspace. Core, platform and Tauri source paths below refer to their respective `src/` directories.

| Finding | Defect or risk, cause, and correction | Source and automated result | Desktop acceptance and remaining limit |
| --- | --- | --- | --- |
| REC-R01 | Reserving a session overwrote the old draft before initialization. Reservation now preserves it. A nonempty draft requires explicit approval at the current Idle revision. Activation replaces the draft after the desktop lease, target, hooks and indicator pass readiness; the snapshot carries startup errors independently. | Core `coordinator.rs`, `domain.rs`, `error.rs`, `recording.rs`, `recording/tests.rs`; Tauri `recording.rs`; React `features/recording/`, `lib/ipc.ts`, and wire types. PASS for invalid target, mutex, listener and indicator failures, no approval, stale approval, approved replacement and response serialization. | Reject replacement, then approve a failed startup and check the preserved draft. Approve a valid start and check that the replacement takes effect then. The draft is still memory-only. |
| REC-R02 | Main-window status disappeared behind the captured application. The listener worker creates a native, topmost, nonactivating status window before admitting input. It shows Recording or Paused, accepted count and F9, then changes to Stopping during teardown. It carries no captured content or WebView privileges. Pointer actions over its screen rectangle are excluded. | Core `ports.rs`, `recording.rs`; platform `windows/{indicator,input}.rs`, `windows.rs` and manifest. PASS for mocked indicator startup failure and compilation. | Verify visibility, count, focus and teardown on Windows. The indicator starts on the target's current monitor and uses its work area. Mixed-DPI and multi-monitor behavior need desktop evidence. Win32 display affinity is best effort, and a future capture feature must verify the indicator cannot appear in captured images. |
| REC-R03 | A stop command could win before the next validation or batch check. The worker validates, pumps the current batch, handles faults and revalidates before accepting cancellation or controls. F9 and UI Stop recheck the target at the stop boundary. A known fault wins over successful completion. Stopping persists until verified cleanup and lease release. UI wait is bounded to two seconds. | Core `recording.rs`, `coordinator.rs`, `recording/tests.rs`; platform `windows/input.rs`. PASS for queued UI Stop versus target loss or a terminal batch fault, native Stop paired with a fault, cancellation during failed cleanup, and clean stop. | Close the target during recording and confirm Incomplete. An interaction after an already accepted, clean stop falls outside that session. Dequeued requests near a timeout can still take effect; refresh the authoritative snapshot. |
| REC-R04 | Home fetched its own one-time snapshot. The app shell now flows one revision-checked session state to Home, the sidebar and Recording. Review reads include an atomic snapshot. Notifications and fallback polling remain. A rejected or overdue read displays unavailable status. | `src/app/App.tsx`, `src/features/{home,recording}/`, `src/lib/ipc.ts` and wire types. PASS for TypeScript/Vite and Rust DTO serialization. | While Home remains selected, use F6, F7 and F9 from the external target and watch the Home/sidebar status. The corrected-build user checklist confirmed synchronized state. |
| REC-R05 | HWND, PID and thread can be reused. Open the target process once on the worker, compare its creation timestamp with discovery, and retain the handle for zero-time liveness checks. Callbacks perform no process creation-time queries. | Platform `windows/{catalog,input}.rs`. PASS for Windows compilation and mocked target loss. | Verify stale discovery and target closure. Same-process HWND reuse and timing between Windows observations remain possible. |
| REC-R06 | Foreground and root hit testing are evidence of the observed desktop state. Unusual mouse capture, rapid focus changes and drags can route input differently. Keep the existing conservative client-area gates and exclude the indicator rectangle. | Platform `windows/input.rs`. PASS for existing wheel and motion filtering tests. | Use ordinary foreground client clicks and wheel actions in a controlled window. Drag reconstruction and recipient-side delivery guarantees are outside this slice. |
| REC-R07 | Windows can silently remove timed-out hooks, and an unexpected listener unwind can end collection. Callbacks stay bounded. Rust catches listener initialization and collection unwinds with native owners still in scope, then runs teardown. Failed teardown keeps the app reserved. | Core `recording.rs` and `recording/tests.rs`. PASS for listener unwind and cleanup cancellation. | Verify repeated sessions and normal closure. Silent hook removal has no reliable health probe in this build. Native faults that abort rather than unwind remain outside this recovery path. |
| REC-R08 | Current docs mixed foundation history with live behavior. README, architecture, design, IPC, test specification, decisions, progress and Mermaid sources now reflect the direct Win32 implementation and shared frontend session state. | Documentation only. Git whitespace and relative link checks passed. | Mermaid renderer-backed validation and SVG output remain deferred. |

## Automated verification

Ran from the repository root using the existing offline caches and x64 Visual Studio developer environment.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 25 tests. Core 13, platform 5, app 7. |
| `cargo test -p showhow-core --locked --offline` | PASS, 13 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS, TypeScript and Vite |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS with `CARGO_NET_OFFLINE=true`. Built `target/debug/showhow-app.exe`. |
| `git diff --exit-code d30ab16 -- spike docs/FEASIBILITY_REPORT.md` | PASS |

Mock and wire checks do not launch the corrected desktop window. CAP-001 and later features have not started. The original implementation and verification left the changes unstaged. Acceptance was recorded separately at milestone closure.

## User Windows 11 desktop acceptance

The user passed basic recording, draft preservation and replacement, indicator, synchronized state, target loss, and cleanup/restart. Active-recording closure returned exit code 0 and left no running ShowHow process. After relaunch the fresh Complete draft contained exactly one F8. The user saw the indicator on screen, but it was absent from the tested ordinary Windows screenshot. XCap isolation requires its own evidence. Drafts are memory-only. Saving and an unsaved-work warning remain required before release.

### Targeted reproduction procedure

Use an interactive standard-user PowerShell. Recreate the harmless WinForms target from the [original REC-001 procedure](../2026-12-03/REC-001_IMPLEMENTATION_REPORT.md#interactive-windows-11-acceptance) as needed.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$app = Start-Process -FilePath $exe -PassThru
```

1. Record one F8 in the fixture and stop with F9. Verify a Complete draft has one action.
2. Select that fixture again. Click **Start recording**, then **Keep draft**. Verify ShowHow stays Idle and the old draft remains. Close the selected fixture without refreshing discovery. Repeat **Start recording**, then choose **Replace draft and start**. Verify the startup error appears and the old draft and outcome remain reviewable.
3. Recreate the fixture, refresh and select it. Approve replacement. Verify the new draft is empty when recording begins. Bring the fixture to the foreground and confirm the status window remains visible with Recording, count and F9. Press F8 twice, with separate presses, to check count updates. With the indicator overlapping the fixture, click its status rectangle and verify there is no new action or ShowHow focus change.
4. Select Home and switch back to the fixture with Alt+Tab. Keep Home selected while pressing F6, F7, and F9 in order, allowing each update to settle. Confirm Home, sidebar and the indicator reflect the same phase when viewed side by side or checked after each shortcut. During pause, press F8 and verify the count stays fixed. After F9, confirm Idle, disappearance of the indicator, and the same state on returning to Recording.
5. Start another session, admit an action and close the target while recording. Verify Idle, an Incomplete draft with the target error, and no remaining indicator.
6. Recreate the fixture and record again without restarting ShowHow. Close ShowHow during an active recording. Confirm the indicator disappears and confirm normal shutdown below. Relaunch and verify a new session can acquire the desktop lock.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

Expect exit code 0 and no remaining ShowHow process when only this instance was launched.

## Rust topics in this correction

- **Ownership.** The coordinator owns the existing draft through Starting, then moves to the new draft at activation. The worker owns native window, hook, process and mutex handles.
- **Traits.** `InputListener` lets the shared worker require status readiness without depending on Win32. Tests substitute listeners and leases that fail on demand.
- **Channels.** A bounded command queue and one-shot reply separate Tauri from the owner thread. Test gates make a stop versus fault race reproducible. Native F9 and shutdown retain their independent paths.
- **Cleanup.** Unwind boundaries keep the listener and lease alive during recovery. Explicit close and release establish when Idle is safe. `Drop` provides fallback release for owned native handles. A faulted session retains the first detected reason.

Future work retains privacy-preserving discovery improvements, replay focus and delivery risks, full selected-region redaction, offline installer verification and integrated acceptance.
