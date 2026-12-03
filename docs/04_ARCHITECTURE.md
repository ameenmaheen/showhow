# ShowHow architecture

## Approved design

ShowHow is an offline-first modular monolith. The React WebView calls Tauri IPC. The Rust application crate is the composition root. It constructs the core services and their adapters, registers the IPC commands, and owns their process lifecycle. The core defines the business rules and ports. OS-specific implementation lives behind those ports. This resembles an AOSP service boundary where the UI consumes a typed interface and the service owns policy.

| Package | Responsibility | Allowed ShowHow dependencies |
| --- | --- | --- |
| showhow-core | Domain state, errors, ports and future policy | None |
| showhow-platform | OS identification and future native integrations | showhow-core |
| showhow-infra | Future local storage, image, ZIP and PDF infrastructure | showhow-core |
| showhow-app | Tauri composition root and IPC | All three library crates |

The primary target is Windows 11. An X11 adapter may follow Windows acceptance. The Day 1 spike remains an independent reference. Future runtime data belongs in the user's application data directory. See the [approved ADRs](DECISIONS.md).

## Implemented in FND-001

The production window serves bundled Vite assets. App state owns a platform adapter and a single read-only Idle coordinator. The three commands return metadata, capabilities and a snapshot. The Windows adapter reports all product features as unimplemented. Other targets identify the compiled OS and report native capabilities as unsupported. The infrastructure crate establishes its dependency boundary.

| Diagram | Meaning |
| --- | --- |
| [System context](diagrams/architecture/system-context.mmd) | Runtime interaction |
| [High-level architecture](diagrams/architecture/high-level-architecture.mmd) | Runtime calls |
| [Crate dependencies](diagrams/architecture/crate-dependencies.mmd) | Compile-time dependencies |
| [Platform abstraction](diagrams/architecture/platform-abstraction.mmd) | Trait implementation and selection |

## Planned execution and safety

Use rdev and Win32 for input recording, Enigo for replay, XCap for capture, image for image operations, printpdf for PDF, Serde and JSON for models, and ZIP for packages. Review versions, licenses and offline compatibility as each dependency is introduced. Keep native callbacks nonblocking with bounded queues and cooperative cancellation. The replay emergency stop has a path independent of the WebView.

Recording requires explicit start and visible status, retains allowlisted input only, and excludes replay. Replay requires approval and stops on target mismatch, unexpected focus, cancellation or error. The foreground-to-injection race and earlier extra click remain unresolved. Imported workflows are untrusted data. Validate versioned manifest, actions and assets, bound archive expansion, enforce safe paths, and classify risks locally. Unsupported actions are blocked. Screenshots require review and full-region redaction.

See the [software design](06_SOFTWARE_DESIGN.md), [IPC specification](07_INTERFACE_SPECIFICATION.md) and [test specification](08_TEST_SPECIFICATION.md).
