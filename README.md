# ShowHow

ShowHow is a free, offline-first Windows desktop application in development. It will turn recorded desktop tasks into screenshot guides and share approval-controlled workflows in the `.showhow` format.

## Current status

ShowHow includes a Windows recording workspace with native input filtering, an in-memory action draft and a Rust-owned session shared by Home and Recording. REC-001-FIX desktop acceptance is pending. Screenshot capture, replay, redaction, PDF export and workflow interchange are future milestones. Windows 11 is the required target. Windows 10 testing is excluded and Linux X11 may follow Windows acceptance.

Run the built app from the repository root in interactive PowerShell with `Start-Process .\target\debug\showhow-app.exe -Wait`. See the [implementation report](docs/reports/FND-001_IMPLEMENTATION_REPORT.md) for offline build commands and acceptance criteria. Day 1's standalone feasibility code is in `spike/`.

## Documentation

- [Product requirements](docs/03_PRODUCT_REQUIREMENTS.md) and [development plan](docs/05_DEVELOPMENT_PLAN.md)
- [Architecture](docs/04_ARCHITECTURE.md) and [approved decisions](docs/DECISIONS.md)
- [Software design](docs/06_SOFTWARE_DESIGN.md), [IPC contracts](docs/07_INTERFACE_SPECIFICATION.md), and [test specification](docs/08_TEST_SPECIFICATION.md)
- [Progress](docs/PROGRESS.md) and [Day 1 feasibility evidence](docs/FEASIBILITY_REPORT.md)
- [Production foundation learning guide](docs/learning/01_PRODUCTION_FOUNDATION.md)
