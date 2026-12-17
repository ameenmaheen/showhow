# ShowHow

**Turn desktop tasks into editable guides you can review, redact, save, and share.**

ShowHow helps people document repeatable work in Windows applications. It combines ordered instructions with optional screenshots, so a guide explains both what to do and what the user should see. This is useful for onboarding, support handoffs, internal procedures, and sharing steps that are otherwise passed along from memory or scattered screenshots.

Created by **Ameen Maheen** · [MIT License](LICENSE)

**Windows 11 x64 · Offline-first · Version 0.1.0**

## What ShowHow can do

- **Record a selected window.** Capture supported mouse clicks and an allowlist of non-text keyboard actions. Screenshot capture is optional. Arbitrary typed text, passwords, and clipboard contents are not recorded.
- **Build an editable guide.** Review and reorder steps, edit their instructions, add documentation-only steps, and remove steps or screenshots that are not needed.
- **Protect sensitive images.** Permanently replace selected screenshot pixels with opaque black redaction. Review each screenshot before sharing; ShowHow does not automatically detect sensitive information.
- **Keep a local workflow library.** Save workflows on the device, reopen them later, or exchange a validated `.showhow` package with another ShowHow user.
- **Export a PDF.** Create a readable, paginated guide with instructions, screenshots, and visual click markers where the recorded coordinates can be mapped safely.
- **Replay only qualified actions with attention.** Replay requires explicit plan and per-action approval. Supported automatic input is limited to the controlled receiver and qualified Windows Calculator and Excel profiles. Other steps remain manual or are blocked. F10 stops native replay.

```mermaid
flowchart LR
    A[Choose a target window] --> B[Record supported actions and optional screenshots]
    B --> C[Edit instructions and review images]
    C --> D[Save in the local library]
    C --> E[Export PDF or .showhow]
    C --> F[Attended replay of qualified actions]
    F --> G[Manual checkpoints for unsupported steps]
```

## Download and installation

ShowHow targets **Windows 11 x64**. Download the [ShowHow 0.1.0 installer](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/ShowHow_0.1.0_x64-setup.exe), then verify it against the [SHA-256 manifest](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/SHA256SUMS.txt). [Third-party notices](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/ShowHow-0.1.0-Third-Party-Notices.zip) are available with the installer. The installer is unsigned. Clean-machine installation, launch, and removal of the final installer have not been tested. See the [release and distribution status](docs/review-artifacts/2026-12-17/FINAL_DISTRIBUTION_REPORT.md).

- [Installation guide](docs/10_INSTALLATION.md): prerequisites, checksum verification, setup, and uninstall.
- [User guide](docs/11_USER_GUIDE.md): recording, editing, redaction, saving, import/export, and replay.

## Privacy and safety

ShowHow works locally and does not require an account, cloud service, telemetry, or runtime internet connection. Screenshot contents can be sensitive. Capture is optional, and images should be inspected and redacted before sharing. Redaction permanently changes the retained image in the workflow; it cannot recall copies already exported or shared.

Imported `.showhow` files are treated as untrusted data, validated, and never executed as scripts. Replay is attended, limited to qualified targets and actions, and stops rather than retrying when delivery is uncertain. ShowHow is not a general-purpose automation tool; unsupported actions require manual handling.

## Developer and technical documentation

- [Developer setup and build](BOOTSTRAP.md)
- [Architecture and crate boundaries](docs/04_ARCHITECTURE.md)
- [Software design](docs/06_SOFTWARE_DESIGN.md)
- [IPC contracts](docs/07_INTERFACE_SPECIFICATION.md)
- [Product requirements](docs/03_PRODUCT_REQUIREMENTS.md)
- [Approved architecture decisions](docs/DECISIONS.md)
- [UI and UX specification](docs/09_UI_UX_SPECIFICATION.md)
- [Test specification and evidence](docs/08_TEST_SPECIFICATION.md)
- [Development progress and milestone history](docs/PROGRESS.md)
- [Day 1 Windows feasibility evidence](docs/FEASIBILITY_REPORT.md)

ShowHow is a Tauri 2 desktop application with a React and TypeScript frontend and a Rust backend. The Rust core owns workflow state, validation, and safety policy. The application crate composes local services and IPC. Platform-specific Windows input, window inspection, and capture stay behind adapter boundaries; storage, package validation, image processing, and PDF generation live in infrastructure.

| Package | Responsibility |
| --- | --- |
| `showhow-core` | Platform-independent domain models, services, validation, and ports |
| `showhow-platform` | Windows window discovery, recording, screenshots, and qualified replay adapters |
| `showhow-infra` | Local workflow storage, portable package handling, images, and PDF generation |
| `showhow-app` | Tauri startup, dependency composition, and typed IPC |

## Release, testing, and license

- [ShowHow 0.1.0 release notes](docs/review-artifacts/2026-12-17/SHOWHOW_0.1.0_FINAL_RELEASE.md)
- [Third-party license inventory and notices](docs/review-artifacts/2026-12-17/THIRD_PARTY_NOTICES.md)
- [Development roadmap](docs/05_DEVELOPMENT_PLAN.md)

ShowHow is distributed under the MIT License. Third-party components retain their own licenses; see the [third-party license inventory](docs/review-artifacts/2026-12-17/THIRD_PARTY_LICENSE_INVENTORY.md).
