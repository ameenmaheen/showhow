# PDF-001 implementation report

The user confirmed all six original Windows 11 desktop acceptance checks passed. Independent PDF inspection confirmed edited Unicode content, pagination, redaction and screenshot removal. These results apply to the original PDF-001 build. Independent source review passed, and the user confirmed all four corrected-build desktop checks passed. PDF-001 closes with PDF-001-FIX under `milestone/pdf-001-pdf-export`. See the [PDF-001-FIX implementation report](PDF-001-FIX_IMPLEMENTATION_REPORT.md) for the corrections and their verification.

## Accepted baseline and GitHub synchronization

RED-001 independent source review passed and the user confirmed all six Windows 11 desktop checks passed. That confirmation did not specify additional DPI testing or separate screenshot-removal details. Accepted RED-001 is `42fd45b5b76273f9f17c733e8d57e9148ab5d7b4`. Local `main` fast-forwarded to it and was pushed atomically with the accepted tags to GitHub `origin`. Post-push verification matched branch, tag-object and peeled commit refs.

| Verified annotated milestone | Commit |
| --- | --- |
| `milestone/day-01-feasibility` | `2bc2ce3` |
| `milestone/fnd-001-production-foundation` | `d30ab16` |
| `milestone/rec-001-recording-engine` | `d0fe5ef` |
| `milestone/cap-001-screenshot-capture` | `78fb81f` |
| `milestone/edt-001-step-editor` | `43a337f` |
| `milestone/red-001-screenshot-redaction` | `42fd45b` |

The milestone was developed on `feature/pdf-export` from the accepted RED-001 baseline and closes as one commit containing PDF-001 and PDF-001-FIX. The Day 1 spike and feasibility report are unchanged.

## What was implemented

- The workflow editor offers **Export PDF**, an owner-bound Windows Save As dialog, progress and cancel. The caller provides no path. The chosen destination must have a new PDF filename.
- The core validates a complete, nonempty Idle workflow with matching session and content revision both before and after approval. Its export lease protects the reviewed revision from edits, redaction and recording replacement until the job finishes. The bounded snapshot excludes raw actions, past assets and thumbnails. Export does not change the workflow or revision.
- The blocking worker writes ShowHow-branded A4 pages with 48-point side margins, measured text wrapping, numbered steps and pages, and proportionally placed screenshots. Manual steps and steps without screenshots are supported. The Day 1 XObject placement approach is reused with lossless RGB streams sourced from the current retained images. Alpha is flattened onto white. Opaque sanitized source pixels are unchanged in the embedded image.
- File bytes are staged in the approved directory and flushed before publishing atomically under a new name. Existing destinations are protected even if created after the initial check. There is no rollback or deletion of a finished export. A filesystem without hard-link support returns a destination error. A crash, forced shutdown or failed directory cleanup can leave a staging file.
- The image snapshot is bounded by 32 MiB, with an additional 1,200-page layout limit and an 80 MiB encoded-file limit. Save cancellation wins until the publication boundary. A synchronous printpdf serialization or filesystem call completes before its next applicable cancellation check. Closing the application requests cancellation and waits up to three seconds for the active job.

## Dependencies and license

| Dependency | Version | Declared license and use |
| --- | --- | --- |
| printpdf | 0.13.0 | MIT. Approved Day 1 renderer, with default features disabled. |
| lopdf | 0.47.0 | MIT. Existing printpdf dependency used directly by tests to read the emitted PDF. |
| unicode-normalization | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0. Canonical Unicode normalization for measured text. |
| windows-sys | 0.61.2 | MIT OR Apache-2.0. Existing locked package with an additional dialog feature in the app crate. |
| Noto Sans Regular | Static TrueType | SIL OFL 1.1. Embedded from the bundled font with upstream license notice. |

The font is pinned to [Noto upstream revision ffebf8c1](https://github.com/notofonts/noto-fonts/tree/ffebf8c1ee449e544955a7e813c54f9b73848eac/hinted/ttf/NotoSans). SHA-256 is `b85c38ecea8a7cfb39c24e395a4007474fa5a4fc864f6ee33309eb4948d232d5`. Noto Sans in this build supports common Latin, Cyrillic and Greek characters. If the font lacks a glyph, or the text contains unsupported combining or control characters, export reports an error before writing anything. Additional scripts, bidirectional layout and complex shaping are deferred. No runtime downloads are required.

## Verification

Ran these from the repository root with the existing x64 MSVC developer environment, repository Cargo and npm caches, and `CARGO_NET_OFFLINE=true`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 67 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 39 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

Tests reopen the PDF and check A4 pages, ordered and edited Unicode text, long wrapping, steps without images, removal isolation, decoded RGB, no mask or hidden image layer and exact 902 × 532 retained-image pixels. Core tests check stale and active draft rejection, snapshot order, removed images, exact redacted source pixels and edit blocking. File tests cover cancellation, invalid destinations and preservation of existing files. IPC tests cover path rejection, revision and job cancellation.

The two-page synthetic example was generated by `crates/showhow-infra/examples/synthetic_pdf.rs`. Both pages were rendered with Windows PDF APIs and visually inspected. Poppler `pdftotext` also extracted the ordered text and example Unicode. This is separate from desktop acceptance of the ShowHow UI and save dialog.

## Windows 11 desktop acceptance

Run in standard-user PowerShell from the repository root.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$fixtureOutput = Join-Path $PWD ('target\pdf-acceptance-' + [Guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $fixtureOutput)
$fixtureOutput
$app = Start-Process -FilePath (Resolve-Path '.\target\debug\showhow-app.exe').Path -PassThru
```

Open a second standard PowerShell and run `powershell.exe -NoProfile -STA`. Paste the WinForms fixture from [RED-001 Windows 11 acceptance](RED-001_IMPLEMENTATION_REPORT.md#windows-11-interactive-acceptance). It shows colored rectangles labeled with synthetic text. Keep it clear of the native recording indicator.

1. Select the synthetic fixture in Recording. Turn screenshot capture on, start, focus the fixture, press F8 twice with two seconds between presses, then wait two seconds and press F9. Confirm that both workflow steps have captured images. During an active or paused recording, export must be unavailable.
2. Set the workflow title to **Café — Synthetic guide** and the description to **Offline demo — Καλημέρα, Привет**. Save. Change the first instruction to **Review the masked token** and save. Redact the pink token rectangle on the first screenshot. Remove the second screenshot. Add the manual instruction **Verify output locally** and move it to the first position. Add three more documentation-only steps using this text to test pagination and wrap.

   ```powershell
   Set-Clipboard -Value ('Review the synthetic guide for page margins, step order and wrapping. ' * 25).Trim()
   ```

3. Click **Export PDF**, verify the native dialog opens, then press Esc. Verify cancelled status and no file in the printed test directory. Repeat and enter the full test directory path plus `\guide.pdf`, then save. Verify successful export.
4. Open `guide.pdf` in a local PDF reader. Verify A4, ShowHow branding, page numbers, multiple pages, title and Unicode description, and the manual step first. Confirm the edited screenshot instruction, opaque black token region, unaffected green region and no second screenshot. Zoom in to confirm the retained image stays clear. The text and images should remain inside the margins.
5. Record the hash and attempt to export a second time to the same path. The app must reject the existing destination. Verify the hash is unchanged and there are no staging files left.

   ```powershell
   Get-FileHash -LiteralPath (Join-Path $fixtureOutput 'guide.pdf')
   Get-ChildItem -Force -LiteralPath $fixtureOutput
   ```

6. Export again to a new filename and try **Cancel PDF export** once rendering begins. If the job already finished, record that the cancellation window could not be exercised and use more long manual steps for a retry. If cancellation wins, the second destination must remain absent, the workflow is still editable, and no staging file remains. Close ShowHow and check for normal exit.

   ```powershell
   $app.WaitForExit()
   "ShowHow exit code: $($app.ExitCode)"
   Get-Process -Name showhow-app -ErrorAction SilentlyContinue
   ```

Expected exit code is 0 with no remaining process. Use only synthetic data when recording these checks or sharing PDFs.
