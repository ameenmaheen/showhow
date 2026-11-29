# Product requirements
## MVP
- Explicit start/pause/resume/stop and visible recording indicator. Capture clicks, non-sensitive allowlisted shortcuts, window identity and relevant screenshots. No raw typing capture; provide manual text parameters where appropriate.
- Create editable steps using deterministic templates; edit labels, reorder/delete steps, review and redact screenshots. Export a readable PDF with instructions and annotated images.
- Save/load a versioned workflow; export/import portable .showhow package containing manifest, actions, images and optional guide.pdf. PDF itself is not executable.
- Preview actions before replay, require session consent, confirm sensitive/unknown actions individually, block unsupported actions, provide cancel and emergency stop. Validate target window and fail safely on mismatch. No arbitrary executable scripts.
- Local storage, no telemetry, no mandatory network or AI. Windows 10/11 target (Windows 11 initial test host); Linux X11 secondary target with early feasibility check. No claim of Windows 10 or Linux support until tested.
- Build a standalone installer for the validated primary platform.

## Deferred
Wayland, mobile, macOS, cross-OS replay, advanced selectors/image matching, loops, conditions, cloud sync and optional local AI. Linux X11 remains a secondary goal, not a reason to miss Windows delivery.

## Acceptance
A user can record a harmless task in a controlled window, stop, review/redact steps, export a readable PDF, save/import the workflow, preview and explicitly approve replay, stop replay immediately via emergency control, and run the packaged app offline. Test invalid archives, focus mismatch, unknown actions, cancellation, and absence of raw keystroke persistence. Document known limitations, including DPI/resolution and elevated-window restrictions.
