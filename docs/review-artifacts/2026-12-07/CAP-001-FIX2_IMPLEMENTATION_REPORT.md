# CAP-001-FIX2 implementation report

Implemented on `feature/capture-indicator-fix` from `d80ebfa5205924a7475b704f9eae6a22bd1c76fa`. Day 9 closure (2026-12-07). Independent source review of the combined correction passed. FIX2 desktop acceptance on Windows 11 was TC01 normal Notepad without overlap **FAIL**, TC02 normal Notepad with overlap **FAIL**, and TC03 maximized Notepad **PASS**. FIX3 supersedes FIX2 for acceptance and passed all six user-confirmed desktop scenarios. See the [FIX3 report](CAP-001-FIX3_IMPLEMENTATION_REPORT.md).

## Cause and correction

The adapter rejected an overlap between the indicator's desktop rectangle and the target's visible frame at preparation and revalidation. That rule was stricter than the capture boundary. The pinned XCap 0.9.11 Windows build enables only WGC. Its window path calls `wgc::capture_window`, creates a capture item with `CreateForWindow(hwnd)`, and crops from the selected item surface. The monitor and GDI paths are separate. [Microsoft CreateForWindow contract](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow)

ShowHow now verifies that the indicator is visible, an unowned top-level window in its own process, and distinct from the external target root. It repeats the checks around capture. Overlap is safe under this HWND boundary. The production indicator stays visible and non-activating, and its best-effort display affinity is unchanged. Pointer admission still rejects points over the indicator.

Target foreground, process lifetime, HWND identity, client size, DPI, monitor containment, and frame-size checks remain. Maximized invisible resize borders are checked for consistency and containment of the visible frame. The image budget applies to the visible captured frame and client size. Checks before and after capture prevent a known changed result from being accepted. Cancellation still checks immediately before native capture and the worker still discards stale results. An in-flight XCap call cannot be interrupted, and the pre-call and post-call checks cannot prove that no transient change occurred between them.

## Verification

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 88 tests and one live fixture test excluded from the default run |
| `cargo test -p showhow-core --locked --offline` | PASS, 45 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs scripts/test-replacement-discard.mjs scripts/test-workflow-intent.mjs` | PASS, 12 tests |
| `node scripts/test-confirmation-dialog.mjs` | PASS, headless Edge |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS, Windows x64 MSVC with offline Cargo |
| Live adapter pixel check | PASS, normal and maximized synthetic windows |

For the live adapter check, `scripts/fixtures/capture-indicator.ps1` opened a solid-color external window. The test ran against that process ID with `cargo test --workspace --locked --offline live_wgc_excludes_overlapping_indicator_without_display_affinity -- --ignored --nocapture`. In both modes it confirmed physical overlap and sampled captured pixels beneath the visible status popup. The test explicitly disabled display affinity for its test popup. Both samples matched the synthetic target in both runs. These are targeted native checks and do not replace the integrated workflow below.

## Windows 11 desktop acceptance

Launch the rebuilt app from the repository root with `Start-Process .\target\debug\showhow-app.exe`. Run the harmless fixture script with Windows PowerShell in another terminal using `powershell.exe -NoProfile -STA -File .\scripts\fixtures\capture-indicator.ps1`. Add `-Maximized` for the maximized run.

1. Enable screenshots and select the synthetic fixture. Start recording and focus the exact fixture window. Leave the indicator visibly overlapping the target. Press unmodified F8 once, wait for capture, then F9. The screenshot should show the synthetic target without indicator text or adjacent desktop content. Repeat in maximized mode and with the normal fixture repositioned away from the indicator.
2. With overlapping bounds, click over the indicator and then in the fixture client outside the indicator. Only the permitted client click should be recorded. The indicator should remain visible until normal stop and should never steal focus.
3. Switch focus or resize the fixture immediately after F8. If the capture observes a mismatch, the result should be skipped while recording remains responsive. Repeat with an immediate pause or stop to exercise cancellation. A capture already completed before the change can remain valid.
4. If possible, overlap the fixture with a harmless independent topmost window that retains no focus. Capture while the selected fixture remains foreground and verify the stored image contains only target content. Confirm normal exit.

No dependencies, approved ADRs, spike sources or Day 1 evidence changed.
