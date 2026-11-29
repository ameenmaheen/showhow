# ShowHow Windows technical feasibility report

## Windows core feasibility closure

**PASS at prototype level.** The Windows 11 spike demonstrates the Tauri/WebView IPC path, bounded recording and export, live XCap capture and redaction, and controlled external input delivery with approval and target guards. Tauri 2, Rust, React, and TypeScript are the selected architecture. Product implementation awaits the finalized product architecture and implementation instructions. The source under `spike/` is retained as technical reference.

### Final interactive retests

| Check | Result | Evidence |
|---|---|---|
| Live capture and redaction | PASS | XCap captured 795×628 at 96 DPI. The locator found 1,281 qualifying pixels in `[41,81,102,102)`. Pixel verification passed. Independent comparison of the uploaded PNGs confirmed 1,281 changed pixels, exact opaque black inside the rectangle, and zero changed pixels outside. Visual PDF review confirmed all four labels and the screenshot content were preserved. |
| Off-target keyboard isolation | PASS | On-target F8 logged `foreground_matches=true` and `accepted=true`. Off-target F8 logged `foreground_matches=false` and `accepted=false`. The final JSON contained exactly one `f8` action. |
| F10 emergency stop | PASS | The receiver began at `clicks=0, f8=0`. Replay logged the left-click injection, the receiver logged `Target click 1: fixture_tag=true`, and the final count was `clicks=1, f8=0` with `Stopped with F10`. The earlier extra click did not recur. |

### Prior user-confirmed Windows results

| Check | Result |
|---|---|
| Live XCap screenshot | All four colored panels, labels and pink marker captured at 795×628 and 96 DPI. Exact detection failed because expected RGBA `[232,60,171,255]` was captured as `[230,61,170,255]`. Independent inspection counted 1,260 pixels of the latter color. |
| Normal external replay | Receiver baseline `clicks=0, f8=0` and final `clicks=1, f8=1`. |
| Approval rejection | PASS. |
| F10 emergency stop | Subsequent F8 was blocked. The receiver reported `clicks=2, f8=0`. The extra click remains unexplained. |
| Focus and geometry protection | Each passed in a separate run with final receiver counts `0,0`. Closing the target stopped via the focus guard. The close run established a stop on target loss. |
| Cross-process mutual exclusion | PASS for the recording attempt during replay. |
| Recording isolation | Paused clicks and F8 were rejected. Off-target clicks were rejected. Two F8 events were accepted with `foreground_matches=true` at both events. The final controlled retest is recorded above. |

### Screenshot refinement

The fixture locator allows an absolute difference of at most two per RGB channel and requires alpha 255. It searches the whole image and requires all matching pixels to fill one rectangle at least two pixels wide and high. The existing northwest half and one-fifth width and height limits still apply. Stray matches, separate candidates with a gap, holes, and nonrectangular candidate sets fail validation. After encoding, the PNG is decoded and every pixel must be exactly opaque black inside the rectangle and exactly equal to the original outside.

An independent scan of the saved diagnostic found 1,281 qualifying pixels filling the half-open bounds `[41, 81, 102, 102)`. This includes the 1,260 main-color pixels and 21 pixels of an adjacent color `[230,59,169,255]`. Automated tests reproduce both colors and the observed bounds and cover rejection of missing, oversized, misplaced, ambiguous, and non-opaque markers. An offline run of the updated Rust export code on the original diagnostic PNG produced a redacted PNG and guide and passed the exact decoded-pixel check at those bounds. A thin colored marker boundary remained outside the detected rectangle in the final live run. Production redaction must cover the complete user-selected region.

### F10 extra click and production limitation

The replay source has one left-click call, followed by the F8 delay. Locked Enigo 0.6.1 builds one Windows left-button-down input and one left-button-up input for that call. The fixture counts every client `WM_LBUTTONDOWN` and ignores releases. The F10 path exits the sequence without executing F8. The old receiver did not record message provenance, so a physical click, another input source or a duplicate delivery cannot be resolved from the count alone.

The diagnostic tags this fixture's Enigo input and reports the tag match and Windows message time for each counted click. It counts every client mouse-down. The final retest recorded one tagged click. The tag can be imitated and serves only as a test diagnostic.

Win32 foreground and cursor checks are separate from desktop injection. A focus change between the final check and input delivery can route input to a different window. That timing race remains a production safety concern. Windows evidence applies to the controlled fixture, its tested geometry and the 96 DPI capture. Other display configurations, elevated targets and production replay safety require acceptance testing.

### Development acceptance and deferred milestones

- Verify integrated product acceptance for screenshot review and full-region redaction, PDF and portable `.showhow` interchange, untrusted workflow validation, approval and cancellation, and absence of arbitrary typed text persistence.
- Windows NSIS packaging and standard-user offline install and launch are deferred and unverified. Linux X11 validation is deferred and untested. Windows 10 remains unvalidated.

### Closure verification

Run from `spike/` in the x64 MSVC developer environment using the workspace Cargo cache.

| Check | Result |
|---|---|
| `cargo fmt --check --manifest-path <manifest>` for `candidates/Cargo.toml` and `src-tauri/Cargo.toml` | Passed. |
| `cargo test --locked --offline --manifest-path candidates/Cargo.toml` | Nine passed. |
| `cargo clippy --locked --offline --manifest-path <manifest> --all-targets -- -D warnings` for both manifests | Passed. |
| `cargo run --locked --offline --manifest-path candidates/Cargo.toml -- --fixture` | PNG/PDF export and exact decoded-pixel verification passed at `[52, 28, 92, 52)`. |
| Offline harness calling the current Rust export code with the saved live diagnostic PNG | Exact decoded-pixel verification passed at `[41, 81, 102, 102)`. Outputs are under `candidates/target/feasibility-output/closure-saved-capture/`. |
| `npm.cmd run tauri -- build --debug --no-bundle` | TypeScript/Vite and Tauri debug build passed with `CARGO_TARGET_DIR=src-tauri/target/closure` after Windows denied replacement of the earlier `p0` binary. |
| Rebuilt replay probe with `NO` piped to stdin | Exit code 1 and `Replay not approved`. |

## Earlier Windows evidence

The initial Windows prerequisite and offline builds established Windows x64 MSVC and SDK linking, WebView2 IPC, Tauri 2.13.0, and the candidate crates. The user confirmed WebView IPC, mouse and F8 capture, F6/F7/F9, JSON/PDF generation and in-app semantic replay with F10, focus and geometry guards. An earlier JSON contained ten clicks and two F8 events and no arbitrary typed text. The earlier sandbox WebView access-denied result was superseded by the interactive confirmation. NSIS download attempts failed in the managed sandbox and timed out on the host. The offline installer was never verified. Linux X11 was never run.

The following tables and procedure retain the intermediate evidence and test setup. The closure results above supersede the intermediate statuses.

### Intermediate results

| Check | Latest evidence | Status |
|---|---|---|
| External mouse and F8 | User reported that both Enigo calls executed successfully. The receiving window's counts were not supplied. | Injection calls reported successful. Delivery pending. |
| Approval rejection | User reported PASS. The rebuilt probe also returned exit 1 and `Replay not approved` for `NO`. | Passed |
| F10 | User reported PASS. Final receiver counts were not supplied. | Stop reported. No subsequent delivery still to verify. |
| External target guard | User observed the previous combined identity/focus/geometry stop error. | Stop observed. Guard responsible and final counts unconfirmed. |
| Live capture/redaction | Capture reached marker validation and failed with `Synthetic marker missing or outside the small northwest test region`. | Pending |
| Recording isolation | Expected one `f8`. Result was `click_target`, then `f8`. | Pending |
| Cross-process exclusion | Initial PowerShell submission failed to parse. Existing mutex test passed across two threads. | Interactive check pending |

### Earlier automated checks

Commands ran from the repository root with the workspace Cargo cache and x64 MSVC environment unless specified.

| Command | Result |
|---|---|
| `cargo fmt --check --manifest-path <manifest>` for the candidate and Tauri manifests | Passed |
| `cargo test --locked --offline --manifest-path spike/candidates/Cargo.toml` | Seven passed, including the mutex and wrong-alpha, misplaced and oversized marker rejection checks. |
| `cargo clippy --locked --offline --manifest-path <manifest> --all-targets -- -D warnings` for both manifests | Passed |
| `cargo run --locked --offline --manifest-path spike/candidates/Cargo.toml -- --fixture` | Passed decoded-pixel comparison for rectangle `[52, 28, 92, 52)`. Wrote PNG and PDF outputs. |
| `npm.cmd run build` and `npm.cmd run tauri -- build --debug --no-bundle` from `spike/` with the Tauri target at `src-tauri/target/p0` | Passed. Produced the updated debug executable. |
| PowerShell `Parser.ParseInput` on the mutual exclusion command | Parsed without errors. The actual desktop run is pending. |

### Earlier findings

- The locked XCap 0.9.11 Windows build uses the GDI path. It tries `PrintWindow` and accounts for invisible resize borders when cropping. XCap window dimensions, Win32 client dimensions and final image dimensions can differ. The old centered marker relied on the WebView layout and decoration offsets leaving it inside the allowed region. The error also covered cases with zero exact RGBA matches, so the old run cannot distinguish placement from color or missing WebView pixels.
- The capture probe now requires the dedicated synthetic window and writes `synthetic-capture-diagnostic.png` before marker validation. It logs XCap bounds, Win32 DPI and window/client rectangles, actual image size, exact RGBA match count and bounds, RGB-only match count, nearest RGB sample and region limits. The fixture puts a solid 64×24 CSS-pixel marker near the upper left of the NW panel. Exact matching, region bounds and decoded PNG pixel verification use the existing criteria.
- The recorder only admits a click if the selected window is foreground, the cursor hits that window, and the session is Recording. The workflow's action order is consistent with an active-state click before the retained F8, but cannot establish when F6/F7 were received. The new console trace logs elapsed milliseconds, F6/F7/F9 state transitions and each F8 or left-click decision with foreground and cursor hit matches. It emits no text associated with arbitrary keys.
- The external window reports its own counts through a bounded Win32 message query. A completed run requires a zero baseline and final counts of one click and one F8. The final query also runs after safety stops while the receiving window is available. Identity, geometry and focus now identify the specific guard that stopped replay. Input still goes through the Windows desktop, with a small race between checking focus and sending input.

### Interactive setup and earlier procedure

From the repository root in interactive, non-elevated PowerShell, close old ShowHow fixture windows and run the updated binaries.

```powershell
Set-Location spike
$probe = (Resolve-Path '.\candidates\target\debug\showhow-candidate-probe.exe').Path
$app = (Resolve-Path '.\src-tauri\target\closure\debug\showhow-spike.exe').Path
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $PWD 'src-tauri\target\p0-webview'
$capture = Start-Process $app -ArgumentList '--capture-fixture' -PassThru
```

1. **Capture.** Wait for the four colored panels and marker to appear. Run `& $probe --capture $capture.Id`. Preserve the console output and inspect the fresh diagnostic in `candidates/target/feasibility-output/live-capture/`. On success, verify the four labels in the redacted PNG and PDF and the solid black marker replacement. Check the current run for `Pixel verification PASS` before using any redacted output from that directory. On failure, the diagnostic and console establish whether the WebView rendered, whether RGB or alpha differs, or whether the marker bounds exceed the permitted region. Close the capture fixture afterward.
2. **Recording.** Launch the ordinary smoke window with `$smoke = Start-Process $app -PassThru` and wait for it to load. Run `& $probe --record $smoke.Id`. Use Alt+Tab to focus the smoke window and press F8 once. Press F6 and confirm the transition to Paused before clicking and pressing F8. While paused, use Alt+Tab to focus a separate harmless window. Press F7 there, click and press F8, then press F9. The only accepted action and only JSON step should be F8. Check `(Get-Content '.\candidates\target\feasibility-output\recording.json' -Raw | ConvertFrom-Json).steps.type`. If a click is accepted, preserve the full phase and match trace.
3. **Replay.** Run `& $probe --external-replay` separately for each row below. Use Alt+Tab if needed to focus the dedicated counter window after approval. Once `REPLAY ACTIVE` appears, perform only the indicated input. Use the target-observed lines and confirm the visible title agrees. Close the counter window between runs.

| Scenario | Action | Expected stop and target-observed final counts |
|---|---|---|
| Normal | Approve with `YES` and keep hands off. | Success. Clicks 1, F8 1. |
| Rejected | Enter `NO`. | `Replay not approved` and no counter window. |
| F10 | Press F10 in the delay after `Left click injected`. | `Stopped with F10`. Clicks 1, F8 0. |
| Focus | Alt+Tab to a harmless window during the first delay. | Focus-specific stop. Clicks 0, F8 0. |
| Geometry | Drag the focused counter window's title bar during the first delay. | Geometry-specific stop with old and new bounds. Clicks 0, F8 0. A focus or identity error leaves geometry unverified. |
| Identity loss | Close the focused counter window with Alt+F4 during the first delay. | Identity or focus stop depending on Windows event order. If the window is gone, the counter query may be unavailable. |

4. **Mutual exclusion.** Keep the ordinary smoke window open and close prior counter windows. Paste the following as one line. The job waits for the new counter window, which appears after replay acquires the mutex. Enter `YES` within 45 seconds. If the recorder unexpectedly starts, use F9 to stop it.

```powershell
$attempt = Start-Job -ArgumentList $probe,$smoke.Id -ScriptBlock { param($exe,$targetId); $deadline = (Get-Date).AddSeconds(45); do { $counter = Get-Process -Name 'showhow-candidate-probe' -ErrorAction SilentlyContinue | Where-Object MainWindowTitle -Like 'ShowHow External Input Fixture |*'; if ($counter) { break }; Start-Sleep -Milliseconds 100 } while ((Get-Date) -lt $deadline); if (-not $counter) { throw 'Counter window did not appear during the test' }; & $exe --record $targetId 2>&1 }; & $probe --external-replay; Receive-Job $attempt -Wait
```

Expect `A ShowHow recording or replay probe is already active` from the recorder. Check replay delivery separately using the target-observed counts.
