# RED-001 implementation report

Independent source review passed. The user confirmed all six Windows 11 desktop acceptance checks passed.

EDT-001 independent review and desktop T01–T06 passed, including the 902 × 532 retained image check. Accepted commit `43a337f6bd1bdde5967721e8bab3a64cbbdda0ee` was fast-forwarded into local main and annotated as `milestone/edt-001-step-editor`. That commit is the base of `feature/screenshot-redaction`. RED-001 closed at `42fd45b5b76273f9f17c733e8d57e9148ab5d7b4`, was fast-forwarded into `main`, and tagged `milestone/red-001-screenshot-redaction`. GitHub `main` and all six accepted milestone tags were verified against local refs.

## Implementation

- The workflow editor shows a drag selection with cancel and explicit permanent apply. Pointer coordinates and the viewport share CSS units across DPI scaling. Dragging from the image into a gutter clamps to the image edge. Starting in the gutter does not select anything.
- `crates/showhow-core/src/redaction.rs` maps centered contain geometry through the actual thumbnail dimensions to retained image pixels. It normalizes reverse drags and rounds outward. Its mask writes opaque black RGBA across the complete region.
- The coordinator and recording service validate session, Idle editability, revision, stable step ID, current image ID, explicit consent and selection bounds. They stage a bounded candidate and generate a thumbnail off the coordinator lock, then revalidate before publishing both. Action payloads, stable IDs, other screenshots and image metadata are preserved. The existing image crate and lockfiles are unchanged.
- The restricted Tauri command runs redaction off the IPC thread. Every successful edit rotates the preview ID. The frontend revokes obsolete blob URLs and ignores obsolete fetch completions.
- The retained asset has no unredacted copy in the draft after publication. There is no undo. Already delivered preview bytes cannot be recalled, and this is not a system memory erasure guarantee. The existing 32 MiB combined draft and 8 MiB thumbnail budgets remain. One job stages at most 8,294,400 RGBA bytes plus temporary thumbnail encoding allocations. Drafts remain memory-only.

## Windows automated verification

Run on the existing x64 MSVC environment with cached dependencies and offline Cargo for the Tauri build.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 58 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 38 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

The tests check full-region pixels including boundaries and alpha, unchanged exterior pixels, decoded and resized sanitized previews, old ID rejection, scale and letterbox mapping, reverse drags, overlapping selections, malformed requests, stale revisions, removed images, active recording rejection and failed or stale encoding commits. The user confirmed six of six Windows 11 desktop checks. The confirmation did not specify additional DPI testing or separate screenshot-removal results. Mermaid SVG rendering remains deferred.

## Windows 11 interactive acceptance

Run this in a standard-user PowerShell to launch the verified debug build.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$app = Start-Process -FilePath $exe -PassThru
```

In a separate standard-user PowerShell window run `powershell.exe -NoProfile -STA`, then paste the following fixture.

```powershell
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = [Windows.Forms.Form]::new()
$form.Text = 'ShowHow synthetic redaction target'
$form.StartPosition = 'Manual'
$form.Location = [Drawing.Point]::new(50,130)
$form.ClientSize = [Drawing.Size]::new(620,300)
$labels = @(
    @{ Text = 'SYNTHETIC TOKEN A'; Color = 'LightPink'; X = 0; Y = 0 }
    @{ Text = 'KEEP THIS REGION'; Color = 'PaleGreen'; X = 315; Y = 0 }
    @{ Text = 'SYNTHETIC TOKEN B'; Color = 'LightSkyBlue'; X = 0; Y = 155 }
)
foreach ($item in $labels) {
    $label = [Windows.Forms.Label]::new()
    $label.Text = $item.Text
    $label.TextAlign = 'MiddleCenter'
    $label.BackColor = [Drawing.Color]::FromName($item.Color)
    $label.Location = [Drawing.Point]::new($item.X,$item.Y)
    $label.Size = [Drawing.Size]::new(305,145)
    $form.Controls.Add($label)
}
try { [void]$form.ShowDialog() } finally { $form.Dispose() }
```

1. In Recording, refresh targets and select the PowerShell fixture. Enable capture and start. Keep the fixture foreground and clear of the status window. Press F8, wait two seconds, press F8 again, wait two seconds, then press F9. Verify two captured steps and the three distinct labels.
2. Open redaction on the first screenshot. Drag over token A. Verify the selection preview, then cancel it. Reopen and verify the original preview is unchanged.
3. Drag from bottom-right to top-left across token A and apply permanent redaction. Confirm the warning was shown. Reopen the preview and verify the selected area is solid black, the green label remains visible and the second screenshot is unchanged.
4. Resize ShowHow to change the image scale and create gutters. Verify a drag starting in a gutter does not select anything. From inside the image, drag over token B to the image edge, then apply. Apply another rectangle partially overlapping the first mask. Verify the previous masks remain and there is no visible fringe at the selected image edge. Repeat with non-100% Windows display scaling if available and report the scale tested.
5. Verify that instructions, step order and executable source labels are unchanged. Remove the second screenshot and verify its preview and redaction control are unavailable. Attempt a new recording and cancel draft replacement. Confirm the redacted draft remains. Approve a new recording, pause it and check editing is unavailable during active and paused recording.
6. Stop the recording, close ShowHow and the synthetic target, and verify the exit in the first PowerShell window.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

Expected exit code is 0 with no remaining ShowHow process. Report each check as PASS or FAIL and note any skipped DPI check. Use only synthetic screenshots in review evidence.

Day 1 spike and feasibility evidence remain unchanged. Native screenshot timing limitations and deferred persistence, PDF, interchange and replay work remain open.
