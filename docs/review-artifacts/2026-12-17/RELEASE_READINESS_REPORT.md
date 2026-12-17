# ShowHow 0.1.0 release readiness

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Base commit: 05c75434078d3276e6fc2b0e050421a7b85ab282. Local release candidate only.

## Milestones

- RPL-002B-FIX5 and UX-002 were inspected. Replay shows a handoff prompt to focus the selected window and release keys and buttons. Manual checkpoint feedback identifies the reason and shows recorded and current client size, window DPI and system DPI when verified. Unknown values stay unavailable. Shared feedback retains bounded diagnostic codes, with inline recovery guidance and a single-OK modal for critical failures. Earlier source and desktop evidence remains in the dated FIX4, FIX5 and UX-002 reports. Full external replay desktop acceptance is pending.
- VIS-001 is implemented. The marker is presentation-only and travels with screenshot metadata. See the [VIS-001 report](VIS-001_IMPLEMENTATION_REPORT.md).
- The locked regression suite exercises core recording, capture, editor mutations, redaction, repository save and restore, PDF export, package import/export and replay workflow guards. Package tests cover invalid names and header mismatches, unsupported actions and schemas, invalid asset references and oversized input. Replay tests cover approval, cancellation, exact tag and edge matching, no retry and untrusted package import. Desktop end-to-end acceptance and disconnected-host operation are **NOT TESTED** for this candidate.

## Build and evidence

The Tauri 0.1.0 bundle uses the existing ShowHow icon, x64 NSIS per-user installation and offline WebView2 setup. A final package must be signed or clearly described as unsigned. Windows may display an unknown-publisher or reputation prompt. Build-time bundler tools and the Microsoft offline payload must be available to the packaging host. An end-user with the finished bundle needs only Windows 11 x64. [Tauri Windows Installer](https://v2.tauri.app/distribute/windows-installer/)

| Check | Result |
| --- | --- |
| `cargo test --workspace --locked --offline` | **PASS**. 124 passed and 11 opt-in tests ignored. |
| `cargo test -p showhow-core --locked --offline` | **PASS**. 65 passed. |
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | **PASS**. |
| `node scripts/test-workspace-boundaries.mjs` and Node unit regressions | **PASS**. Boundary check and 21 tests passed. |
| `node scripts/test-confirmation-dialog.mjs` | **PASS**. Local Edge verified dialogue focus, backdrop, keyboard, progress and inline and modal feedback. |
| `npm.cmd run build` | **PASS**. TypeScript and production Vite build. |
| `npm.cmd audit --cache .npm-cache --omit=dev --fetch-retries=0 --fetch-timeout=15000` | **PASS**. Registry returned zero vulnerabilities in audited production npm dependencies. |
| Rust advisory scan | **NOT TESTED**. The available toolchain did not include cargo-audit. |
| `npm.cmd run tauri -- build --bundles nsis -- --locked --offline` | **PASS** for the optimized executable build. **PASS** for NSIS on the network-enabled packaging retry. The first attempt could not fetch NSIS under the network sandbox. |
| `npm.cmd run tauri -- build --debug --no-bundle -- --locked --offline` | **PASS**. |
| Review scope secret-pattern scan | **PASS**. No matches for the tested private-key, GitHub token and AWS credential patterns. |
| Offline clean install, application launch and uninstall | **NOT TESTED**. |
| Day 1 preservation and `git diff --check` | **PASS**. No change under spike or to docs/FEASIBILITY_REPORT.md. |

## Artifacts

- Installer: `target/release/bundle/nsis/ShowHow_0.1.0_x64-setup.exe` (303,358,678 bytes). Windows version resources reported ShowHow 0.1.0. SignTool verified the absence of an Authenticode signature. Tauri downloaded the Microsoft offline WebView2 payload and embedded it in the successful NSIS build.
- Standalone optimized build output: `target/release/showhow-app.exe` (14,669,312 bytes). Use the installer to qualify offline prerequisites.
- `ShowHow-0.1.0-Review.zip`: current production sources, tests, configuration, licenses and Markdown evidence, with per-file SHA-256 verification against the working tree.
- `SHA256SUMS.txt`: SHA-256 of the installer, executable and review archive, with paths relative to the repository root.

## Release gates and limitations

- Verify offline install, launch and uninstall on a clean Windows 11 x64 system under a standard user account. Verify the Microsoft payload and the application installer before distribution.
- Choose the ShowHow project license and complete distribution notices for all bundled components. The [dependency inventory](THIRD_PARTY_LICENSE_INVENTORY.md) records declarations. Noto Sans has a retained OFL 1.1 text. The full discovery of redistribution obligations and required notice copies remains open, including MPL-2.0 dependencies and Microsoft WebView2 terms. The competition submission date, rules and publisher details require owner confirmation.
- Confirm the current desktop feedback and replay acceptance. Historical tests observed an intermittently unobserved tagged mouse-down after a task switch even when Excel changed cells. ShowHow stops without retrying. There is still a foreground-to-dispatch race. Replay support remains limited to approved profiles on harmless qualified targets. Broader profile support, OCR and automatic resizing are deferred.
- Screen capture remains window-isolated with cooperative cancellation and outside-monitor masking. Multi-monitor and DPI verification is incomplete. Permanent redaction changes the current image; older files or copies may retain previous pixels.

## Two essential desktop acceptance tests

1. **Clean offline installer and full workflow.** On a disconnected clean Windows 11 x64 test machine, verify the setup SHA-256, install as a standard user, launch from Start and check version 0.1.0. Record an isolated click in a harmless decorated window at two different preview sizes, confirm the marker remains anchored, hide/show it, redact a synthetic secret and click **Save Workflow**. Reopen from Library, export PDF and a screenshot-inclusive .showhow file, then import that package and check the marker and redaction in the Editor and PDF. The recorder, library and exports should work without a network. Close normally and uninstall through Settings.
2. **Attended replay and fail-closed handoff.** On a disposable Excel workbook, approve a single qualified click, bring the target forward and release keys and buttons. Compare individual mouse and keyboard approvals using fresh plans, and verify or decline each outcome explicitly. Resize the worksheet and verify a manual checkpoint with recorded and current size and DPI. Restore compatible geometry, start a fresh plan and verify physical F10 stops it. Record the diagnostic code and observed worksheet state for any uncertain dispatch. No automatic retry, unexpected clicks or off-target delivery should occur.

## Proposed Git closure

After review and acceptance, inspect the complete diff and stage only the reviewed source, tests and Markdown reports. Suggested commands are `git diff --check`, `git status --short`, `git add -- <reviewed-paths>`, `git diff --cached --check`, `git diff --cached`, and `git commit -m "Prepare ShowHow 0.1.0 Windows release"`. Integrating main, tagging and publishing require separate explicit approval. Review ZIPs, installer binaries, personal workflow data and caches remain outside version control.
