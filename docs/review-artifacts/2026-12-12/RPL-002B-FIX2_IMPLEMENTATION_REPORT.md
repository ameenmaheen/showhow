# RPL-002B-FIX2 tagged pointer diagnostics

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Finding

The user reported that Excel TC01 still stopped with `unexpected_synthetic_input`. In the prior build, a wrong or missing tag, wrong pixel, incorrect edge and unrelated synthetic input all produced that code. The historical report cannot determine which event failed.

The Windows native fixture exercised nine off-center click points on the current 1920×1080, 60 Hz display at 96 window DPI and 96 system DPI. The points were (67,248), (121,255), (174,289), (233,326), (293,363), (373,392), (453,415), (532,426) and (652,441) in physical screen pixels. The existing normalization reached every exact point and yielded nine button-downs, nine releases and zero F8. No coordinate rounding failure was reproduced under this configuration. The fixture uses a separate harmless process with its own client counters. The original integrated Excel failure remains open for retest.

## Correction

| Diagnostic | Meaning |
| --- | --- |
| `synthetic_tag_missing` | An expected synthetic stage was active and the observed tag was zero. |
| `synthetic_tag_mismatch` | An expected stage was active and the observed nonzero tag differed. The event could come from another injector. |
| `synthetic_pointer_mismatch` | The active movement tag matched, but the hook reported a different pixel. |
| `synthetic_edge_mismatch` | The expected or recently consumed movement tag matched, but the edge was wrong, duplicate or out of order. |
| `unexpected_synthetic_input` | A synthetic event arrived while dispatch was armed and there was no active expectation. |

Unrelated or mismatched input still cancels. The diagnostics expose categories only. No tag values, coordinates or raw keystrokes are retained in the production errors. The integer normalization formula is unchanged, and a pure test checks its exact pixel bucket across representative dimensions. Native replay still requires both a matching movement hook and exact `GetCursorPos` result, then checks the selected target and worksheet hit again before button submission. No coordinate tolerance, retry or automatic approval was added. Physical F10 and the quiet handoff remain active.

## Excel retest

Close previous ShowHow builds and launch the updated debug executable from the repository root:

```powershell
Start-Process .\target\debug\showhow-app.exe
```

1. Open one blank Excel workbook on one active display. Record three unmodified clicks on distinct blank cells away from the worksheet center. Keep the workbook size, zoom, scroll and DPI unchanged.
2. Prepare the Excel replay plan and approve it. Approve one click, Alt+Tab to Excel, release all inputs and leave the pointer still. Verify the expected cell was selected once, then confirm the outcome in ShowHow. Repeat separately for each click.
3. If replay stops, record the exact bracketed code, whether the pointer moved, and whether the cell selection changed. Record the resolution and scaling if different from the fixture configuration. Replay must stop without submitting additional actions.

The foreground-to-dispatch race and the inability to recall accepted Windows input remain. Hook observations do not prove Excel receipt or cell selection.

## Verification

- Locked offline workspace regressions: 117 passed, 10 opt-in tests excluded from the default run.
- Locked offline isolated core: 61 passed. Node regressions: 17 passed.
- Formatting, Clippy with warnings denied, workspace architecture checks, TypeScript/Vite and offline Windows debug build: PASS.
- Final native external click fixture: PASS. Nine distinct off-center positions, nine button-downs, nine button-up events, and zero F8.
- Corrected Excel TC01: pending. No underlying production tag or coordinate failure was confirmed from the historical code.
- Live armed-dispatch unrelated synthetic intervention: PASS. No subsequent F8 was submitted.
