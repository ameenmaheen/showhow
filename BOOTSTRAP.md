# Windows 11 / Codex CLI bootstrap

[ShowHow documentation home](README.md)
1. Choose a local directory, preferably short and outside synced folders, e.g. D:\Projects\ShowHow (example only). Extract the archive so AGENTS.md is directly inside that directory.
2. Open PowerShell there. Run `Get-Location`, `Get-ChildItem`, `git --version`, and `codex --version`. If Git is unavailable, install it only after reviewing the official installer. If Codex is unavailable in PATH, resolve the existing installation first.
3. If this is a new repository and Git is available, run `git init`. Do not reinitialize or overwrite an existing repository. Run `git status`.
4. Start `codex` from the repository root. Use normal workspace permissions, not unrestricted or administrator mode. Paste the prompt in CODEX_START_PROMPT.md.
5. Review the environment report and approve any necessary installations individually. Expected prerequisites: Rust stable/MSVC toolchain, Node.js supported LTS, npm, Visual Studio C++ Build Tools with Windows SDK, WebView2 runtime and Git. Reference: https://v2.tauri.app/start/prerequisites/
6. Allow Codex to build the small spike and run checks. Personally perform the controlled desktop tests that Codex cannot verify. Return docs/FEASIBILITY_REPORT.md and docs/PROGRESS.md to the ChatGPT project for review before feature development.

No calendar deadline is inferred: day numbers are relative to the next development day. The actual competition submission cutoff should be confirmed separately.

## Build and verify the release candidate

From the repository root in the x64 MSVC environment, use the checked-in lockfiles and the existing offline caches.

```powershell
cargo test --workspace --locked --offline
npm.cmd run build
npm.cmd run tauri -- build --bundles nsis -- --locked --offline
```

Cargo can resolve dependencies offline when the cache is populated. Tauri may still need network access for NSIS and Microsoft's offline WebView2 payload on an uncached packaging host. See the [release build evidence](docs/review-artifacts/2026-12-17/RELEASE_READINESS_REPORT.md#build-and-evidence).
