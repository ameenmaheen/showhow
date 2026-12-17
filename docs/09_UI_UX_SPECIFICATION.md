# ShowHow UI and UX specification

[ShowHow documentation home](../README.md)

## UX-002 actionable feedback

Use an explicit severity label and the shared feedback styling. Secondary text explains the known reason, any known effect on the current draft or target, and the next supported action. Show the stable diagnostic code whenever one is supplied. Render text through React. Display a safe fallback for unstructured exceptions instead of exposing raw exception contents, filesystem paths or internal details.

Critical command or native session failures use the shared single-OK notice. Focus moves to OK, Escape dismisses the notice, and focus returns to its prior control when that control still exists. Confirmations keep their separate decision buttons. A failure inside a confirmation is shown inline so the existing decision remains available.

Recoverable conditions, blocked actions and operation progress appear near the relevant controls. Important disabled actions reference nearby guidance where practical. Color supports the severity label. Warnings and progress are polite status updates, and urgent inline failures can use an alert. Remote or imported content cannot set feedback policy.

| Area | Feedback coverage |
| --- | --- |
| Home | Application information failure, recovery through Retry, session and feature availability. |
| Recording | Missing or stale target, blocked startup, interrupted connection and incomplete draft. F9 remains visible for an active recording. |
| Editor | Pending-edit conflicts, blocked changes, empty draft and per-step capture outcomes. Text applies in memory before an optional local save. |
| Library | Load or refresh failure, invalid record, saved data impact after a failed refresh, pending work blocking deletion, and potentially sensitive pixels in an older save. |
| Redaction | Missing preview with retry, editing prerequisite, selection reset, permanent pixel replacement, and apply failure. |
| PDF and packages | Invalid input or destination, pending edits, progress, cancellation, failure and completion. Export feedback does not imply a file was written until the command succeeds. |
| Replay | Plan prerequisites, blocked steps, geometry and DPI mismatch, status interruption and explicit stop reasons. An uncertain input may already have affected the target. F10 remains available independently of the UI. |
| Settings | Capture controls explain why the current session locks the setting. Changes affect future recordings. |

Backend ownership, validation, approvals, cancellation and safety decisions remain authoritative. The UI supplies presentation and recovery guidance. [Feedback flow](diagrams/sequence/ui-feedback.mmd)
