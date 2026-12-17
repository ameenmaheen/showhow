# ShowHow 0.1.0 release preparation

[ShowHow documentation home](../../../README.md)

## Release notes

ShowHow turns a recorded desktop task into an editable workflow and an offline A4 PDF. The Windows 11 workspace supports explicit recording, optional window screenshots, permanent screenshot redaction, a local library and portable .showhow packages. VIS-001 adds a toggleable click marker to the Editor and a printed marker in PDF when capture verified the position. Library and package round trips retain the marker with the screenshot. Legacy screenshots without verified coordinates remain readable without markers.

Replay is attended and profile-restricted. The controlled receiver verifies exact receipt. Qualified Excel replay still requires approval for each executable step and explicit outcome confirmation. Unsupported or incompatible steps require manual handling or are blocked. Approval and foreground checks reduce risk, but Windows can change focus between the last check and input dispatch. Do not use sensitive or production workbooks.

## Competition description

ShowHow is a free, offline-first Windows 11 application for turning repeated desktop tasks into shareable guides. Record supported actions in a selected window, refine the instructions, permanently redact sensitive screenshot areas and export a PDF or portable workflow. ShowHow uses Tauri, Rust and React, stores workflows locally and keeps replay behind explicit user approvals.

## Demonstration script

1. Open a harmless test window with synthetic content. In Record, select it, enable screenshots and start recording.
2. Click a recognizable control and press F8. Allow each screenshot to finish before the next action. Press F9 and show the Editor.
3. Select the captured click step and toggle **Show click position**. Add a manual instruction, apply text edits and redact a synthetic secret. Save to the Library, reopen, then export a PDF and a .showhow package with screenshots.
4. Import the package, verify the marker and redaction, and show the replay plan. If demonstrating native replay, use the controlled receiver, approve one step and show the global stop control and physical F10.
5. Show that the workflow and exports are local. Use fixture data throughout.

## Submission checklist

- Confirm official competition deadline, deliverables, eligibility and size limits.
- Resolve the ShowHow project license and review third-party notices and redistributable terms.
- Confirm the final build, installer and SHA-256 manifest belong to the same source snapshot.
- Complete the two desktop acceptance tests in the release readiness report and record exact results.
- Inspect the source ZIP and demonstration media for credentials and private workflow data.
- Disclose unsigned installer status and supported replay scope.
- Obtain owner approval before creating Git release refs or publishing files.

## Key benefits

- Reduce the work of writing repeatable desktop instructions by starting with a recorded draft.
- Keep sensitive material local and review or permanently redact it before sharing.
- Choose a readable PDF or a portable workflow with optional images.
- Keep replay attended through step approvals, target checks and physical F10 cancellation.

## Release evidence and scope

The locally built candidate uses an unsigned Windows 11 x64 installer. Clean-machine installation and end-to-end desktop acceptance of this candidate are **NOT TESTED**. Use synthetic content and the controlled receiver for a demonstration. Confirm the competition's rules, size cap, deadline and required media before upload.

## Final release

Use the [ShowHow 0.1.0 final release notes](SHOWHOW_0.1.0_FINAL_RELEASE.md) for current artifact and acceptance status. The description, demo and checklist above remain the competition materials.
