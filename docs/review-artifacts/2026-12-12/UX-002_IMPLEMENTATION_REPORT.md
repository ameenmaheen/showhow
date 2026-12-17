# UX-002 actionable feedback

Date: 2026-12-12
Branch: feature/external-click-replay
Baseline: 05c75434078d3276e6fc2b0e050421a7b85ab282

## Changes

- Added shared feedback for explicit severity, safe explanations, known impact, recovery guidance and stable diagnostic codes. Unstructured exceptions receive a generic message.
- Used single-OK modal notices for critical command and native session failures. Focus returns on dismissal. Recoverable errors stay inline, including failures inside an existing confirmation.
- Updated feedback for Home, Recording, Editor, Library, Redaction, PDF and package exports, Replay and Settings. The detailed audit is in the [UI and UX specification](../../09_UI_UX_SPECIFICATION.md).
- Added or retained guidance for incomplete drafts, corrupt library rows, pending edits, screenshot privacy, unavailable previews, redaction selection, export cancellation, and uncertain replay outcome. A successful disk operation with a failed library refresh is reported separately.
- Existing uncommitted RPL-002B work remains in the working-tree snapshot. UX-002 changes are frontend, tests and documentation. The backend control and approval rules, Day 1 evidence and dependency lockfiles were preserved.

## Verification

| Check | Result |
| --- | --- |
| Rust workspace tests, locked offline | 121 passed, 11 opt-in tests excluded from the default run |
| Node frontend regressions | 21 passed, including 4 new feedback tests |
| Edge accessibility fixture | PASS, including severity text, code, resolution, modal focus, Escape and focus return |
| Integrated Windows synthetic fixture at 880 × 700 | PASS. All six pages rendered without horizontal overflow in main. Library search, delete confirmation and save notice were exercised. |
| Formatting, Clippy, crate boundaries and whitespace | PASS |
| TypeScript/Vite and locked offline Windows debug build | PASS |

The integrated fixture used synthetic workflow data. Windows acceptance of real failure paths remains pending.

## Windows acceptance

1. Open Record without selecting a target. Check the inline prerequisite and screenshot privacy warning. Start a recording and open Settings. The capture setting explains why it is locked.
2. In Editor, leave a pending text edit. Check PDF export and structural editing guidance. Apply the edits, then confirm the save notice uses one OK button and restores focus. Open a screenshot and verify the permanent-redaction warning and selection guidance.
3. In Library, check unsaved-work deletion guidance and test a synthetic invalid or unsupported package. Confirm safe explanations and diagnostic codes remain visible. Any failed refresh after successful disk publication should identify the disk effect separately.
4. In Replay, check unsupported steps and incompatible geometry guidance. During an active controlled replay, stop with F10. Confirm the terminal status and diagnostic code are available. For an uncertain delivery, verify the modal warns about possible effects and offers no automatic retry.
