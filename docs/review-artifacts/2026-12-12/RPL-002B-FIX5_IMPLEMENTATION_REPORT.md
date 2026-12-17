# RPL-002B-FIX5 geometry and DPI diagnostics

Date: 2026-12-12
Branch: feature/external-click-replay

Replay preview shows the recorded and current client dimensions in pixels, window DPI and system DPI when a qualified click cannot run automatically. It gives the reason and keeps incompatible clicks manual. If live revalidation stops a click, the terminal status reports a newly measured discrepancy when the same target can still be verified. Unknown values are labeled as unavailable.

FUT-001 is recorded in the development plan. A separate future flow would show the current and requested client sizes from a saved or imported workflow, require explicit resize approval and revalidate target identity, geometry, DPI and existing replay guards afterward. No resize or scaling occurs in FIX5.

## Verification

- Locked offline workspace tests: 121 passed, 11 opt-in tests excluded from the default run.
- Replay frontend policy regressions: 3 passed.
- Formatting, Clippy with warnings denied, crate boundaries, TypeScript/Vite and locked offline Windows debug build: PASS.
- The new Rust regression checks exact values for both client-size and DPI mismatches and verifies the step stays manual. Interactive Excel display verification remains pending.
