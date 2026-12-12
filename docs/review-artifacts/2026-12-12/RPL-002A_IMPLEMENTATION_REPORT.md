# RPL-002A attended external application replay

Date: 2026-12-12
Branch: feature/external-application-replay
Baseline: 145c389be6893d61018f07a73a6ff8d888d4dbf2

## Implementation

- Added generation-scoped external discovery and selection. The initial profile admits an unambiguous standard-user desktop Excel workbook window from the Office16 installation path on the Windows system drive. The worker requires worksheet focus before dispatch. No window titles, process paths or native handles are sent over IPC.
- Bound the resolved target to the prepared plan. Approval revalidates the catalog selection and workflow revision. Worker startup revalidates identity and retains a process handle. A WinEvent hook watches window destruction, and the worker continues to validate client origin, size, DPI and active display topology.
- Preserved exact tagged receipts for the controlled receiver. External F8 waits for exact Windows submission and both tagged hook edges, then waits for a separate, one-use outcome token. Confirmation advances the plan without sending input. Pause retires the token. Uncertainty or cancellation stops the run without retry.
- Converted external left-clicks into documentation-only checkpoints. Right-clicks, scroll and invalid coordinates remain blocked. Original, saved and imported workflows share the same revision and approval policy. No storage format or dependency changes.
- Added Replay target selection and outcome controls. The shared toolbar keeps Stop available during focus handoff and confirmation. The desktop lease, first-fault latch, F10, target and display checks and release-only partial cleanup remain in effect.

## Verification

| Check | Result |
| --- | --- |
| Formatting and Clippy with warnings denied | PASS |
| Locked offline workspace tests | 109 passed, 9 opt-in tests skipped |
| Locked offline isolated core tests | 58 passed |
| Workspace architecture boundaries | PASS |
| Node regressions and Edge dialog checks | 17 passed, Edge PASS |
| TypeScript/Vite and locked offline Tauri debug build | PASS |
| Separate-process native external fixture (opt-in) | PASS. One F8 down, zero clicks, target-loss cancellation and desktop lease release. The fixture selection is compiled only into tests. |
| Standard-user Excel qualification | Excel installation verified locally. Integrated outcome acceptance pending. |
| Day 1 evidence and existing ADRs | Preserved. Only approved RPL2 decisions appended. |

Excel F8 toggles Extend Selection. This is harmless and visible in a blank worksheet with the Cell Mode status indicator enabled. Pressing F8 again reverses the state. [Microsoft Excel keyboard shortcuts](https://support.microsoft.com/en-us/accessibility/excel/keyboard-shortcuts-in-excel) · [Excel status bar options](https://support.microsoft.com/en-gb/excel/excel-status-bar-options)

## Desktop acceptance

Run from the repository root as a standard Windows user on a single active display.

```powershell
Start-Process .\target\debug\showhow-app.exe
```

Open one blank workbook in desktop Excel. Select a cell and make sure the status bar shows Cell Mode. Enable it from the status-bar context menu if necessary. Verify Extend Selection starts off. Use only synthetic data. Keep other Excel workbook windows closed.

### Batch 1

1. **Original recording.** In Record, choose a harmless window, start recording, focus that window, press F8 once and stop with F9. In Replay, select **Find external windows**, choose **Microsoft Excel (single workbook window)**, then **Prepare for Microsoft Excel**, **Review plan approval**, and **Continue**. Choose **Approve this input**, switch back to the already-selected worksheet and release all input. Verify Extend Selection turns on once. Return to ShowHow and verify **Input submitted and observed**. Choose **Confirm outcome** and verify completion. Reset Extend Selection manually before the next case.
2. **Saved workflow.** In Editor, choose **Save All Changes** and acknowledge the notice if text was edited, then **Save Workflow** and **OK**. Open that entry in Library. Prepare and approve a fresh Excel plan and confirm the observed outcome. Verify opening the saved workflow never starts input by itself.

### Batch 2

3. **Imported workflow and checkpoints.** Use **Export .showhow** in Editor to export the synthetic workflow, then choose **Import .showhow**. Complete the import review and resolve any pending work. A fresh target and approvals are required. If the workflow contains a left-click, verify it appears as a **Manual checkpoint** and continuing it sends no click. Verify right-click or scroll blocks plan approval.
4. **Stale selection and replacement.** Discover Excel, prepare a plan, then close and reopen the blank workbook before approving. The old plan must be rejected. Refresh and prepare again, approve the plan, then close the target during a running session. Expect a terminal stop and no further input. With two Excel workbook windows open, the external profile must be unavailable.

### Batch 3

5. **Uncertain outcome and physical stop.** For a two-F8 workflow, approve the first action and wait for the observed state. Choose **Outcome uncertain — stop**. Verify no second F8. Repeat and press physical F10 while the Excel window is foreground and the first outcome is pending. Verify the stop reason is F10 and the second F8 is never submitted.
6. **Pause, focus and cleanup.** Pause while waiting for confirmation and verify no additional input. Resume and confirm the first outcome once. Approve the next step but keep focus in an unrelated harmless window. Verify bounded focus timeout with no off-target input. Verify a fresh recording can start after cleanup and that native close releases the session.

### Batch 4

7. **Intervention during dispatch.** Repeat the controlled-receiver intervention cases from the test specification. Exercise target or display change and unexpected physical or synthetic input. In the Excel handoff, hold a modifier or give focus to a modal pane. Verify the input is never submitted until the qualified context is restored, or the run stops or expires. Confirm no unexplained extra events.
8. **Desktop ownership and shutdown.** With an Excel run waiting for confirmation, try starting a recording from a second ShowHow instance. Verify exclusion. Close the replaying app through its approved close flow, then verify the second instance can record and no replay worker remains.

## Limitations and release gate

External hook observation cannot prove app receipt or effect. Human confirmation is required. Focus or other input can change between verification and native submission, and Windows cannot recall accepted input. Window-destruction notifications are asynchronous, so same-process window reuse remains a residual concern. Excel configuration, workbook mode and add-ins can affect F8. Use the qualified worksheet context only. Do not release this profile until ordinary-app desktop qualification passes. The controlled receiver remains independently available. RPL-002B, external click injection and adaptive replay are deferred.

### Live controlled-receiver rerun

The additional opt-in native controlled-receiver attempt timed out before dispatch because Windows did not give its window foreground focus (`receiver foreground: false`). The chained stop-latch attempt did not run at that checkpoint. The locked workspace regressions passed, and the separate-process external fixture passed on the same host. The later acceptance and closure results below supersede that checkpoint.

## Acceptance evidence

Independent source review passed. The user confirmed Windows 11 TC01?TC08 passed, including normal controlled-receiver replay and physical F10 exact counts.

The original TC07C run submitted F8 while the Find dialog was visible. Actual worksheet focus was unconfirmed. The Format Cells dialog retest passed with cancellation reason `geometry_change`. This evidence leaves Find-dialog behavior unqualified.

External replay remains restricted to individually approved F8 in the qualified single-workbook Excel profile. The user confirms each effect. Hook observation cannot establish app receipt or the intended effect. Foreground verification and dispatch can race, and accepted Windows input cannot be recalled. External click injection remains deferred.

## Final verification

- Locked offline workspace: 109 passed, 9 opt-in tests excluded from the default run. Isolated core: 58 passed.
- Native stop-latch: PASS, exactly one click and zero F8 after the latch. This probe did not generate a physical F10.
- Native dispatch intervention: PASS, unrelated synthetic input latched cancellation before submission and no replay F8 was observed.
- Unsupported actions remain blocked by plan approval and the playback policy tests. External left-click remains a manual checkpoint.
- Formatting, Clippy with warnings denied, workspace boundaries, 17 Node regressions, TypeScript/Vite, locked offline Windows debug build, and Git whitespace checks passed.
- Existing ADRs and Day 1 evidence were verified against the accepted baseline.
