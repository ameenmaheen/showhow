# ShowHow

ShowHow is a free, offline-first Windows desktop application in development. It will turn recorded desktop tasks into screenshot guides and share approval-controlled workflows in the `.showhow` format.

## Current status

ShowHow includes a Windows recording workspace with native input filtering, an in-memory action draft and a Rust-owned session shared by Home and Recording. REC-001 is accepted. CAP-001 is accepted for opt-in window capture. The indicator capture correction passed independent review and all six FIX3 Windows 11 desktop scenarios. A frame crossing the associated monitor uses opaque black outside that monitor. Broader multi-monitor and DPI validation remains open. EDT-001 adds in-memory workflow editing and separate higher-quality screenshot assets. EDT-001 is accepted. RED-001 adds permanent black redaction in the workflow editor and passed independent review and Windows 11 acceptance. Review screenshots for sensitive information before sharing. PDF-001 adds offline A4 export from the completed workflow editor. Use **Save All Changes** to commit workflow text in memory before choosing Export PDF and a new filename. Review or redact screenshots before exporting. PDF-001 and PDF-001-FIX are accepted. Independent source review passed, and the user confirmed all six original and four corrected-build Windows 11 desktop checks passed. PST-001 adds a local workflow library. Use **Save Workflow** to apply pending text and write the completed draft to disk, and **Open Workflow** to reopen it. Save All Changes still applies text in memory. PST-001, including FIX and FIX2, is accepted. Independent source review and all eight user-confirmed Windows 11 desktop checks passed. PKG-001 adds portable .showhow import and export with optional screenshots. Import opens an independent unsaved workflow for review. PKG-001 passed independent source review and all 10 Windows 11 desktop acceptance scenarios. Controlled replay and the workspace redesign are accepted on Windows 11. Windows 11 is the required target. Windows 10 testing is excluded and Linux X11 may follow Windows acceptance.

Run the built app from the repository root in interactive PowerShell with `Start-Process .\target\debug\showhow-app.exe -Wait`. See the [implementation report](docs/review-artifacts/2026-12-03/FND-001_IMPLEMENTATION_REPORT.md) for offline build commands and acceptance criteria. Day 1's standalone feasibility code is in `spike/`.

## Documentation

The ShowHow workspace separates Record, Editor, Library, Replay, and Settings from Home. **Save All Changes** applies editor text to the draft. **Save Workflow** writes a local copy and makes it visible in Library. Library deletion leaves exported PDFs and portable packages in place.

Accepted RPL-001 provides attended replay to a controlled ShowHow receiver on Windows 11. Open a completed workflow, choose Replay, approve the plan, and approve each executable step. F10 stops replay independently of the WebView. Right-click and scroll remain blocked. Replay remains restricted to the controlled ShowHow receiver. Foreground verification and native dispatch are separate operations, so focus can change between them. Cancellation cannot recall input already accepted by Windows. General application replay remains future work. UX-001 provides the six-page workspace, persistent navigation and contextual operation controls. [Implementation and Windows verification](docs/review-artifacts/2026-12-08/RPL-001_IMPLEMENTATION_REPORT.md)

- [Product requirements](docs/03_PRODUCT_REQUIREMENTS.md) and [development plan](docs/05_DEVELOPMENT_PLAN.md)
- [Architecture](docs/04_ARCHITECTURE.md) and [approved decisions](docs/DECISIONS.md)
- [Software design](docs/06_SOFTWARE_DESIGN.md), [IPC contracts](docs/07_INTERFACE_SPECIFICATION.md), and [test specification](docs/08_TEST_SPECIFICATION.md)
- [Progress](docs/PROGRESS.md) and [Day 1 feasibility evidence](docs/FEASIBILITY_REPORT.md)
- [Production foundation learning guide](docs/learning/01_PRODUCTION_FOUNDATION.md)

## Attended external replay

RPL-002A passed independent source review and Windows 11 desktop acceptance. External replay remains restricted to individually approved F8 in the qualified single-workbook Excel profile. The user confirms each effect. Hook observation cannot establish app receipt or the intended effect. Foreground verification and dispatch can race, and accepted Windows input cannot be recalled. External click injection remains deferred. [Acceptance evidence](docs/review-artifacts/2026-12-12/RPL-002A_IMPLEMENTATION_REPORT.md)
