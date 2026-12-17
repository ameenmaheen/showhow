# Product requirements

[ShowHow documentation home](../README.md)
## MVP
- Explicit start/pause/resume/stop and visible recording indicator. Capture clicks, non-sensitive allowlisted shortcuts, window identity and relevant screenshots. No raw typing capture; provide manual text parameters where appropriate.
- Create editable steps using deterministic templates; edit labels, reorder/delete steps, review and redact screenshots. Export a readable PDF with instructions and annotated images.
- Save and reopen a versioned workflow through the local library. Protect unsaved work on Open, recording replacement and window close. Portable .showhow package interchange is a separate requirement. PDF itself is not executable.
- Preview actions before replay, require session consent, confirm sensitive/unknown actions individually, block unsupported actions, provide cancel and emergency stop. Validate target window and fail safely on mismatch. No arbitrary executable scripts.
- Local storage, no telemetry, no mandatory network or AI. Windows 11 is the mandatory competition target. Windows 10 compatibility testing is excluded. Linux X11 is optional after Windows acceptance.
- Build a standalone installer for the validated primary platform.

## Deferred
Wayland, mobile, macOS, cross-OS replay, advanced selectors/image matching, loops, conditions, cloud sync and optional local AI. Linux X11 may follow Windows acceptance.

## Acceptance
A user can record a harmless task in a controlled window, stop, review/redact steps, export a readable PDF, save/import the workflow, preview and explicitly approve replay, stop replay immediately via emergency control, and run the packaged app offline. Test invalid archives, focus mismatch, unknown actions, cancellation, and absence of raw keystroke persistence. Document known limitations, including DPI/resolution and elevated-window restrictions.
