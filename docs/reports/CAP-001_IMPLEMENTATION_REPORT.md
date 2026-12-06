# CAP-001 implementation report

**Historical CAP-001 implementation.** ChatGPT reviewed this build and identified the CAP-R01 authorization correction. The user passed CAP-T01 for live capture, visible previews and correct action association. See the [CAP-001-FIX report](CAP-001-FIX_IMPLEMENTATION_REPORT.md) for the correction and 7/7 user-confirmed Windows 11 acceptance on 2026-12-06.

## Baseline and scope

REC-001 closed locally at `d0fe5efa958ac092108d8cc4092ddd01216b1f36`. Local `main` fast-forwarded and the annotated `milestone/rec-001-recording-engine` tag points to that commit. No refs were pushed. CAP-001 is unstaged on `feature/screenshot-capture`, based on the same commit. The Day 1 spike and feasibility report are unchanged.

CAP-001 adds a per-session, default-off screenshot option and action-by-action preview review. The engine never writes screenshots to disk. A screenshot is a delayed whole-window preview. Action coordinates still describe the target client area, and CAP-001 provides no client-to-preview annotation mapping. Redaction, persistence, export, replay and installation are outside this slice.

## Changes by boundary

| Area | Changes |
| --- | --- |
| `crates/showhow-core` | Added `capture.rs` and `recording/screenshots.rs` for framework-independent ports, capture policy and worker. Extended coordinator, action DTOs, recording and tests. |
| `crates/showhow-platform` | Added `src/windows/capture.rs` for guarded XCap window capture. Updated Windows listener, indicator handle access, identity comparison and capability reporting. |
| `crates/showhow-infra` | Added bounded image validation, thumbnail sizing and PNG encoding. |
| `src-tauri` | Injected the encoder, added the binary preview command and updated the local WebView capability and blob-image CSP. |
| `src` | Added the default-off consent option, capture-state labels, one on-demand preview at a time and content revision tracking in the shared session hook. |
| Verification and docs | Updated Cargo manifests and lockfile, workspace-boundary script, README, architecture, design, IPC, test specification, decision log, progress and relevant Mermaid sources. |

## Architecture, limits and privacy

The hook stays unchanged in purpose. On the recording worker, accepted actions reserve a screenshot state only if the session opted in. The capture worker waits up to the 90 ms settle point before trying the newest eligible action. At 750 ms after the captured input observation the coordinator expires the pending job. A newer accepted action supersedes pending work. A batch of rapid actions can result in one eligible capture and several skipped rows. The recording order never depends on screenshot completion. Session ID, sequence and lifecycle revision must all match before a result can mutate the draft. Preview updates advance `contentRevision` separately from the lifecycle revision used for controls.

There is one capture worker and room for two waiting jobs. A full queue skips screenshots without dropping the recorded actions. Raw frames are limited to 4,096 pixels per side and 8,388,608 pixels total (up to 32 MiB of returned RGBA). The encoder caps previews at 640 by 360 pixels. The coordinator retains up to 24 previews and at most 8 MiB in the current draft, with a 512 KiB cap per PNG. These are application limits. XCap and the graphics driver manage separate temporary allocations. XCap caches WGC window items, so the adapter permits at most 32 distinct window identities per process before restart is required for new identities.

The platform adapter takes a geometry stamp after action acceptance. It retains a query-only process handle for liveness and verifies process creation time, foreground HWND, DWM frame and client bounds, monitor and DPI. It checks matching XCap geometry and verifies the same Windows geometry again after capture. It skips cross-monitor or offscreen frame bounds and rejects indicator overlap before and after the call. XCap's `wgc` feature uses `CreateForWindow`. CAP-001 never requests a monitor, desktop, or GDI fallback. Day 1 proved feasibility with a different backend. Live WGC availability, valid payload mapping, and indicator exclusion need separate desktop evidence. Snapshot checks cannot eliminate changes that occur entirely between observations or every same-process HWND reuse race.

Pause, stop, loss of target and shutdown close admission and invalidate pending work. An active XCap call is synchronous and cannot be interrupted. XCap has a three-second receive timeout, but driver calls and cleanup do not have a hard deadline. A hung call can delay subsequent screenshots. The single capture worker is separate from the recording worker and is never joined during shutdown. Stale bytes cannot be installed in an idle or superseded draft. Recording continues when screenshots fail.

The local main WebView can request one bounded preview by current draft session ID and an opaque image ID. Missing IDs, IDs from old drafts and arbitrary paths are rejected. Images are fetched on demand and the view revokes its blob URL on close. Screenshots can contain sensitive material. No automatic detection is offered. No raw keyboard text, clipboard data, pixel logs, files or network services are added. Drafts disappear at process exit. Persistent saving and an unsaved-work warning are required before release.

## Dependency review

The pinned crates are XCap **0.9.11** (Apache-2.0), image **0.25.10** (MIT OR Apache-2.0), and Windows bindings **0.62.2** (MIT OR Apache-2.0). The direct Windows binding enables WinRT initialization and the existing `windows-sys` **0.61.2** gains DWM queries. The first offline build found a missing `tracing-attributes` **0.1.31** archive. An approved `cargo fetch --locked --target x86_64-pc-windows-msvc` populated the local cache, and final verification ran offline. Cargo records cross-target XCap dependencies in the lock even though the production adapter is Windows-only.

## Automated verification

Ran from the repository root in the x64 MSVC developer environment. Rust and npm used the repository caches.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 35 tests. Core 20, platform 6, app 8, infrastructure 1. |
| `cargo test -p showhow-core --locked --offline` | PASS, 20 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS, TypeScript/Vite |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS with `CARGO_NET_OFFLINE=true`. Built `target/debug/showhow-app.exe`. |
| `git diff --exit-code d30ab16 -- spike docs/FEASIBILITY_REPORT.md` | PASS |

The tests exercise mocked session and capture workers, byte/queue limits, stale completion, target mismatch, cancellation, PNG encoding, wire metadata and geometry predicates. They do not exercise live WGC or WebView preview rendering.

## Windows 11 interactive acceptance

Run in a normal interactive PowerShell session as a standard user. Launch the built app:

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$app = Start-Process -FilePath $exe -PassThru
```

In a second `powershell.exe -NoProfile -STA` session, paste the following harmless target. It uses only in-memory synthetic content.

```powershell
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.Text = 'CAP-001 Synthetic Target'
$form.StartPosition = 'Manual'
$form.Location = [Drawing.Point]::new(70, 130)
$form.ClientSize = [Drawing.Size]::new(500, 260)
$form.KeyPreview = $true
$label = New-Object System.Windows.Forms.Label
$label.SetBounds(12, 15, 470, 120)
$label.Text = 'CAP-001 TARGET — INITIAL'
$label.BackColor = [Drawing.Color]::LightGray
$button = New-Object System.Windows.Forms.Button
$button.SetBounds(12, 160, 250, 42)
$button.Text = 'Change to GREEN'
$button.Add_Click({
    $label.Text = 'CAP-001 TARGET — GREEN CLICK'
    $label.BackColor = [Drawing.Color]::LightGreen
})
$form.Add_KeyDown({
    param($sender, $event)
    if ($event.KeyCode -eq [Windows.Forms.Keys]::F8) {
        $label.Text = 'CAP-001 TARGET — BLUE F8'
        $label.BackColor = [Drawing.Color]::LightBlue
    }
})
$form.Controls.AddRange(@($label, $button))
try { [void]$form.ShowDialog() } finally { $form.Dispose() }
```

1. Refresh windows in ShowHow Recording and select the `powershell.exe` fixture. Enable screenshots and start. Keep the fixture on one monitor, in front and away from the indicator. Optionally open Calculator nearby as a distinct unrelated window.
2. Bring the fixture forward with Alt+Tab, click **Change to GREEN**, and wait at least one second. Press F8 and wait another second. Press F9 while the fixture is foreground. Open the preview beside each row. Expect the click row to show GREEN and the F8 row to show BLUE. Check that neither preview includes Calculator, the surrounding desktop or the ShowHow indicator. If capture fails, record the row reason and the monitor/DPI configuration.
3. Reopen the recording flow, re-enable screenshots and explicitly approve draft replacement. Test off-target input in Calculator and input while paused with F6. Neither should produce rows or images. Resume with F7, focus the fixture, press F8, and leave time for an accepted image. Repeat with F8 followed immediately by F9. If pending work is cancelled, it should become Skipped. A prior Captured row can remain.
4. Move the fixture under the status indicator, then try F8. Expect a skipped screenshot because the rectangles overlap. Move away and verify a later action can capture again. Close the target mid-session. Expect Idle and the REC-001 incomplete outcome. No late image should appear after closure.
5. Recreate the fixture and refresh discovery. Start with the checkbox cleared, approve replacement if needed, and record F8. Confirm the row has no screenshot status or preview. Re-enable in another session, then close ShowHow while recording. Confirm normal shutdown and no outstanding app process.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

Expected exit code is 0 with no remaining ShowHow process. Validate native indicator exclusion visually in the actual CAP-001 previews. The earlier user observation concerned an ordinary Windows screenshot.
