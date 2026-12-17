# ShowHow 0.1.0 user guide

[ShowHow documentation home](../README.md)

Created by Ameen Maheen. [MIT License](../LICENSE)

## Record and edit

In **Record**, choose a harmless application window. Enable screenshots only if you can review everything visible in that window. Start recording, perform supported actions in the target, and use **Stop** or F9. F6 pauses and F7 resumes. The Editor lists the captured steps.

Select a step to edit its instructions or view its screenshot. Where capture verified the click location, **Show click position** toggles the Editor overlay. Use **Select redaction** to permanently cover sensitive pixels, or remove the entire screenshot. Check each result before exporting. Copies already saved or exported can still contain the previous pixels.

## Save and share

**Save All Changes** applies pending text edits to the draft. **Save Workflow** writes the workflow to the local **Library**. Open it from the Library to continue work. Use **Export PDF** for a guide, or export a **.showhow** package with optional screenshots for another ShowHow user. A PDF includes visual click marks where available. Review imported workflows as untrusted data. Import creates an independent unsaved draft and does not run actions.

## Replay and recover

Start from a reviewed workflow in **Replay**. Choose the controlled receiver, a qualified Windows Calculator window or a qualified Excel worksheet, inspect the plan and approve each executable action. Bring the selected target to the foreground and release all input controls when prompted. Confirm an external result only after observing it. An incompatible click becomes a manual checkpoint, and unsupported input can block the plan. Physical F10 cancels native replay. If receipt is uncertain, inspect the target before taking a new action. Keep the displayed diagnostic code if reporting a failure.

The user completed desktop acceptance on the final source. See the [final release notes](review-artifacts/2026-12-17/SHOWHOW_0.1.0_FINAL_RELEASE.md) for installation status.

## Calculator replay and manual review

For automatic Calculator clicks, record a new workflow against one standard-user Windows Calculator window. The recording picker may list its hosting process as ApplicationFrameHost.exe. Use Standard mode and a single display. Keep the same layout, client size and DPI for replay. Choose **Find external windows**, select **Windows Calculator**, and choose **Prepare replay plan**. Approve the plan and each input, focus Calculator, release input controls, and check the expected number or result before confirming. Old Calculator workflows without qualification remain manual. F8 is unavailable as automatic Calculator input. Physical F10 stops replay.

For other applications, select **Manual review (no automatic input)**. Complete each step yourself and acknowledge the checkpoint in ShowHow.

## Find imports and exports

Select **Import Workflow** in the sidebar and choose a .showhow file. ShowHow validates the file and then previews its title and counts. Use Save, Discard, or Cancel if the current workflow has unsaved changes. A successful import opens the new draft in Editor.

In **Library** or **Export Workflow**, choose **Export PDF** or **Export .showhow** on a saved record. These actions use the saved revision and keep the open Editor draft in place. If an open workflow has unsaved screenshot redactions or removals, save it before exporting its saved images. A .showhow export can omit screenshots.

## RPL-004 foreground handoff

After you approve an executable input, ShowHow asks Windows to bring the selected target to the foreground. Release all keys and mouse buttons. If the target stays behind, use Alt+Tab. Focus by itself does not authorize a step. When an external input needs confirmation, ShowHow asks Windows to return focus. Use Alt+Tab if it stays behind, and inspect the target before confirming. F10 still stops replay.
