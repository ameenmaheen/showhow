# PST-001 implementation report

Implemented on `feature/workflow-persistence` from accepted PDF-001 commit `007ebda747f172064b4b1229e185b86baa659573`. Independent architecture review passed seven of eight approved persistence decisions. [PST-001-FIX](PST-001-FIX_IMPLEMENTATION_REPORT.md) addresses the unsaved-work protection findings. The user confirmed Windows desktop Batch A passed and Batch B failed. [PST-001-FIX2](PST-001-FIX2_IMPLEMENTATION_REPORT.md) records the investigation and correction. The final independent source review passed. The user confirmed all eight Windows 11 checks passed across FIX and FIX2. The combined milestone closes under `milestone/pst-001-workflow-persistence`. See the [final acceptance matrix](../../08_TEST_SPECIFICATION.md#pst-001-final-acceptance). Day 1 spike and feasibility evidence are preserved.

## Implemented behavior

- The library is under `%LOCALAPPDATA%\org.showhow.desktop\workflows` on a standard Windows profile. Tauri resolves the path and injects it into the filesystem adapter. The editor can list, save and open workflows with no path IPC and no network service.
- `WorkflowRepository` and the stored DTOs live in core. One schema-v1 JSON file contains the workflow UUID, stored revision, title, description, next step ID, ordered steps, supported action payloads, and current lossless RGBA PNG images encoded as Base64. Loaded workflows preserve durable step IDs and receive fresh runtime session and preview IDs. Capture diagnostics and obsolete previews are omitted.
- Coordinator reservations reject conflicting operations while saving or opening. Disk work runs on a blocking worker without the coordinator lock. Save compares the stored revision under an OS file lock, flushes a same-directory stage and publishes the complete record. Failed load preserves the open draft. Corrupt and unsupported records appear individually, and invalid records cannot be updated silently.
- Save Workflow now validates and stages pending editor text with the disk save. The in-memory edit is published only after storage succeeds. Save All continues to update the in-memory editor. Open, recording replacement and native window close offer Save, Discard and Cancel when work is dirty. The backend independently verifies the lifecycle revision, dirty state and active reservation. Recording replacement uses the same authoritative dirty-state check as Open and close. Deferred discard takes effect only after the acknowledged recording attempt activates. Saved redactions and removed images are reflected in later exports from the reopened workflow.
- Base64 0.23.1, Serde 1.0.229, serde_json 1.0.154 and UUID 1.29.3 use already-locked versions. PNG uses the existing image 0.25.10 crate. No new package versions were added.

[Storage schema, limits and transaction details](../../06_SOFTWARE_DESIGN.md#pst-001-storage-and-transaction-guarantees) · [Approved decisions](../../DECISIONS.md#pst-001-approved-persistence-decisions)

## Automated verification

Run with cached dependencies and x64 MSVC. The suite passed 78 workspace tests, 42 isolated core tests and 3 frontend tests.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS |
| `cargo test -p showhow-core --locked --offline` | PASS |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs` | PASS |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

Tests cover exact retained redacted pixels, removed asset omission, identity and revision behavior, failed restore, reservation release, stale writers, Windows sharing failures and junction rejection, malformed and oversized records, and interrupted staging cleanup. Existing recording, redaction and PDF tests were rerun. No interactive checks were performed.

## Windows 11 desktop acceptance

Launch in a standard-user PowerShell session from the repository root.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$app = Start-Process -FilePath (Resolve-Path '.\target\debug\showhow-app.exe').Path -PassThru
$library = Join-Path $env:LOCALAPPDATA 'org.showhow.desktop\workflows'
```

1. **Save, reopen and export.** Use the [synthetic RED-001 fixture](RED-001_IMPLEMENTATION_REPORT.md#windows-11-interactive-acceptance). Record two captured actions. Redact a synthetic token on one image and remove the other screenshot. Edit title, description and instructions, and add a manual note. Choose Save Workflow with pending edits. Verify the saved row, close and relaunch, then use Open Workflow. Verify title, instructions, order, manual step, black mask and removed image. Export a PDF and check the same content.
2. **Save, Discard and Cancel.** Change the open workflow. Try opening a saved workflow, starting a new recording and pressing Alt+F4. Cancel should keep the current work. Save should commit valid edits and then continue. Discard should continue without publishing the edits. Try an invalid title before Save and verify that the draft and text survive. Save All Changes should apply text in memory and leave the workflow dirty until disk save succeeds.
3. **Redaction warning and stale writers.** Save a second synthetic workflow before masking its token. Open that workflow in two ShowHow instances. Redact and save in the first. Edit and attempt to save in the second and verify the conflict without losing local work. In the first, add a second redaction and try Open or Alt+F4. Check the warning that discard can leave previous sensitive pixels in the saved copy. Cancel the prompt.
4. **Corruption isolation and normal close.** Use a new synthetic record ID in the app-managed directory to exercise listing. Confirm the broken row shows an error and the valid workflow remains usable. Then remove just the synthetic damaged record, close ShowHow normally and check exit code 0.

```powershell
$probe = Join-Path $library ([Guid]::NewGuid().ToString() + '.json')
New-Item -ItemType File -Path $probe -Value '{broken-test-record'
# Refresh the library and verify the broken entry before removing the fixture.
Remove-Item -LiteralPath $probe
$app.WaitForExit()
"ShowHow exit code: $($app.ExitCode)"
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

For acceptance evidence use synthetic workflows only.

## Remaining limits

First publication requires hard-link support. The replacement is an atomic namespace operation on the tested Windows filesystem. It is not a guarantee against power failure or faulty storage. A crash or cleanup error can leave a stage until a later writer cleans it. A failed redaction save can leave an earlier version containing sensitive pixels. Physical erasure of previous data, exports and backups is not guaranteed. Save and Open can fail on sharing violations or reparse paths. The close prompt depends on a running WebView and cannot protect against forced termination. Autosave, historical revisions, portable packages and replay are outside PST-001.
