# PDF-001-FIX implementation report

The user confirmed all six original PDF-001 Windows 11 desktop tests passed. Independent PDF inspection confirmed edited Unicode content, pagination, redaction and screenshot removal. Those results apply to the original build. Independent source review passed. The user confirmed all four corrected-build Windows 11 desktop acceptance tests passed. PDF-001 and PDF-001-FIX close together under `milestone/pdf-001-pdf-export`.

## First-click save investigation

The previous editor used separate uncontrolled forms keyed to backend text. A refresh that changed those keys could remount a field and lose what was typed. The request path could also return false without feedback when a session snapshot arrived before its paired review, or when another request held the guard. These are confirmed silent-return and remount paths in the old source. There is no desktop trace identifying which path caused the reported click.

The application-level hook now holds controlled text by draft identity and stable field or step ID. Navigation between Home and Recording preserves it. **Save All Changes** sends one text-only batch with the displayed content revision, even during a background refresh. Rust checks Idle state, revision and every included value and step ID before changing anything. Validation failures leave the workflow and revision unchanged. The frontend shows Unsaved changes, Saving, Saved or Save failed and preserves typed values on failure. A retry on an unrelated newer revision is possible after refresh. A conflict on the same field stays visible.

Export stays disabled while pending edits exist. Save All or explicitly discard to continue. Unadded manual step text is also kept across navigation, with its existing Add action and a Clear option. Draft replacement, structural edits and redaction wait for pending edits to be resolved. Saved workflow text and pending edits remain memory-only. The existing backend export lease, recording controls, redaction checks and destination protection remain in place.

## PDF wrapping correction

When a whitespace breakpoint moves part of a long word to the next line, the renderer rechecks the carried width before appending the glyph that caused overflow. The regression uses `"i " + "i".repeat(173) + "W"` at 11 pt, independently measures every resulting line and checks that the word is preserved.

## Verification

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 70 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 40 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs` | PASS, 3 tests |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

The added tests cover atomic validation and revision advancement, stale batches, wire-field restrictions, stable field preparation and conflict handling, and the specified line-width case. Development was on `feature/pdf-export`, based on RED-001 commit `42fd45b5b76273f9f17c733e8d57e9148ab5d7b4`. No dependencies changed for this correction. The archive includes the entire PDF-001 and PDF-001-FIX source delta, including untracked files. Day 1 evidence is unchanged.

## Targeted Windows 11 desktop acceptance

Run in standard PowerShell from the repository root.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$app = Start-Process -FilePath (Resolve-Path '.\target\debug\showhow-app.exe').Path -PassThru
$reviewDir = Join-Path $PWD ('target\pdf-fix-acceptance-' + [Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $reviewDir)
$reviewDir
```

1. Launch the harmless target from the [original PDF acceptance instructions](PDF-001_IMPLEMENTATION_REPORT.md#windows-11-desktop-acceptance). Record two F8 actions with screenshot capture enabled and stop with F9.
2. Add a manual step. Edit the title, description, recorded instructions and manual instruction. Verify **Unsaved changes** and that **Export PDF** is disabled. Visit Home and return to Recording. Confirm every value is present. Click **Save All Changes** once and wait for **Saved**. Return to Home and back to confirm the edits are retained.
3. Empty the title and change the description and a step instruction. Click Save All. Confirm **Save failed** and all typed values remain, including the empty title. Export must stay disabled. Enter a valid title and retry with one click. Confirm all fields are saved together. Make another edit and choose **Discard unsaved changes**. Verify the last saved text returns and export re-enables.
4. Put `"i " + ("i" * 173) + "W"` into a step instruction using synthetic text. Save, export to a new PDF in the printed test directory and open it in a local PDF reader. Verify the long word wraps and stays within the right margin. Confirm the PDF contains the last saved title and instructions in workflow order.
5. Redact one synthetic screenshot, remove the other, and export to a second new filename. Verify the opaque mask and absence of the removed image. Confirm export is unavailable during a recording. Close ShowHow and verify exit code 0 with no remaining process.

```powershell
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```
