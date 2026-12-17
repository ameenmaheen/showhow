# RPL-002B-FIX4 mouse and keyboard approval investigation

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Reported desktop results

On FIX3 the user confirmed three clicks passed using Tab and Enter followed by Alt+Tab, mouse approval followed by Alt+Tab still failed, and physical F10 passed.

## Integrated reproduction

The opt-in test drove the actual bundled ShowHow Replay page and production IPC against a newly created, unsaved blank Excel workbook. It used native test-issued Enter or a native test-issued mouse click on the same approval button. For the Alt+Tab trials it used a Windows keyboard chord rather than DOM activation or a direct foreground call. The workbook was inspected and closed without saving. The automated probes used synthetic input for the approval and focus chord. They do not stand in for the user's physical peripherals.

| Handoff | Mouse | Keyboard |
| --- | --- | --- |
| Normal foreground request | 1 completed | 1 completed |
| Alt+Tab comparison, before diagnostics changed | 2 completed, 1 missing press, 1 focus timeout before submission | 1 completed, 2 missing presses, 1 foreground refusal before approval |

The mouse approval down and up were observed during the interactive stage. Their zero tags differed from the replay's active tag. The Alt+Tab input also arrived during handoff. After the quiet interval, the hook matched the replay's pointer movement. When the failure occurred, the first click-pair callback was a **button release with the exact active replay tag** and zero prior matched button edges. The same sequence occurred after keyboard approval. Windows reported the button pair submitted, and Excel changed the selected blank cell even though ShowHow stopped.

This identifies the immediate failure as a missing observed replay button-down during the click pair. It is distinct from a late click on the approval control, unrelated synthetic input, a tag mismatch or a pointer-coordinate mismatch. The evidence does not establish why the click's down callback failed to reach ShowHow after the task switch. A mouse-only cause did not reproduce in the integrated trials.

## Changes

- Added `synthetic_click_down_unobserved` when the exact tagged release arrives before the press. The error tells the operator that the click may already have reached the target. The latch remains set when the press arrives late.
- Added a debug-only opt-in trace of the most recent 48 categorical hook observations per attempt. It includes elapsed milliseconds, stage, coarse edge category, injected flag, tag relation and matched count. It stores no tag values, raw key codes, cursor coordinates or window content. Normal startup does not collect the trace.
- Added regressions covering a late approval-button release restarting the quiet interval, an unexpected release during armed dispatch and failure on a matching release without the press. The integrated Tauri test can now drive either approval method and a native test-only Alt+Tab chord.
- Left the dispatch sequence, 250 ms quiet interval, exact tag and edge checks, F10, individual approvals, target checks and no-retry behavior intact. There is no dispatch workaround for an unobserved press.

## Reproduce or capture a physical run

Close earlier ShowHow builds and keep one blank Excel workbook on one active display. Launch the rebuilt debug executable with trace capture:

```powershell
$env:SHOWHOW_TEST_APPROVAL_TRACE = '1'
& .\target\debug\showhow-app.exe 2>&1 | Tee-Object .\target\rpl-002b-fix4-handoff.log
Remove-Item Env:SHOWHOW_TEST_APPROVAL_TRACE
```

Record and approve a single Excel worksheet click. Compare one physical mouse approval with one Tab-and-Enter approval, each on a fresh plan. Alt+Tab to Excel after each approval. If stopped, capture the bracketed code, whether the selected cell changed and the relevant handoff trace line. If replay reports an unobserved press, the current action may already have happened. No additional replay input is sent.

The opt-in integrated test remains `live_tauri_external_excel_click_handoff`. It requires a known disposable workbook supplied by HWND and the bundled frontend. Use `SHOWHOW_TEST_NATIVE_APPROVAL=mouse` or `keyboard` and `SHOWHOW_TEST_NATIVE_ALT_TAB=1` to compare native activation modes. Use `SHOWHOW_TEST_MANUAL_FOCUS=1` without the automation chord for a physical handoff.

## Verification

- Locked offline Rust workspace: 120 passed, 11 opt-in tests excluded by default. Isolated core: 63 passed. Node regressions: 17 passed.
- Formatting, Clippy with warnings denied, workspace boundaries, TypeScript/Vite, locked offline Windows debug build, and Git whitespace checks passed.
- Separate-process native exact-count fixture passed: nine off-center clicks, nine presses, nine releases and zero F8.
- The integrated runs above reproduce the safety stop. Corrected-build physical desktop acceptance remains open.
- Final rebuilt diagnostic comparison: one integrated mouse Alt+Tab trial and one keyboard Alt+Tab trial passed. Both matched pointer, down and up exactly, and changed the selection in separate blank Excel workbooks. These successful individual runs do not resolve the intermittent missing press.
