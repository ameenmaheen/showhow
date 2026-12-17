# RPL-003 and UX-003 implementation report

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Base: 05c75434078d3276e6fc2b0e050421a7b85ab282.

## Implementation

- **Calculator replay.** Replay discovers one qualified Windows Calculator window per profile. The backend binds a System32 ApplicationFrameHost process and a single visible Calculator CoreWindow with the Microsoft package application identity. It checks process creation and integrity, target generation, focus, hit testing, geometry, DPI and display state. Recorder stamps eligible left clicks for this profile. F8 and unqualified or incompatible clicks become manual checkpoints on Calculator. Old packages retain their existing behavior, and Excel dispatch remains separately qualified. The UI uses the backend target name. [Microsoft Calculator application identifier example](https://github.com/MicrosoftDocs/windows-dev-docs/blob/docs/hub/apps/distribute-through-store/how-to-transition-users-from-your-web-unpackaged-app-to-store-packaged-app.md#how-to-launch-the-store-app-from-your-local-win32-app)
- **Manual review.** An explicit destination converts the plan to checkpoints without native input. The normal plan approval, session exclusion and emergency stop infrastructure still applies. External profiles continue to block unsupported right-click and scroll injection. Exact tagged observation, individual approval, explicit outcome confirmation, and no retry remain in place.
- **Workflow sharing.** The Import and Export sidebar pages expose the existing local package flow. Library offers per-record PDF and .showhow actions. A saved export reopens a validated stored revision under the coordinator reservation and uses the existing save dialog, rendering, progress, cancellation and safe file publication. The visible draft and pending edits stay in place. Saved image export of the current record is refused while redaction or screenshot removal remains unsaved.
- **Import.** The native picker reports validation progress, followed by the package review and existing unsaved-work confirmation. Successful import opens an independent draft in Editor. Cancellation retains the current draft.

## Verification

- Locked offline Rust workspace tests: **PASS**, 126 tests, 12 opt-in cases ignored. Isolated core run: 67 tests passed.
- Native Calculator discovery probe: **PASS**. The real Calculator window was found, its packaged content was identified, and refreshing invalidated the previous selection. The probe did not dispatch input.
- Clippy with warnings denied, cargo fmt, crate boundary check, TypeScript/Vite and 21 frontend regressions: **PASS**.
- Synthetic desktop UI check: **PASS**. An isolated Tauri fixture with synthetic records at 880×700 and 1280×800 verified navigation, per-row export actions, the import affordance, unobstructed layout, and existing Library confirmation behavior.
- Combined unsigned offline Windows installer: **PASS**. Locked Rust build and x64 NSIS packaging completed with the offline WebView2 payload. ShowHow-RPL-003-UX-003_0.1.0_x64-setup.exe (303381823 bytes), ShowHow-RPL-003-UX-003-Review.zip and SHA256SUMS-RPL-003-UX-003.txt are in this dated review folder.
- End-to-end Calculator click dispatch, physical F10 retest, clean-machine installation and native export/import dialogs with this build: **NOT TESTED**.
- Day 1 spike and feasibility report, approved ADRs and existing dependency lockfile were preserved. Windows AppX query support uses a feature of the existing windows-sys dependency.

## Desktop acceptance

1. Open one Calculator window in Standard mode with one display. Record a harmless numeric click in the combined build. Stop recording, open Replay, choose **Find external windows**, select **Windows Calculator** and choose **Prepare replay plan**. Approve the plan and input, focus Calculator, release input controls and confirm only if you see the expected digit. Use a fresh plan to verify physical F10 cancellation. Incompatible geometry, DPI, Excel qualification or missing legacy metadata should provide a manual reason. Retry only after reviewing the observed outcome and preparing a fresh plan.
2. With an unrelated unfinished draft open, find a synthetic saved workflow in **Library**. Export its PDF and a screenshot-free .showhow package without opening Editor. Verify the draft remains unchanged. For the currently open saved record with new unsaved screenshot redaction, verify image-bearing export stays blocked until saving. Choose **Import Workflow**, inspect the package, cancel once, then approve a fresh import. Verify that the approved import reaches Editor without silently discarding unsaved work.
3. Exercise **Manual review (no automatic input)** for an unsupported application and verify it advances checkpoints only on acknowledgment. Check Excel still offers its existing supported actions in a blank workbook.

Calculator mode and content layout are operator checks. Alternate hosting arrangements fail closed. Foreground can still change between verification and OS delivery. Input already accepted by Windows cannot be recalled. This review candidate inherits the existing serde_json advisory gate before public distribution. [Security findings](COMPETITION_SUBMISSION_REPORT.md#verification)
