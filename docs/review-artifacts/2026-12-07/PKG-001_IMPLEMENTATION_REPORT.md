# PKG-001 implementation report

Implemented on `feature/portable-workflow-packages` from `17554f347ad99127aa104f19e2a7bb8c354699f4` (PST-001). Independent source review passed. The user confirmed all 10 Windows 11 desktop acceptance scenarios passed. The accepted milestone is `milestone/pkg-001-portable-workflow-packages`. The Day 1 spike and feasibility report remain unchanged.

## Implementation and security

The Recording workspace supports native .showhow import and export. Include screenshots defaults to on. Both modes preserve workflow title, description, ordered step IDs, manual instructions and supported recorded actions. Image export encodes only currently retained sanitized pixels. Removed screenshots and cached previews are excluded.

The portable manifest is separate from private library records. The ZIP adapter checks the strictly limited Stored envelope before decoding, reconciles local and central names and metadata, verifies checksums, enforces bounded reads and decoding, and never extracts files. The format and limits are in the [software design](../../06_SOFTWARE_DESIGN.md#pkg-001-portable-schema-v1). Version 1 accepts only the documented ZIP profile.

Export reserves the reviewed runtime revision and publishes through the existing native dialog, cooperative job cancellation and atomic no-overwrite staging mechanism. Import retains one validated candidate in memory. The review popup shows the title, step count and screenshot count. Confirmation rechecks the current coordinator revision and protects pending work with Save, Discard or Cancel. Applying a candidate creates an independent unsaved workflow with fresh runtime IDs. Import neither starts recording or replay nor authorizes later execution.

The directly added dependency is MIT-licensed `zip = 9.9.0` with defaults disabled. Cargo resolved it through the existing Windows cache and the locked offline feature tree. The advisory review checked the ZIP extraction, legacy decoder, AES and streaming-header issues. Their cited fixes predate 9.9.0, and PKG-001 avoids those paths. This was a focused dependency review. [Extraction](https://rustsec.org/advisories/RUSTSEC-2026-0546.html) · [Legacy decoder](https://rustsec.org/advisories/RUSTSEC-2026-0547.html) · [AES](https://rustsec.org/advisories/RUSTSEC-2026-0545.html) · [Streaming header](https://rustsec.org/advisories/RUSTSEC-2026-0548.html)

## Verification

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 85 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 45 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `node --test scripts/test-workflow-text.mjs scripts/test-replacement-discard.mjs scripts/test-workflow-intent.mjs` | PASS, 12 tests |
| `node scripts/test-confirmation-dialog.mjs` | PASS, headless Edge |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS, Windows x64 MSVC with offline Cargo |

Regressions cover both package modes, exact sanitized pixels, removed assets, malformed headers and CRC, unsafe and duplicate names, unsupported versions/actions, invalid image data/references, oversized files, cancellation, collisions, stale revisions and dirty replacement without native input. Browser and Rust automation are separate from desktop acceptance.

The final closure rerun passed the same automated suite. The user-confirmed desktop results are recorded separately.

## Windows 11 acceptance

From the repository root in standard-user PowerShell:

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$app = Start-Process -FilePath (Resolve-Path '.\target\debug\showhow-app.exe').Path -PassThru
$demo = Join-Path $PWD ('target\pkg-acceptance-' + [Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $demo)
$demo
```

1. **Both export modes.** Use the [synthetic target](../2026-12-06/PST-001_IMPLEMENTATION_REPORT.md#windows-11-desktop-acceptance). Record two screenshots, permanently redact one and remove the other. Add a manual step and save editor text. Export to a new `with.showhow` in the printed directory using the default checked box. Uncheck and export to `without.showhow`. Cancel a Save dialog and retry using an existing filename. Verify cancellation makes no file and the existing file's hash is unchanged.
2. **Import and unsaved protection.** Add pending edits. Import `with.showhow` and verify title, step count and one screenshot in the review. Cancel and verify the active draft and pending text remain. Import again, choose Save & Continue or Discard, and verify the imported workflow appears independently and unsaved. Verify the recorded/manual steps and exact visible mask remain. Import `without.showhow` and confirm the same steps and instructions with zero screenshots. Check the library remains unchanged unless explicitly saving the prior draft or the imported workflow.
3. **Invalid data.** In PowerShell, create a synthetic invalid package with `Set-Content -LiteralPath (Join-Path $demo 'invalid.showhow') -Value 'invalid package'`. Import it and verify a structured error with the current draft intact. Importing either valid file should produce no native input, recording or replay activity. Close the app and verify exit code 0.

## Remaining limits

Packages are unencrypted and may contain sensitive screenshots or instructions. Stored ZIPs prioritize a small reader surface over compression. No embedded PDFs, file associations, OCR, encryption or replay are included. Initial export publication requires hard-link support. Cancellation is cooperative and a forced exit can leave a staging file. Portable import does not change the documented persistence or redaction limits.
