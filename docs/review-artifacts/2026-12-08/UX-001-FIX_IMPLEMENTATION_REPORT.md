# UX-001-FIX implementation report

2026-12-08 · feature/workflow-replay · independent review pending

## Changes and findings

All six views use a light Segoe UI workspace, fixed navigation, an independent main scroller, and contextual editor actions. Save Workflow is available in Editor and Library. Save All Changes and Export PDF remain visible in the Editor toolbar. The package controls are grouped below the editing surface. Workflow description is labeled optional. Rust already supported blank descriptions, and the new tests verify clearing one and saving/reopening a workflow with no description.

Library uses structured rows with title, stored revision, Open and distinct Delete controls. An active search could hide a newly saved row, which was reproduced in the integrated visual fixture. Successful save now resets that filter. Listing previously decoded all stored images and regenerated previews before returning rows. It now validates the stored record and returns its metadata. Full PNG validation and preview generation still run when opening a workflow. This removes image processing from the listing path. The original user library contents and save failure were not independently reproduced.

A successful Open navigates to Editor after Rust confirms the disk load. Cancel and failure preserve the current view and draft. Informational save confirmations and errors use centered single-OK dialogs. Save/Discard/Cancel remains in force for decisions.

## Verification

- Locked offline Rust workspace and isolated core tests, formatting, Clippy, architecture boundaries, 15 Node tests, TypeScript/Vite and the locked offline Windows debug build passed. The debug build is under target/ux-verification/debug because the standard output executable was in use.
- The storage tests prove two first saves receive different IDs, an update preserves the ID and increments its revision, and a fresh repository reads both rows with a blank description.
- An actual Tauri fixture with three synthetic workflows ran at 880 × 700 and 1280 × 800. The second process read the same isolated library and asserted that the first process's Save Workflow updated the same row to revision 2. Captures cover all six views, a 24-step workflow with step 8 selected, populated and filtered-empty Library, and save and delete dialogs.
- Visual review caught compressed multiline step labels and a save dialog over a filtered-empty Library. Both were corrected and the screens were recaptured. The full-size captures and contact sheets are in [ux-001-fix-verified](ux-001-fix-verified/).

## Windows 11 desktop acceptance

1. Run Start-Process .\target\ux-verification\debug\showhow-app.exe in the repository root. Resize the window to approximately 880 × 700, then repeat at 1280 × 800. Home, Record, Replay and Settings should show no Save Workflow button.
2. In Record, start a harmless external window recording. Capture F8 and stop with F9. Editor should open. Set a unique title and leave description blank. Click Save All Changes to apply text, then Save Workflow and OK. In Library, the title appears without Refresh library. If testing with an active search, the save should clear it.
3. Repeat with a new recording and another unique title. Save All Changes, then Save Workflow and OK. Both rows should appear. Close and relaunch ShowHow, then inspect Library. Both rows should remain. Open the first, finish any applicable decision dialog, and verify Editor opens. Edit its title, Save All Changes, Save Workflow and OK. Verify the first row is updated, its revision increases, and the second row is unchanged.
4. Try Open while another workflow has pending edits. Choose Cancel and verify the view and text are preserved. Then choose Save & Continue and verify the intended item opens in Editor. For a long workflow, tab to the step list, select a step and verify its label and selected state. Scroll the step list and editor independently and check the three toolbar actions remain visible.
5. Cancel a Delete confirmation and verify retention. Confirm deletion for a clean saved workflow and verify row removal. Check prior PDF or portable exports remain present. Exercise the existing screenshot and redaction paths with harmless content.

RPL-001 acceptance remains paused. No native replay target expansion, dependency additions or Git publication.

The opt-in integrated F8, save, open and delete regression and the Edge dialog regression passed. Source review and user acceptance remain pending.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.
