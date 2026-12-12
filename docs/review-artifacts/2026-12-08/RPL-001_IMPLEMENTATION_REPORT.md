# RPL-001 implementation report

**2026-12-08 · Controlled Windows replay · Independent review and desktop acceptance pending**

Branch `feature/workflow-replay` from `c8773f21d7d4263bf96c77aecafc3d198afa32f4`. ADR-001 through ADR-027, UX-001, RPL-002, the Day 1 spike, and the feasibility report are preserved.

## Implementation

- The core copies the completed current workflow into an immutable ordered plan. It checks the runtime draft ID and content revision, requires one-use plan approval and a distinct approval for each step, and excludes screenshots from the plan. Right-click, scroll and invalid points block replay. Manual checkpoints advance without injection.
- The Tauri app accepts only the controlled receiver selector. The replay worker creates the dedicated receiver HWND, acquires the same Windows desktop lease as recording, and owns input hooks. The coordinator reservation excludes recording, edits, storage, export and overlapping replay. IPC exposes preparation, approval, per-step approval, pause, resume, cancel, and authoritative progress. React shows operations before approval, requires user-initiated focus restoration, and displays replay errors in a dialog.
- RPL-D10 uses the existing MIT/Apache-2.0 `windows-sys 0.61.2`. Its RemoteDesktop feature adds session notifications without a new package. Enigo 0.6.1 collapses zero and partial SendInput counts into a generic error and cannot identify a partial Click for cleanup. The approved adapter checks the exact native count and attempts one matching release only when Windows reports a partial down/up batch. All partial, failed and uncertain results stop replay. No action is retried.
- The worker verifies its own receiver's HWND, process and thread identity, foreground root and physical client geometry and DPI. Pointer actions require recorded client dimensions to match. The worker checks hit-test and cursor location, rejects held input, and permits only a single display. The Win32 absolute-motion normalization does not scale recorded client coordinates. Each synthetic pointer move and down/up pair has its own tag and expected shape. The receiver separately verifies the ordered tagged button or key messages.
- RPL-D09 allows interaction during plan and step approval, manual checkpoints, focus restoration and pause. During guarded dispatch, unexpected physical or synthetic input and target focus loss latch cancellation. Geometry or identity loss, Windows lock, suspend, detected monitoring failure and F10 cancel regardless of that phase. Native hooks pass ordinary input through. The latch cannot be reset. Focus restoration expires after ten seconds per approved executable step and a run has a five-minute limit.

## Verification

| Check | Result |
| --- | --- |
| Workspace Rust and isolated core tests | PASS, 101 workspace and 54 isolated core tests |
| Formatting, warnings-denied Clippy, architecture boundaries | PASS |
| Node frontend regressions, Edge confirmation and TypeScript/Vite | PASS, 14 Node tests and Edge dialog regression |
| Offline x64 Windows Tauri debug build and Git whitespace check | PASS |
| Controlled receiver with genuine Win32 input | PASS, exact normal click/F8 counts and separate emergency-stop latch scenario |
| User Windows 11 integrated desktop acceptance and physical F10 | Pending |

Native tests compare both replay-tagged counts and all received client left-down/F8-down counts against the baseline. Expected normal delivery is exactly one click and one F8. The emergency-stop latch scenario submits one click, trips the production latch and verifies no subsequent F8. This automated scenario does not simulate or claim a physical F10 keypress. Partial-count tests use mock submissions and confirm that only the release is attempted after a count of one. The cross-process test holds the desktop mutex and checks another process is refused. Mock intervention tests cover every category and tagged event matching.

## Windows 11 acceptance

Use a standard-user PowerShell in the repository root. Run `Start-Process .\target\debug\showhow-app.exe`. Record an unmodified F8 in a harmless synthetic window, stop, and optionally add a manual step in the editor. Open Replay, prepare the controlled receiver plan, approve it, and approve only the displayed step. Switch focus to the dedicated controlled receiver and release input. Check step progress, repeat with a saved or imported workflow, and verify each requires a new plan and step approval. A workflow containing right-click or scroll must show the blocked operation and refuse approval.

Before approving another step, exercise pause, resume, manual checkpoints and ordinary input in other windows. They must produce no ShowHow injection. While a run owns the receiver, try a conflicting recording or saved workflow operation. Resize or close the receiver, lock the session, or suspend and restore Windows in separate tests. Verify the run stops and never resumes automatically.

For the exact physical F10 retest, use the x64 MSVC developer shell:

```powershell
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
$env:SHOWHOW_TEST_PHYSICAL_F10 = '1'
cargo test --workspace --locked --offline live_controlled_receiver_exact_counts -- --ignored --nocapture
Remove-Item Env:SHOWHOW_TEST_PHYSICAL_F10
```

The native test has no WebView. Focus its synthetic receiver if Windows requires it. After the first click, press physical F10 within 20 seconds. The test must pass with exactly one additional client click and zero F8, and the fixture must close. Repeat controlled tests for focus change and each intervention near dispatch. Intervention should pass through to its intended recipient, leave no later replay events, and require a fresh plan after cancellation. Any additional unexplained input or off-target delivery blocks acceptance.

## Residual limitations

- Foreground, hit-test, input-state and latch checks are separate from SendInput. An event can be accepted in the interval, and input already accepted by Windows cannot be recalled. Release-only cleanup is best effort and still uses the desktop input stream.
- Low-level hooks may be removed silently. Requiring observed synthetic events detects a missing hook on delivery, after native submission. Session and suspend detection relies on Windows notification delivery. Tags correlate events and can be imitated by another local process.
- No external app selection, multiple-monitor replay, coordinate scaling, or extended action set is enabled. The controlled receiver is created by ShowHow after plan approval. A left-click plan recorded at a different client size fails closed.
- User desktop acceptance, physical F10, live lock/suspend and comprehensive interference timing checks still need independent confirmation.

## Report migration

Canonical Markdown reports now live under `docs/review-artifacts/YYYY-MM-DD/`. Historical capture versions with different evidence are retained as pre-acceptance snapshots. ZIPs remain ignored. The previous core-checkpoint ZIP remains separate from this review build.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.
