# Learning the production foundation

[ShowHow documentation home](../../README.md)

A Cargo workspace gives related packages one root manifest, dependency resolution lockfile and target directory. A package is described by a Cargo.toml. A crate is a Rust compilation unit, such as a library rooted at `lib.rs` or an executable rooted at `main.rs`. Modules organize code inside a crate and scope visibility.

Read these files in order:

1. [Cargo.toml](../../Cargo.toml) lists the three library packages and desktop executable. `showhow-core` defines policy-facing types, `showhow-platform` adapts OS behavior, `showhow-infra` reserves infrastructure, and `showhow-app` composes them.
2. [Core lib.rs](../../crates/showhow-core/src/lib.rs) defines `SessionCoordinator`, a struct that owns a snapshot, and `SessionState`, an enum with the implemented Idle case. `CapabilityStatus` enumerates wire-relevant states. The `PlatformInfo` trait describes what an adapter must provide.
3. [Platform lib.rs](../../crates/showhow-platform/src/lib.rs) selects a Windows or unsupported adapter at compile time. Both implement the same trait. The core has no OS API calls.
4. [main.rs](../../src-tauri/src/main.rs) constructs the platform adapter and coordinator, injects them into `AppState::new`, registers handlers and enters Tauri's process lifecycle. The constructor accepts a boxed trait object, so the app test can pass `TestPlatform` with the same interface.
5. [foundation.rs](../../src-tauri/src/foundation.rs) defines the three commands and `AppInfo`. Serde turns typed Rust responses into their JSON representation and converts snake_case fields to camelCase. Cargo supplies the app version at compile time.
6. [ipc.ts](../../src/lib/ipc.ts) calls Tauri's `invoke`, whose promise resolves to the returned response. [useFoundation.ts](../../src/features/home/useFoundation.ts) loads the snapshots and updates the Home view.

From the repository root in the x64 MSVC developer environment, run `cargo test -p showhow-core --locked --offline` to test core independently, `cargo test -p showhow-platform --locked --offline` for adapter tests, or `cargo check -p showhow-infra --locked --offline` for the infrastructure package. Build the full app using the [report commands](../review-artifacts/2026-12-03/FND-001_IMPLEMENTATION_REPORT.md).
