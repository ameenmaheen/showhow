# RPL-002B qualified external left-click replay

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Implementation

- The existing Excel profile can replay individually approved left-clicks. The plan previews the client pixel. Missing or incompatible qualification keeps the click as a manual checkpoint. Right-click, scroll and invalid actions stay blocked.
- Unmodified recorded clicks on the qualified focused worksheet can carry `point.qualification` with `profile`, window `dpi` and `systemDpi`. The same point carries the client dimensions and physical coordinate space. Profile checks run before listener activation, and native callbacks use bounded event-time window and DPI queries.
- Preparation compares the recorded dimensions and both DPI values to the selected target. The worker independently resolves the current client origin, checks bounds and matches the exact focused worksheet hit. It checks target identity, geometry, DPI, display topology, held inputs and cancellation before both tagged pointer movement and click submission.
- External replay waits for both tagged button edges and user confirmation. It retains individual approval, F10, the existing intervention latch, desktop exclusion, exact controlled-receiver receipts and release-only partial cleanup. There are no retries.
- Saved workflow and portable formats still read prior records. Qualification is optional and cannot authorize replay. Older strict readers may reject a new record containing this field. No dependencies, lockfiles, Day 1 evidence or approved ADRs changed.

## Verification

| Check | Result |
| --- | --- |
| Locked offline workspace | 113 passed, 10 opt-in tests excluded from the default run |
| Locked offline isolated core | 59 passed |
| Node frontend regressions | 17 passed |
| Formatting, Clippy with warnings denied, crate boundaries | PASS |
| TypeScript/Vite and locked offline Windows debug build | PASS |
| Blank Excel workbook through the integrated app | Pending Windows desktop acceptance |
| Independent source review | Pending |

Automated tests cover qualified and legacy saved and portable round trips, unfamiliar profile fallback, exact coordinate and bounds mapping, window and system DPI mismatch, stale approval and F10 preventing outcome confirmation. The live fixture exercises exact receiver counts in a separate test process. It substitutes a harmless fixture window for the Excel hit-test target, so it supplies native delivery measurements separately from Excel qualification.

## Desktop acceptance

Launch as a standard user on a single active display. Close the previous ShowHow build and open one blank workbook in desktop Excel. Use a regular worksheet with no dialogs, scripts, or real data.

```powershell
Start-Process .\target\ux-verification\debug\showhow-app.exe
```

### Batch 1

1. **Record and replay a worksheet click.** Select an initial cell in Excel. In ShowHow Record, select the Excel window and choose **Start recording**. Switch back to the already focused worksheet, click a different blank cell once without modifiers, then use F9. In Replay, choose **Find external windows**, the single **Microsoft Excel** window, **Prepare for Microsoft Excel**, **Review plan approval**, and **Continue**. The preview should identify one executable left-click and its client pixel. Before approving the click, select a different blank cell in Excel, then return to ShowHow. Choose **Approve this input**, switch back using the taskbar or Alt+Tab, and release all inputs. The recorded cell should be selected once. Return to ShowHow and verify **Input submitted and observed**, then choose **Confirm outcome**.
2. **Saved, imported and legacy.** Save with **Save Workflow**, reopen the Library entry, and prepare again. Export and reimport the synthetic workflow with **Export .showhow** and **Import .showhow**. Each requires a new target selection and fresh approvals. A workflow recorded before qualification, or an ordinary non-Excel click, must show a **Manual checkpoint**. Right-click and scroll must remain blocked.

### Batch 2

3. **Mismatch and wrong hit.** Resize Excel before preparing and verify the click becomes manual. Restore the previous size, prepare again, start the run, then resize and verify cancellation without a click. Repeat with a ribbon, modal dialog or another harmless foreground window intercepting the selected point. Expect a mismatch or focus timeout and no external button submission. Repeat after changing display DPI if practical and restore the original settings afterward.
4. **Uncertain outcome and emergency stop.** Use a two-click recording. Stop the first observed action with **Outcome uncertain — stop**, and verify the next click does not execute. Repeat and press physical F10 while the first outcome awaits confirmation. Verify cancellation and no second click. Then start a new recording to verify desktop ownership was released.

## Limitations

Matching client geometry and DPI do not identify a cell or prove workbook layout. The operator confirms the effect in the qualified blank workbook. Hook observations cannot prove receipt in Excel. Foreground and hit-testing can race with native dispatch, and input Windows already accepted cannot be recalled. Find-dialog behavior remains unqualified. The Windows scope remains the existing single-monitor Excel worksheet profile. Coordinate scaling, external right-click, scroll and wider application support remain out of scope.

### Live fixture result

The first native fixture attempt exposed a false assumption that window and system DPI must be equal. The implementation now compares each live DPI to its recorded counterpart, which also preserves changes in either value as a mismatch. Two later live runs timed out waiting for the fixture to become foreground. No click or F8 was submitted, and the receiver counted zero input. The exact-count assertion therefore did not pass. The chained native F8 and controlled-receiver reruns did not execute. The standard automated suite includes the existing controlled-receiver logic tests.

To retest the click fixture from an x64 Native Tools PowerShell:

```powershell
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target/ux-verification'
cargo test -p showhow-platform --locked --offline live_external_click_fixture_exact_counts -- --ignored --nocapture
```

Focus the newly opened controlled receiver by its title bar or taskbar, then release all input. Expect one left-button down, one left-button release and zero F8 in the separate process. A foreground timeout remains a failed run. Repeat the existing controlled receiver normal and physical F10 checks before milestone closure.
