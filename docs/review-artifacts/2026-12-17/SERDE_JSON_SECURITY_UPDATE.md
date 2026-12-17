# ShowHow 0.1.0 serde_json security update

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Combined RPL-003 and UX-003 candidate.

The workspace now pins serde_json 1.0.157. Cargo updated only that package's version and checksum. No feature code, replay controls, package schema or JavaScript lockfile changed.

- RUSTSEC-2026-0649 covers validation of RawValue deserialized from a map. The first fixed version is 1.0.157. [Advisory](https://rustsec.org/advisories/RUSTSEC-2026-0649.html)
- RUSTSEC-2026-0650 covers stack exhaustion when parsing malicious JSON values. The first fixed version is 1.0.157. [Advisory](https://rustsec.org/advisories/RUSTSEC-2026-0650.html)
- RUSTSEC-2026-0659 covers invalid UTF-8 in a boolean map-key deserialization error. The first fixed version is 1.0.156. [Advisory](https://rustsec.org/advisories/RUSTSEC-2026-0659.html)

The earlier OSV scan reported all three against 1.0.154. The fresh OSV response covered all 279 queried package-version pairs in the locked Windows x64 workspace graph, including normal, build and development edges, and returned zero advisories. The npm registry audit of the full lockfile also returned zero findings. These checks cover the resolved Rust and npm dependencies. The embedded WebView2 payload and the Windows host are outside that advisory scan.

## Verification

- Locked offline Rust workspace tests: **PASS**, 126 passed and 12 opt-in cases ignored. The isolated core run passed 67 tests.
- Formatting, Clippy with warnings denied, workspace boundaries, TypeScript/Vite and 21 frontend tests: **PASS**.
- Patched Tauri fixture at 880×700 with synthetic Library records: **PASS**.
- OSV and npm registry advisory re-audits: **PASS**, zero returned findings.
- Locked Windows release build with offline Rust resolution: **PASS**. NSIS bundling: **PASS**. The unsigned x64 installer includes the offline WebView2 payload. Use ShowHow_0.1.0_x64-security-update-setup.exe (303387056 bytes) with SHA256SUMS-SECURITY-UPDATE.txt and ShowHow-0.1.0-Patched-Review.zip in this folder. The older pre-patch setup and archive remain historical.
- Day 1 evidence, npm lockfile and approved architecture decisions were preserved. No staging or Git publication was performed.

Clean-machine offline installation and end-to-end desktop acceptance on the patched binary are **NOT TESTED**. The earlier feature evidence remains historical. The unsigned installer, project license, redistribution verification and owner approval remain publication gates.
