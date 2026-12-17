# RPL-002B-FIX TC01 Alt+Tab handoff

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Findings

The user reproduced two Excel stops after approving a qualified click and restoring focus with Alt+Tab. Both reported the original `unexpected_input` reason. Neither produced visible pointer movement or cell selection. That code combined physical keyboard, pointer motion, mouse button, wheel and unmatched synthetic events. The original first event cannot be recovered from the reported evidence.

Source inspection confirmed a timing defect consistent with the observation. The readiness timer checked foreground and sampled held inputs. It ignored hook activity, and the adapter changed to Dispatching before its pre-submission message pump. A delayed release or another pending handoff event could therefore trip the dispatch latch before the first native submission. The deterministic regression exercises this release ordering. It does not attribute either historical stop to a specific key or input category.

## Correction

- The native monitor owns the 250 ms quiet interval. Recent hook activity or loss of readiness resets it. A foreground WinEvent hook also resets the interval on foreground loss and preserves dispatch cancellation on focus changes.
- The final guard pumps pending work while interactive. The first native submission changes the phase only after final target, held-input, quiet-interval and cancellation checks. An unstable final handoff reports `replay_handoff_unstable` before submitting. After dispatch begins, unexpected input still cancels through pointer movement, click and observation. Physical F10 remains active throughout.
- The first input fault now reports one bounded category: `unexpected_keyboard`, `unexpected_mouse_move`, `unexpected_mouse_button`, `unexpected_mouse_wheel` or `unexpected_synthetic_input`. No raw key codes, coordinates or input contents are recorded in the diagnostics.
- The separate-process receiver displays focus and input-release instructions. The test allows 90 seconds for handoff, identifies whether foreground and released-input readiness were reached, and retains exact counts of one down, one up and zero F8.
- Target identity, worksheet hit-testing, DPI, geometry, held-input rejection, native tags, individual approval, outcome confirmation and one-attempt behavior remain in force.

## Verification

| Check | Result |
| --- | --- |
| Locked offline workspace tests | 115 passed, 10 opt-in tests excluded from the default run |
| Locked offline isolated core | 60 passed |
| Node frontend regression tests | 17 passed |
| Formatting, Clippy with warnings denied, workspace boundaries | PASS |
| TypeScript/Vite and locked offline Windows debug build | PASS |
| Live separate-process external click fixture | PASS. Exactly one button-down, one button-up and zero F8. |
| Corrected integrated Excel Alt+Tab sequence | Pending user desktop retest |

## Windows retest

Close any previously running ShowHow build and launch the rebuilt executable:

```powershell
Start-Process .\target\ux-verification\debug\showhow-app.exe
```

1. Open one blank Excel workbook on a single active display. Record one plain worksheet click, then stop with F9. Prepare and approve the Excel plan as in the RPL-002B report. Verify the step preview shows an executable client-pixel click.
2. Choose **Approve this input**, Alt+Tab to the already focused worksheet, and release all keys and buttons. Leave the pointer still. Expect one selection change after the quiet interval, then **Input submitted and observed** in ShowHow. Check the selected cell before choosing **Confirm outcome**.
3. Repeat with a brief held Alt during handoff. The click must wait for release and fresh quiet time. Repeat separately with physical F10 during handoff and verify cancellation without submission. If any run stops unexpectedly, record the bracketed reason and whether movement or selection occurred.

The native foreground check and Windows submission remain separate operations. Windows may deliver input already accepted, and hook observation cannot establish Excel receipt or cell selection. General application replay remains outside scope.

### Additional live regressions

- Unrelated synthetic input at the armed dispatch gate: PASS. The latch canceled before replay submission, and the receiver observed zero replay F8.
- Separate-process external F8: PASS. Exactly one F8 and zero button-down/up events.
- Controlled receiver stop-latch probe: PASS. Exactly one click and zero subsequent F8. This probe used the test latch and did not synthesize or test a physical F10.
