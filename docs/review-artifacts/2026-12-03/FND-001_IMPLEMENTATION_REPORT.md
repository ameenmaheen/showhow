# FND-001 implementation report

**FND-001 complete. Windows 11 desktop acceptance PASS. Independent static source review PASS.**

## Scope and baseline

FND-001 creates the root ShowHow production workspace, a local Tauri window with a React Home screen, and three read-only IPC commands. Approved ADR-001 through ADR-027 are recorded in the decision log with the corresponding implementation status.

Branch `feature/production-foundation` was created from clean `main` at `2bc2ce37d091cfb0b7fbd85390e0a6c01d7fb573`, verified against the peeled `milestone/day-01-feasibility` tag. The Day 1 commit remains the historical baseline for the foundation diff.

## Files and production tree

```text
ShowHow/
├── Cargo.toml, Cargo.lock
├── package.json, package-lock.json, index.html, vite.config.ts, tsconfig.json
├── src/
│   ├── main.tsx
│   ├── app/App.tsx
│   ├── features/home/{Home.tsx,useFoundation.ts}
│   ├── lib/ipc.ts
│   ├── styles/app.css
│   └── types/foundation.ts
├── src-tauri/
│   ├── Cargo.toml, build.rs, tauri.conf.json
│   ├── capabilities/foundation.json
│   ├── icons/icon.ico
│   └── src/{main.rs,foundation.rs}
├── crates/
│   ├── showhow-core/{Cargo.toml,src/lib.rs}
│   ├── showhow-platform/{Cargo.toml,src/{lib.rs,windows.rs,unsupported.rs}}
│   └── showhow-infra/{Cargo.toml,src/lib.rs}
├── scripts/test-workspace-boundaries.mjs
├── docs/
│   ├── 06_SOFTWARE_DESIGN.md, 07_INTERFACE_SPECIFICATION.md, 08_TEST_SPECIFICATION.md
│   ├── diagrams/{architecture,class,sequence,state}/
│   ├── learning/01_PRODUCTION_FOUNDATION.md
│   └── reports/FND-001_IMPLEMENTATION_REPORT.md
└── spike/ (preserved Day 1 workspace)
```

The tree lists new production files and the replaced root `package-lock.json`. Existing `.gitignore`, `AGENTS.md`, `README.md`, and `docs/{03_PRODUCT_REQUIREMENTS,04_ARCHITECTURE,05_DEVELOPMENT_PLAN,DECISIONS,PROGRESS}.md` were updated. The diagram paths are indexed from the architecture and software design documents. Rust tests live alongside their code. Tauri generates local ACL files at build time, and those outputs are ignored. The production Windows icon reuses the tracked spike icon.

## Dependencies and environment

Windows 11 25H2 build 26200, Rust and Cargo 1.100.1 targeting `x86_64-pc-windows-msvc`, Node 26.13.1, npm 11.20.0, Visual Studio Developer Command Prompt 18.12.1 with MSVC 14.52.37025, and installed WebView2 158.0.4370.45. Windows SDK libraries for 10.0.22621.0 and 10.0.26100.0 are present. The build used the x64 developer environment from `VsDevCmd.bat`.

| Direct dependencies | Version | Declared license |
| --- | --- | --- |
| Tauri Rust, JS API and CLI | 2.13.0 | Apache-2.0 or MIT |
| tauri-build | 2.8.0 | Apache-2.0 or MIT |
| Serde, serde_json (direct JSON use in tests) | 1.0.229, 1.0.154 | MIT or Apache-2.0 |
| React and React DOM | 19.3.1 | MIT |
| React and React DOM type definitions | 19.3.3, 19.3.0 | MIT |
| TypeScript | 5.9.3 | Apache-2.0 |
| Vite | 7.3.8 | MIT |

Versions came from the Day 1 locks. The Rust lock was seeded from the spike Tauri lock and resolved offline for the production workspace. The npm lock retains the spike dependency tree with production root metadata and exact direct versions. Cached registries and npm content were copied into ignored root caches so builds could use them independently of the spike. Offline npm install succeeded and reported an esbuild postinstall-policy warning. The installed platform binary passed both Vite builds.

No production dependency was added for native hooks, input injection, screenshot capture, image editing, PDF or workflow archives. Review those dependencies and transitive distribution obligations when implementing or packaging their slices. The project license remains open.

## Architecture and IPC

The workspace has four members under resolver 3 and Rust edition 2024. The app constructs a platform adapter through the core trait and injects it and the Idle coordinator into managed Tauri state. Core depends only on Serde. The platform library depends on core. The infrastructure package is a documented boundary. Its allowed link to core and the app's allowed link to infrastructure can be added when a feature uses infrastructure. Keeping them out of the active dependency graph avoids unused dependencies. Source inspection found no native API or Tauri coupling in core.

The only registered commands are `get_app_info`, `get_platform_capabilities` and `get_session_state`. They expose real metadata, capability availability, and the authoritative Idle state with revision zero. The local `main` WebView has only the three command grants, a local-origin navigation check, a popup denial handler and a bundled asset CSP. Startup enters Tauri's returning event loop. The Home view handles loading and offers Retry on IPC failure.

## Automated verification

Commands ran from the root with the local caches and x64 MSVC environment. They completed successfully after the final source changes.

| Check | Result |
| --- | --- |
| `npm.cmd ci --offline --no-audit --no-fund` | Installed 24 packages from cache |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace --locked --offline` | 8 passed, 0 failed. App 4, core 2, platform 2 |
| `cargo test -p showhow-core --locked --offline` | 2 passed independently |
| `node scripts/test-workspace-boundaries.mjs` | Passed. Cargo metadata confirms exact production membership, internal edges and core dependencies |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Passed |
| `npm.cmd run build` | TypeScript type check and Vite bundling passed |
| `npm.cmd run tauri -- build --debug --no-bundle` | Passed with `CARGO_NET_OFFLINE=true`, produced `target/debug/showhow-app.exe` |
| `git diff --exit-code -- spike docs/FEASIBILITY_REPORT.md` | Passed |
| Spike Tauri manifest metadata with `--locked --offline --no-deps` | Passed, independent workspace root under `spike/src-tauri` |

The platform fallback was tested as an adapter on Windows. A Linux desktop build and run are outside this milestone. Day 1 experiments were not rerun.

## Documentation and diagrams

The 27 ADRs and 15 editable Mermaid sources are present. Architecture and design documents link to the diagram files. The status and arrow directions are identified in the diagrams or the surrounding documentation. No local Mermaid CLI or cached renderer was available. SVG rendering and renderer-backed syntax validation remain pending. See the [design](../../06_SOFTWARE_DESIGN.md), [interface](../../07_INTERFACE_SPECIFICATION.md), [test specification](../../08_TEST_SPECIFICATION.md), and [learning guide](../../learning/01_PRODUCTION_FOUNDATION.md).

## Known limitations and risks

Native recording, replay, screenshot capture, redaction, PDF and workflow interchange are deferred. Preserve the unresolved Day 1 foreground-to-injection race and extra click in production replay planning. Test repeated native listener lifecycles, full selected-region redaction, multi-monitor geometry and DPI, offline installer behavior, and integrated product acceptance as those slices land. Windows 10 testing is excluded. Optional X11 follows Windows acceptance.

## Interactive Windows 11 acceptance

The user confirmed Windows 11 desktop acceptance passed. ShowHow launched and closed normally. No `showhow-app` process remained, and the terminal reported `ShowHow exit code: 0`. Independent static source review also passed. It found no blocking source defects in the workspace boundaries, core and adapters, session coordinator, IPC and UI, Tauri security configuration, test sources, ADRs or editable Mermaid sources. Windows build and automated test results remain based on prior Codex verification.

For reproduction, run from a standard-user, interactive PowerShell on the Windows desktop.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$app = Start-Process -FilePath (Resolve-Path '.\target\debug\showhow-app.exe').Path -Wait -PassThru
"ShowHow exit code: $($app.ExitCode)"
```

1. Confirm the ShowHow window opens to Home with the ShowHow sidebar. The window caption should be **ShowHow**.
2. Check the Application panel for **ShowHow 0.1.0**, **Windows**, **x86_64**, and **Idle · Revision 0**. These values come from Rust.
3. Check for six **Not implemented** entries covering recording, replay, screenshot capture, redaction, PDF export and workflow import. Verify no recording or replay starts and no execution controls are presented.
4. Close using the window close button. The PowerShell command should return and print `ShowHow exit code: 0`. Report any startup diagnostic, persistent loading state or error message.

For a rebuild in the same workspace, use this PowerShell sequence with the verified local Visual Studio path and caches.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$env:CARGO_HOME = Join-Path $PWD '.cargo-cache'
$env:CARGO_NET_OFFLINE = 'true'
$env:npm_config_cache = Join-Path $PWD '.npm-cache'
npm.cmd ci --offline --no-audit --no-fund
if ($LASTEXITCODE -ne 0) { throw 'Offline npm install failed.' }
cmd.exe /d /c '"C:\Program Files\Microsoft Visual Studio\18\Community\Common7\Tools\VsDevCmd.bat" -arch=amd64 -host_arch=amd64 && npm.cmd run tauri -- build --debug --no-bundle'
if ($LASTEXITCODE -ne 0) { throw 'Production build failed.' }
```

## Next task and source reading

REC-001 has not started. The next proposed slice is to specify recording target discovery and the explicit recording lifecycle, then implement those together with controlled tests. Start with [core types and coordinator](../../../crates/showhow-core/src/lib.rs), [adapter selection](../../../crates/showhow-platform/src/lib.rs), [Tauri startup](../../../src-tauri/src/main.rs), and [IPC DTOs and handlers](../../../src-tauri/src/foundation.rs).

## Git diff summary

The closure diff against Day 1 contains the new production workspace and application, verification source, updated project documentation, and 15 editable diagrams. The reviewed production files matched the review archive before this acceptance update. `spike/` and the Day 1 feasibility report match the baseline. The review ZIP is ignored by Git.
