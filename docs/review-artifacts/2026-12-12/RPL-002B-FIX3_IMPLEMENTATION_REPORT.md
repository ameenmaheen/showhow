# RPL-002B-FIX3 Windows replay tag transport

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Root cause and reproduction

FIX2 TC01 stopped after the user's Excel focus handoff with `synthetic_tag_mismatch`. The original app seeded tags with a pointer-width value derived from a UUID. The earlier native fixture used a small seed. Repeating it with a 64-bit seed moved the pointer to the exact requested pixel and stopped before the click pair.

Reproduced again through the bundled ShowHow Replay page, its production IPC and a disposable blank worksheet in the installed Excel. The older generator stopped **during pointer movement**. The rejected tag matched only the low 32 bits, and the selected cell stayed A1. A second negative run with the pointer already on the requested point stopped **during the click pair** for the same low-bit-only match. In that run Excel selected D8 before ShowHow stopped. The engine cannot recall an accepted click. Neither run indicates a mismatch during pre-submission focus handoff.

The Win32 structures expose pointer-sized extra information. On the tested input path, the high bits of the submitted wide tag did not survive to the low-level mouse hook. These controlled observations explain the reproduced failures. They cannot identify every possible unrelated event with the historical generic code. [MOUSEINPUT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-mouseinput) · [MSLLHOOKSTRUCT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-msllhookstruct)

## Correction

- Generate positive 31-bit tags, starting from a randomized 30-bit seed. Each stage increments once. Exhaustion fails closed. The hook and controlled receiver still require exact full-tag and edge matches. A low-bit-only match remains a mismatch.
- Attach a bounded stage to the original synthetic failure code. The message distinguishes pre-submission, pointer movement, click preparation, click pair and keyboard pair. It can describe a rejected low-bit-only match without emitting either tag. No raw hook payloads are logged.
- Retain quiet focus handoff, target and worksheet hit-testing, cursor verification, F10, individual approval, outcome confirmation, bounded cleanup and no-retry behavior.
- Exercise the wide seed with the existing native exact-count fixture. Add a core regression for rejection of a truncated tag and a real Tauri-to-Excel regression through the local Replay controls.

## Integrated retest

The corrected generator reached outcome confirmation with the real Excel workbook and changed the selection from A1 to another blank cell. The paired off-center run selected H8 after the negative movement run left A1 unchanged. One earlier corrected probe selected D8 but stopped with a separate `synthetic_edge_mismatch` during the click pair. That unexpected edge did not recur in the paired corrected run. Exact-edge enforcement remains active. These are automated, controlled workbook checks. User Windows desktop acceptance remains pending.

For the remaining desktop check, close earlier ShowHow builds and run:

```powershell
Start-Process .\target\debug\showhow-app.exe
```

Use one blank Excel workbook on one active display. Record an off-center worksheet click, restore focus with Alt+Tab after approving the replay step, release all inputs, and verify the intended cell is selected once before confirming the result. Repeat with the pointer initially on the target. If a run stops, record the bracketed code, the stage from the message, and whether the cell changed. Never approve the action again as an automatic retry.

The opt-in integrated test is `live_tauri_external_excel_click_handoff`. Build the frontend and run `cargo test -p showhow-app --features custom-protocol --locked --offline live_tauri_external_excel_click_handoff -- --ignored --nocapture` from x64 Native Tools PowerShell. Before starting, create a fresh disposable Excel workbook, select A1, and pass its HWND as `SHOWHOW_TEST_BLANK_EXCEL_HWND`. The test uses normal foreground activation only for its nominated workbook. Set `SHOWHOW_TEST_MANUAL_FOCUS=1` to switch physically. Recheck the selected cell and close the workbook without saving.

## Final automated verification

- Locked offline workspace: 118 passed, 11 opt-in tests excluded from the default run.
- Locked offline isolated core: 62 passed. Node regressions: 17 passed.
- Formatting, Clippy with warnings denied, workspace boundaries, TypeScript/Vite, locked offline Windows debug build, and Git whitespace checks passed.
- Live fixture with a wide source seed: nine exact off-center clicks, nine button-downs, nine releases and zero F8. An unrelated injected event in armed dispatch still canceled before F8.
- Day 1 spike, feasibility report and dependency lockfiles are unchanged.
- A final repeated integrated probe reached focus handoff, but Windows declined the test foreground request. It timed out before submission and the selection stayed A1. The earlier paired corrected probe reached outcome confirmation. Manual Alt+Tab desktop acceptance remains pending.
