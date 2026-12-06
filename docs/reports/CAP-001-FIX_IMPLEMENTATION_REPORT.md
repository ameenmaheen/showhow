# CAP-001-FIX implementation report

**Accepted on 2026-12-06. Independent corrected-source review PASS. User Windows 11 desktop acceptance PASS (7/7).**

The local checkpoint is on `feature/screenshot-capture`, based on `d0fe5efa958ac092108d8cc4092ddd01216b1f36`. ChatGPT reviewed the original CAP-001 source and required this correction. On that original build the user passed CAP-T01, observing live screenshot capture, preview display and correct action association. The original evidence is retained in the [CAP-001 implementation report](CAP-001_IMPLEMENTATION_REPORT.md).

## CAP-R01 source correction

Previously the capture worker authorized the request before entering the adapter. The adapter could then spend time on WinRT setup, target verification and XCap enumeration. A session change during preparation could leave the adapter starting a capture despite a known invalidation.

The platform-independent `CaptureAuthorization` trait provides a read-only decision. It is tied to the original session ID, action sequence, lifecycle revision and 750 ms deadline, and it checks the shutdown flag. The Windows adapter invokes it after native preparation and immediately before `window.capture_image()`. A denied request returns before XCap and releases any newly reserved slot for an XCap window item. The coordinator mutex is held only while reading pending state. Native capture and encoding run outside that mutex and the recording worker.

The original post-call target and geometry checks remain. The worker checks authorization after the native call before encoding, then validates expiry, shutdown and current pending state before installing results. Queue and memory limits, recording controls, and session isolation are unchanged. There are no dependency changes.

| Area | Source |
| --- | --- |
| Authorization port | `crates/showhow-core/src/capture.rs`, `crates/showhow-core/src/lib.rs` |
| Request decision and worker | `crates/showhow-core/src/recording/screenshots.rs` |
| Last check before XCap | `crates/showhow-platform/src/windows/capture.rs` |
| Gated regressions | `crates/showhow-core/src/recording/tests.rs` |

## Automated results

Seven new mock tests gate native preparation or an in-flight result. They cover cancellation due to target loss, pause then resume with a newer lifecycle revision, stop, a newer action, expiry, shutdown before recording teardown, and rejection after an already-started mock capture returns. The expiry test holds the preparation gate until the coordinator records Expired. The original 35 tests remain in the workspace.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 42 tests. Core 27, platform 6, app 8, infrastructure 1. |
| `cargo test -p showhow-core --locked --offline` | PASS, 27 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS, TypeScript/Vite |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS with `CARGO_NET_OFFLINE=true`. Built `target/debug/showhow-app.exe`. |

The tests exercise authorization and result handling without starting live desktop capture. Day 1 experiments were not rerun. The Day 1 spike and feasibility report are unchanged.

## User acceptance evidence

The user confirmed capture and association, pause/resume/cancellation, off-target isolation, rapid actions and supersession, indicator overlap and target closure, screenshot-disabled recording, and cleanup with exit code 0. This is separate from the 42 workspace and 27 isolated core automated tests.

## Targeted Windows 11 reproduction

Use standard-user interactive PowerShell. Set up the harmless green/blue WinForms fixture from the [CAP-001 procedure](CAP-001_IMPLEMENTATION_REPORT.md#windows-11-interactive-acceptance) and launch the corrected build.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$app = Start-Process -FilePath $exe -PassThru
```

1. Discover the fixture, enable screenshots and start. Click the green button, wait one second, then press F8 and wait one second. After F9, verify the green and blue previews are attached to their respective rows. Confirm indicator and unrelated desktop content are absent.
2. Start a new opted-in session and explicitly approve draft replacement if prompted. Press F8 and immediately F6. After pause, no pending preview may attach. Resume with F7 and record another F8. The new row can capture normally. Repeat with F8 followed immediately by F9. A row that completed before pause or stop may retain its preview.
3. Start again and make two quick accepted actions. Check that any superseded pending row is skipped and the newest eligible preview is attached to the correct action. Close the target during another capture attempt and confirm that no preview arrives late.
4. Recreate the fixture, start another capture-enabled session, try a capture and close ShowHow immediately. Confirm normal termination and no remaining process.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

Expected exit code is 0. These checks verify visible behavior. The gated automated tests distinguish invalidation during preparation from invalidation after the simulated native call has started.

## Remaining limitations and CAP-R02

The final authorization check and native call are separate. A cancellation can occur between them, and XCap can perform additional work internally before WGC starts. In-flight XCap calls are synchronous and non-interruptible through the current API. ShowHow discards stale results and does not wait on the capture worker during shutdown. A hung native call can delay later captures. This correction does not provide atomic native cancellation.

CAP-R02 is pending before production redaction and PDF export. The current build retains only PNG previews bounded to 640 × 360. Production redaction and PDF export require bounded, higher-quality screenshot assets retained separately from thumbnails. This correction adds no asset retention or downstream editor work.
