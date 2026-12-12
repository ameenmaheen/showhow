# RPL-001-FIX implementation report

**2026-12-08 · feature/workflow-replay · ready for independent review**

## Correction

RPL-001 checked receiver geometry and monitor count. It could miss a desktop resolution, topology or DPI change that left the receiver's client rectangle unchanged. FIX captures one active display path as part of native receiver initialization. The snapshot records source and target adapter/endpoint IDs, desktop and signal dimensions, DPI, rotation, scaling, refresh rate and output technology. The adapter rejects an unreadable configuration, multiple active paths, or a mapping that disagrees with physical desktop metrics. It compares the full configuration immediately before normal native movement and down/up submission, and polls every 100 ms while pumping input messages. Absolute pointer normalization uses the validated baseline dimensions.

The receiver latches cancellation on display, DPI, settings and device-change notifications even if its geometry has not moved. Settings and device notifications conservatively cause cancellation when Windows supplies no specific display detail. F10, intervention checks, exact receipt counts and release-only cleanup after a partial submission remain in effect. Replaying after cancellation requires fresh approval.

The existing windows-sys 0.61.2 dependency enables the Devices Display API feature. There are no version or lockfile changes. RPL-D01 through RPL-D10 and the Day 1 evidence are preserved.

## Verification

| Check | Result |
| --- | --- |
| Formatting and Git diff whitespace | PASS |
| Locked offline workspace and isolated core tests | PASS, 102 workspace and 54 isolated core |
| Clippy with warnings denied and workspace boundary validation | PASS |
| Frontend Node regressions, Edge dialog and TypeScript/Vite build | PASS, 14 Node tests and Edge dialog regression |
| Locked offline Windows x64 MSVC Tauri debug build | PASS |
| Live controlled receiver | PASS, display notifications without geometry change, exact click/F8 counts, stop latch after one click, and unexpected synthetic pointer input at the dispatch gate |
| Physical intervention, real display-setting changes and physical F10 | Pending interactive acceptance |

The display notification probe sends messages to the fixture only. It does not change the desktop settings. The synthetic intervention probe uses the same native monitor phase as dispatch and intentionally pauses before the approved input would be submitted. It verifies that cancellation denies the F8 attempt and the receiver counts zero replay F8 presses.

## Windows 11 acceptance

Use PowerShell from the repository root in the x64 MSVC developer environment.

```powershell
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
cargo test --workspace --locked --offline live_display_notifications_cancel_unchanged_receiver -- --ignored --nocapture

$env:SHOWHOW_TEST_REPLAY_INTERVENTION = 'external'
cargo test --workspace --locked --offline live_unexpected_input_latches_before_submission -- --ignored --nocapture
Remove-Item Env:SHOWHOW_TEST_REPLAY_INTERVENTION

Start-Process .\target\debug\showhow-app.exe
```

For physical input, rerun `live_unexpected_input_latches_before_submission` separately with `SHOWHOW_TEST_REPLAY_INTERVENTION` set to `move`, `click`, `wheel` and `key`. Focus the fixture if required. For click or wheel, place the pointer inside the client area during the two-second preparation period. Leave the pointer still until `DISPATCH GATE ARMED` appears. Then perform only the named intervention within 15 seconds. Use a harmless key such as Space in the key case. The test requires the first unexpected hook event to match the scenario, zero replay F8 presses, and no attempted continuation. The fixture passes normal user input through.

In the app, create a harmless F8 workflow and approve replay into the controlled receiver. While waiting or paused, separately change display resolution, scale, or active monitor topology using Windows Settings. Avoid intentionally resizing or moving the receiver. Each change must stop replay and prevent further input, even if the receiver client bounds stay the same. Returning to the previous configuration must not resume the run. Restore settings and prepare a fresh plan between cases. The physical F10 procedure remains in the [original replay report](RPL-001_IMPLEMENTATION_REPORT.md).

## Limits and follow-up

Display queries and Win32 input submission are separate operations. Cancellation cannot recall events already accepted by Windows. A configuration change that occurs and reverts between polls can be detected only if Windows delivers a notification. Hook tags are correlation metadata. Failed or ambiguous queries and detectable monitoring errors stop replay. Replay remains limited to the controlled receiver. Broader application replay is outstanding, and UX-001 is the immediate next development priority.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: TC01A, the corrected TC01B retest, and TC03 through TC12 passed. The accepted results include physical F10 with exactly one additional click and zero F8 events, manual checkpoints, intervention tests and resource cleanup. Earlier failed attempts remain recorded as historical evidence.

Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work.
