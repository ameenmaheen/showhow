# EDT-001 implementation report

**Accepted on 2026-12-06. Independent source review PASS. User Windows 11 desktop acceptance PASS (6/6).**

## Baseline

CAP-001 corrected-source review passed. The user confirmed Windows 11 acceptance PASS (7/7), including exit code 0. Acceptance documentation was committed at `78fb81f458de416a737f25b0afbbd08a5b0734ca` and fast-forwarded into local `main`. The annotated `milestone/cap-001-screenshot-capture` tag points to that commit. EDT-001 was implemented on `feature/step-editor` from the same baseline. Nothing was pushed.

## Editor and IPC

A clean recording completion creates an in-memory workflow from the recorded rows. Incomplete recordings remain available in the existing action review. Step IDs are stable within the draft and are independent of list position. Recorded steps hold their original action type, parameters and sequence in a separate typed source. Manual steps have only a documentation source and cannot carry an executable action. Workflow order and inclusion come from the step list. The original recording rows are provenance and do not define edited workflow order.

Edits use `edit_workflow` with draft session ID, content revision and a closed operation. Rust checks Idle and the revision under the coordinator lock. It returns the new atomic review and advances both revisions, invalidating stale edits and previously offered replacement confirmation. The UI's replacement prompt uses the backend's `requiresReplacement` flag. An unsuccessful recording start preserves the previous draft. The draft allows up to 1,000 steps. A title allows 160 Unicode scalar values, and a description or instruction allows 2,000 after trimming. A title and instruction must contain text. Changes are in memory and lost when the process exits.

| Area | Changes |
| --- | --- |
| Core | `workflow.rs` defines typed edits, step identity and sources. `coordinator.rs` owns completion, revision checks, screenshot budgets and eviction. `capture.rs`, `domain.rs`, `error.rs` and `recording.rs` carry metadata, IPC-facing service operations and errors. |
| Platform and infrastructure | `crates/showhow-platform/src/windows/capture.rs` carries source DPI into the capture frame. `crates/showhow-infra/src/lib.rs` prepares the asset and thumbnail on the capture worker. |
| Tauri and React | Main-WebView capability registers `edit_workflow`. The existing Recording screen uses the new `WorkflowEditor.tsx` and shared snapshot flow. The preview command still returns only bounded PNG thumbnails. |
| Verification and docs | Core, encoder and IPC tests, README, progress, architecture, design, IPC and test specifications, decision log, and Mermaid diagrams. Dependencies and lockfiles are unchanged. |

## CAP-R02 assets

The same accepted XCap window frame supplies a higher-quality RGBA8 asset and a separate PNG thumbnail. The asset fits within 1920 × 1080 pixels (at most 8,294,400 RGBA bytes) and the thumbnail fits within 640 × 360. Both preserve aspect ratio subject to rounding and neither is upscaled. Metadata includes source and retained dimensions, source window DPI and target-window pixel space. Recorded actions retain target-client coordinates separately. EDT-001 does not compute a client-to-image transform. Future annotation and redaction work must account for the coordinate-space difference.

The coordinator retains at most 24 images, 512 KiB per PNG, 8 MiB for all PNGs and 32 MiB for assets and thumbnails combined. Oversize or over-budget results are skipped without deleting the action. The raw capture limit remains 4096 pixels per side and 8,388,608 pixels total. In-flight buffers and native graphics allocations are separate from the retained budget. Screenshot removal or deletion of its step evicts the asset and thumbnail, removes the preview ID from the draft and rejects subsequent lookups. The UI revokes a displayed thumbnail URL on unmount. Previously delivered bytes cannot be recalled. No screenshots are persisted.

Capture and asset preparation remain on the background capture worker. The 90 ms settle and 750 ms expiry still apply, including the added resize work. Rapid actions may supersede pending captures, and larger images can expire before encoding finishes. Native target checks and CAP-R01's final authorization check remain. Cancellation can race with XCap entry, and in-flight XCap calls cannot be interrupted. Stale results are discarded. The recording worker and shutdown do not wait for XCap.

## Automated verification

Ran from the repository root in the x64 MSVC developer environment using the existing caches.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 49 tests. Core 32, platform 6, app 9, infrastructure 2. |
| `cargo test -p showhow-core --locked --offline` | PASS, 32 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS, TypeScript/Vite |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS with `CARGO_NET_OFFLINE=true`. Built `target/debug/showhow-app.exe`. |
| `git diff --exit-code 78fb81f -- spike docs/FEASIBILITY_REPORT.md` | PASS |

Tests preserve the 42-test CAP-001 baseline and add editor updates, stable IDs, ordering, active-state and revision rejection, manual payload validation, invalid edit atomicity, screenshot access revocation, combined asset limits and scale bounds. No EDT-001 live desktop acceptance was run.

## Windows 11 user acceptance

T01 workflow generation and screenshot quality (902 × 532 retained image), T02 title, description and instruction editing, T03 manual steps, reorder and delete, T04 screenshot removal and step deletion, T05 draft protection, active/paused isolation and incomplete draft handling, and T06 cleanup and restart all passed. This desktop evidence and the independent source review are separate from the prior automated run.

## Windows 11 reproduction

From an interactive standard-user PowerShell session, launch the built app.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$app = Start-Process -FilePath $exe -PassThru
```

In another `powershell.exe -NoProfile -STA` window, use the [CAP-001 green/blue WinForms fixture](../2026-12-05/CAP-001_IMPLEMENTATION_REPORT.md#windows-11-interactive-acceptance). If the monitor has room, set the fixture's `ClientSize` to `[Drawing.Size]::new(900, 500)` before showing it, so the retained image can be larger than its thumbnail. Keep its window away from the recording indicator.

1. In Recording, discover and select the fixture, enable screenshots and start. Click **Change to GREEN**, wait one second, then press F8 and wait another second. Stop with F9. Verify Workflow review has two recorded steps and matching green and blue previews. Check the displayed retained image dimensions.
2. Enter a workflow title and description, then select **Save workflow details**. Edit the first instruction and select **Save instruction**. Switch to Home and back and check all saved changes remain in memory.
3. Add a manual step. Verify it is labelled **Documentation-only step**. Move it above a recorded step and move a recorded step. Check the recorded source action numbers and previews follow their original step, while display order changes. Delete the manual step and verify the other steps stay in order.
4. Open a preview and select **Remove screenshot** on that step. Verify the preview disappears and its status becomes **Screenshot removed**. Delete the other captured step and verify its row and preview disappear. The automated tests check that both prior IDs are rejected by preview lookup.
5. Select **Start recording**, then **Keep draft**. Verify edits are intact. Start again and explicitly approve replacement. Check editor controls are unavailable while the new recording is active or paused. Stop a fresh recording and verify the new workflow is separate. A recording ended by target closure should remain an incomplete read-only review.
6. Close ShowHow normally and confirm exit code 0. Reopen if desired and verify that the draft is gone. Persistent saving and an unsaved-work warning before exit remain release requirements.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

The Day 1 spike and feasibility evidence are unchanged. Redaction, PDF, persistence, packaging and replay remain outside EDT-001.
