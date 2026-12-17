# RPL-004 and UX-004 debug implementation review

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Security-patched dependency baseline: serde_json 1.0.157.

## Changes

- RPL-004 requests target activation after individual approval and input release. It makes one ordinary Windows request, only from the visible foreground ShowHow owner and with valid target geometry, display and stop state. It requests the reverse handoff only for external outcome confirmation, while the verified target still owns foreground. Alt+Tab remains the fallback. Manual checkpoints do not request activation or inject input. Quiet handoff, validation, exact delivery checks, no retry and native F10 remain in force. Windows can refuse both requests. [Windows foreground activation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow)
- UX-004 removes redundant Editor and Library panel headings and empty control spacing. Step numbers and instructions align independently. Replay keeps the action needing approval or confirmation above a bounded plan preview and shows fallback guidance at the handoff. Existing Editor toolbar, Library operations, sharing pages and click-marker implementation were reused.

## Verification

- **PASS**: 127 locked offline workspace tests, with 12 opt-in cases skipped by default. The first run hit a transient store_io in a Library deletion test. It passed on the full rerun with no storage code changes.
- **PASS**: Clippy with warnings denied, formatting, TypeScript/Vite, crate boundaries, 21 Node regressions and internal documentation links.
- **PASS**: Actual Tauri controlled-receiver workflow completed two approved F8 actions with the fixture manual focus helper disabled. The same fixture checked Library save, reopen and delete.
- **PASS**: Isolated Tauri UI fixture at 880×700 checked one heading per page, step navigation, Library search, name sorting, refresh, Import and Export navigation, and click-marker centering and visibility toggle on synthetic data.
- **PASS**: Tauri dev launched target/debug/showhow-app.exe. Windows accessibility reported a visible ShowHow window with rendered Home navigation.
- **NOT TESTED**: Actual Calculator or Excel activation, return focus for external outcomes, manual Alt+Tab fallback on this build, and a physical F10 desktop retest. The automated tests cover the fail-closed foreground and intervention policy.
- **PASS**: Historical security-patched setup SHA-256 remained f7fcda22afccf3c46fe0a43d87fa25e018bbf80a08e2dda3c29b259d587f63d3. Day 1 evidence is unchanged.

## Desktop acceptance

From the workspace after building the frontend, use the x64 MSVC environment and launch the existing debug app:

```powershell
$env:CARGO_HOME = "$PWD\.cargo-cache"
$env:CARGO_NET_OFFLINE = 'true'
npm.cmd run build
npm.cmd run tauri -- dev --no-watch --no-dev-server
```

1. Record or open a harmless qualified Calculator click. Prepare a fresh plan and approve one action. Release all input controls. If Windows leaves ShowHow foreground, use Alt+Tab. Verify the correct target receives one action after the quiet interval. Observe the result before confirming. If ShowHow does not return to the foreground automatically, Alt+Tab back. Use a fresh plan for physical F10 and target-mismatch checks.
2. Verify that Editor shows one page heading, aligned step numbers, and accessible Save Workflow, Save All Changes and Export controls. Open a captured click and toggle its highlight. In Library, check search, sorting and refresh. Open the Import and Export sidebar pages and verify the guidance and saved-record actions.

No release executable or NSIS installer was built for this task. The historical security-patched setup is unchanged.

## User acceptance

The user confirmed completion of all desktop acceptance tests and authorized building the final installer from this accepted source. The automated and untested observations above describe the earlier implementation review. Clean-machine installation of the final installer remains **NOT TESTED**. [Final release](SHOWHOW_0.1.0_FINAL_RELEASE.md)
