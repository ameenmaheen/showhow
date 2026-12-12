# RPL-001 TC05B retest and operation status

Date: 2026-12-12
Branch: feature/workflow-replay
Accepted main baseline: c8773f21d7d4263bf96c77aecafc3d198afa32f4

## User desktop evidence

UX-001-FIX2 all PASS. Replay TC03, TC04, TC05A and TC06 PASS. TC05B repeatedly failed. The original test first timed out waiting for foreground. A later attempt passed the click assertion and timed out waiting for F10. The final retest failed. The historical logs cannot distinguish a missing physical key event from other causes of the F10 timeout.

## Corrections

- The controlled receiver shows separate focus, physical F10 and final-count prompts. The focus and F10 waits are bounded at 90 seconds each. Diagnostics include foreground readiness and test-only hook-observed physical F10 counts.
- The physical retest requires a non-injected F10 down event and the first cancellation reason `f10`. The blocked next action is also checked against `f10`. The test verifies exactly one additional click and zero F8 deliveries. Production replay checks and input dispatch are unchanged.
- The shared toolbar uses one replay status poll and retains the last known active plan for the Stop replay control during transient IPC errors. A separate warning identifies stale status and points to the native stop shortcut. Recording session health now reflects the session IPC independently of draft and persistence reads.
- Active operation controls are available across all six pages. The toolbar uses semantic badges for active and terminal states, with save status scoped to Editor and Library. Pages without relevant status or controls omit the toolbar.

## Acceptance

See [TC05B instructions](../../08_TEST_SPECIFICATION.md#tc05b-physical-f10-retest-12-december-2026). Physical F10 and integrated visual acceptance of these changes remain pending. RPL-001 remains open. Existing monitoring limitations, the foreground-to-dispatch race and controlled-receiver restriction still apply.

## Automated verification

| Command or suite | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | 106 passed, 7 opt-in tests ignored |
| `cargo test -p showhow-core --locked --offline` | 55 passed |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| Node workflow text, replacement discard, intent, replay policy and library sorting regressions | 16 passed |
| `node scripts/test-confirmation-dialog.mjs` | PASS in Edge |
| TypeScript and Vite production build | PASS |
| Offline `npm.cmd run tauri -- build --debug --no-bundle` | PASS |
| `git diff --check` and Day 1 baseline comparison | PASS |

The existing executable under `target/ux-verification` was open and locked. The final application build used the repository's standard target directory. Launch the rebuilt app for the toolbar checks with `Start-Process .\target\debug\showhow-app.exe`. Close it before the native fixture retest.

No commits or ref changes were made. The review archive reflects the working tree, including untracked production source and reports.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.

User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.

### Closure regression run

PASS: formatting, 106 workspace Rust tests (7 opt-in tests skipped), 55 isolated core tests, Clippy with warnings denied, workspace boundaries, 16 Node regressions, Edge dialog checks, TypeScript/Vite and the locked offline Windows Tauri debug build. The desktop results above were confirmed separately by the user.
