# UX-001 implementation report

2026-12-08 · feature/workflow-replay · source review pending

## Evidence and investigation

The user reported that FIX3 TC01A passed and TC01B failed because the newly saved workflow was not visible. Remaining RPL-001 acceptance is paused. The prior and current integrated harnesses can write and reopen a synthetic workflow in an isolated library. The original user's disk or listing error was not reproduced. Source inspection identified a discoverability and latency problem. The list was embedded below recording controls, and the UI waited for a separate listing request to surface a successful publication.

## Changes

- Library has its own navigation destination, search, save status, Refresh, Open, and confirmed Delete. Save Workflow inserts the record returned by Rust immediately and reconciles it with the full listing. A refresh failure is distinguished from a failed save.
- Rust validates the workflow ID, checks the current coordinator revision and expected stored revision, and reserves persistence before removal. The storage adapter shares the existing cross-process writer lock. Active operations, dirty drafts and stale records block deletion. Deleting the clean open record detaches its saved identity and retains its in-memory contents. Export paths are never supplied to deletion.
- The six views share session and editor state. The toolbar exposes save status and active-session stop controls. Recording completion opens Editor. Its step navigator and selected-step controls scroll separately. Informational notices have one OK button. Decision dialogs retain Cancel.
- Screenshot preview and permanent redaction remain available. Keyboard users can focus the selection surface, use arrow keys to move a selection, Shift+arrow keys to resize it, and Tab to Apply or Cancel. Existing captures lack a verified client-to-window pixel transform. Click indicators are deferred until a reliable mapping exists. Broader application replay remains outstanding.

## Windows 11 review steps

1. Launch the UX debug executable. In Record, capture two harmless F8 inputs in a synthetic external window, then press F9. Verify Editor opens and each step is selectable.
2. Edit the title and choose Save All Changes. Verify the draft shows it is not saved to the library. Choose Save Workflow and select Library. Verify the edited title appears, search for it, and reopen the row.
3. Select Delete and Cancel. Verify the row remains. Select Delete and confirm, then verify the row disappears and the open draft remains unsaved. Check any previously generated PDF or .showhow export still exists.
4. While recording or replay is active, verify Delete is blocked and the appropriate stop remains accessible outside its page. Check keyboard navigation, modal focus, Editor scrolling, screenshot preview, arrow-key redaction selection, and permanent-redaction confirmation.
5. Repeat with an applied text edit that is unsaved to disk, and with unapplied text. Verify deletion and replacement preserve that work or require resolution. Simulate a failed library refresh separately from a failed save.

## Verification

Formatting, locked offline Rust workspace and isolated core tests, Clippy with warnings denied, architecture boundaries, 14 Node regressions, headless Edge dialog regression and TypeScript/Vite passed. The integrated opt-in Tauri regression passed saving, reopening and confirmed deletion with the opened draft retained. A storage regression rejects a stale delete and preserves neighboring records and an external PDF fixture. Broader desktop acceptance, screen-reader review and visual click indicators remain open.

The offline Windows debug build passed in the isolated target/ux-verification directory. Launch with Start-Process .\target\ux-verification\debug\showhow-app.exe. The default executable was in use.

## Corrected-build milestone acceptance ? 2026-12-12

User-confirmed Windows 11 acceptance: UX-001, FIX, FIX2 and UI-STATUS passed, including Library persistence after restart.
