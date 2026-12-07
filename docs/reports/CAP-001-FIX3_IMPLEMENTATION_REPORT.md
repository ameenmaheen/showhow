# CAP-001-FIX3 — Decorated Windows capture and diagnostics

2026-12-07. Branch `feature/capture-indicator-fix` at baseline `d80ebfa5205924a7475b704f9eae6a22bd1c76fa` for the combined FIX2 and FIX3 correction.

## Investigation

The user reported that the FIX2 integrated build skipped both restored Notepad cases, with and without indicator overlap. Maximized Notepad passed. FIX2 exposed a single broad reason that did not identify which guard rejected those requests.

On the local Windows desktop, a normal, fully on-screen Notepad window with a synthetic document returned a valid native frame before the FIX3 geometry change. The Win32 outer rectangle was 1440 × 753, the DWM frame 1426 × 746, the client size 1424 × 694, and the window DPI 96. XCap's position and dimensions come from DWM extended frame bounds. The WGC path returned 1426 × 746. The different sizes describe distinct coordinate spaces. The full-window WGC image is checked against the DWM frame. Mouse and scroll action geometry is checked against the client dimensions.

A decorated, resizable WinForms fixture reproduced a specific FIX2 defect when it crossed the monitor edge. The visible DWM frame still belonged to the foreground target and fit the outer window rectangle, but strict single-monitor containment rejected it as `targetMonitorBounds` before XCap was called. Restored windows entirely inside the monitor passed in the adapter probe. The previous borderless exercises had missed this case. The old generic error leaves the exact cause of the two original integrated failures unconfirmed.

## Correction and safety

- The adapter requires a nonempty intersection with the monitor returned for the target. It still checks physical-pixel geometry, outer bounds, window DPI and client dimensions, exact external HWND/PID/creation identity, foreground and minimization, indicator independence, XCap bounds, and native output size. Movement, monitor changes, sizing or DPI changes observed during the capture reject the result.
- Pinned XCap 0.9.11 uses the WGC item for the exact HWND. The capture never samples the monitor or desktop as a fallback. The unmasked monitor-edge test showed white pixels beyond the display with a full-sized WGC frame. FIX3 sets all pixels beyond the verified monitor intersection to opaque black while preserving frame dimensions and origin. A target straddling multiple displays can therefore have a black area on its secondary display. This is conservative until multi-display coverage is verified.
- The indicator remains visible and non-activating. Win32 input handling still excludes pointer events over the indicator. The capture worker still rechecks authorization immediately before calling XCap and rejects stale results afterward. An in-flight native call is non-interruptible.
- Failed native validations now return a finite reason enum through the existing local capture status. The UI shows the reason code and a short message. It exposes no HWNDs, process identifiers, titles, dimensions, coordinates, raw native messages, or image bytes as diagnostics. The ordinary screenshot remains a separate asset protected by existing controls.

## Verification

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 90 tests, 1 opt-in desktop test |
| `cargo test -p showhow-core --locked --offline` | PASS, 45 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs scripts/test-replacement-discard.mjs scripts/test-workflow-intent.mjs` | PASS, 12 tests |
| `node scripts/test-confirmation-dialog.mjs` | PASS, headless Edge |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS, Windows x64 MSVC and offline Cargo |
| Live WGC decorated fixture | PASS in five placements during implementation |
| `git diff --check` | PASS at closure |

The closure reran formatting, workspace and isolated Rust tests, Clippy, workspace boundaries, frontend tests and build, the Edge dialog regression, and the offline Windows debug build. The first build could not replace the existing Windows executable. The offline retry succeeded.

The native test ran with a resizable WinForms fixture, checked target pixel colors and indicator visibility, and disabled display affinity for the test popup only. Placements were normal without overlap, normal with overlap, maximized, monitor-edge with overlap, and monitor-edge without overlap. Both edge placements verified opaque black in the unverified strip. Unit regressions cover exact masking, disjoint monitor bounds, geometry and DPI changes, focus loss, indicator topology and cancellation. The IPC test asserts that validation serializes only the expected reason code and skipped status.

## Windows 11 integrated acceptance procedure

Open a standard-user PowerShell from the repository root and run:

```powershell
Start-Process .\target\debug\showhow-app.exe
```

Use a new Notepad window containing only harmless synthetic text. For each placement, start screenshot-enabled recording, focus the selected window, press F8, allow time for capture, stop with F9, and inspect the associated screenshot:

1. Normal, fully on-screen without indicator overlap.
2. Normal, fully on-screen with the indicator overlapping the window.
3. Maximized with the indicator visible.
4. Normal across a screen edge, with and without overlap. Expect opaque black where the frame extends beyond the associated monitor.
5. While recording, click over the indicator and then on the target client. Only the target client click should be admitted. During separate runs, change foreground focus, resize, pause, or stop during the screenshot delay. An observed mismatch or cancellation should skip the ineligible request.

The indicator should remain visible without taking focus, and images should contain only the selected window within the verified area. If capture is skipped, report the code in brackets and the window placement. There is no need to send a screenshot or disclose the contents. Day 9 closure (2026-12-07). Independent source review **PASS**. The user confirmed all six corrected-build Windows 11 desktop scenarios **PASS**. This integrated evidence is separate from the five automated decorated-window placements. FIX2's user results remain TC01 and TC02 **FAIL** and TC03 **PASS**. Broader multi-monitor and DPI validation remains open.

For an optional synthetic drop-in target, run `powershell.exe -NoProfile -STA -File .\scripts\fixtures\capture-indicator.ps1 -KeepRunning`. Add `-NoOverlap`, `-Maximized`, or `-CrossEdge` to choose a placement. The native harness test is `live_wgc_excludes_overlapping_indicator_without_display_affinity`.

No dependency, lockfile, ADR, spike source, or Day 1 feasibility evidence changed. The generated review copy and archive live under the ignored `docs/review-artifacts/2026-12-07/` directory.
