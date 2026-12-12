# UX-001-FIX2 implementation report

2026-12-10 · feature/workflow-replay

UX-001 and UX-001-FIX acceptance is user-confirmed, including Library persistence after restart. FIX2 is pending independent review. RPL-001 remains unaccepted.

HEAD and accepted main were verified at c8773f21d7d4263bf96c77aecafc3d198afa32f4, tagged milestone/cap-001-indicator-capture-fix. The existing uncommitted workspace is preserved.

The six views retain one prominent page heading. Library supports the four requested sort orders alongside search. Date sorting uses the saved record file modification time from Rust, independent of stored revision and frontend load time. Missing timestamps sort last in date orders. The saved workflow JSON is unchanged. Explicit Save All Changes shows one Changes applied notice with OK. Save Workflow keeps its separate disk-save notice.

## Desktop launch

From the repository root run Start-Process .\target\ux-verification\debug\showhow-app.exe. Use one active display, a standard Windows 11 account, and only harmless synthetic workflows. Keep unmodified F9 for recording stop and F10 for replay emergency stop. Replay remains confined to ShowHow's controlled receiver.

## UX and remaining RPL-001 acceptance, two tests at a time

### Pair 1 — UX sorting and save notices

1. Record a harmless F8 step with screenshots disabled. Press F9 and enter a unique title in Editor. Click Save All Changes, verify Changes applied, and dismiss with OK. Click Save Workflow, verify Workflow saved, dismiss with OK. Repeat for a second title. In Library confirm newest first, oldest first, Name A-Z, and Name Z-A. Search for one title, clear the search, and Refresh library. Verify ordering still follows the selected choice.
2. Close and relaunch. Verify both titles remain. Open the older workflow with Open Workflow; if prompted resolve Save/Discard/Cancel, and verify success lands in Editor. Edit its title, Save All Changes and OK, then Save Workflow and OK. In Library verify the same record moves to newest first. Cancel Delete first and verify no change. Then confirm deletion of a clean saved record and verify the other row remains.

### Pair 2 — TC01B retest and approval lifecycle

3. Open the saved two-F8 workflow or record two unmodified F8 events in a harmless external window and stop with F9. For newly edited text, click Save All Changes and OK. For the persisted case, also Save Workflow and OK, restart, then Open Workflow. In Replay choose Prepare for controlled receiver, Review plan approval, then Continue. Approve each step separately with Approve this input. Focus the controlled receiver within ten seconds each time and release all input. Expect Replay complete after two approvals.
4. Prepare another plan. Cancel the plan approval dialog and verify no receiver input. Start a fresh approved plan and pause before dispatch. Resume and verify a new step approval is required. A draft containing right-click or wheel input must block plan approval. Manual checkpoints must advance without native input.

### Pair 3 — Emergency stop and display safety

5. Approve the first step of a two-step plan, focus the receiver, and press F10 before approving the second. Expect Replay stopped with the F10 reason and no second action. Return to Editor and Save Workflow, then OK, to verify the replay reservation was released. Separately rerun the physical F10 exact-count procedure in the original RPL-001 report.
6. With a fresh plan waiting or paused, change resolution, scale or monitor topology, including a case where the receiver bounds remain unchanged. Expect cancellation and no resume when the original setting is restored. Use a fresh plan for each case.

### Pair 4 — Intervention and resource cleanup

7. Run the controlled dispatch-gate cases in the FIX report with move, click, wheel, key and external input in separate runs. Expect terminal cancellation, user input passed through and no later replay input. Repeat with normal focus restoration and no intervention to establish the control case.
8. While a replay owns the receiver, attempt recording or a conflicting Library operation and verify it is blocked. Separately resize or close the receiver and exercise session lock or suspend. Expect terminal cancellation and fresh approval after recovery. Any unexplained extra event or off-target delivery blocks acceptance.

Historical native and intervention instructions: [RPL-001](../2026-12-08/RPL-001_IMPLEMENTATION_REPORT.md), [RPL-001-FIX](../2026-12-08/RPL-001-FIX_IMPLEMENTATION_REPORT.md).

## Verification results

Locked offline workspace tests and isolated core tests, rustfmt, Clippy with warnings denied, crate boundaries, 16 Node tests, Edge dialog regression, frontend build and the locked offline Windows build passed. The actual WebView fixture verified one heading per page and captured both requested sizes. The integrated Save All Changes, disk save, open and delete regression passed on an isolated rerun after an initial receiver focus timeout. The timeout is retained as evidence and does not establish user replay acceptance.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.
