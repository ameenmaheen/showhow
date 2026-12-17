# ShowHow architecture

[ShowHow documentation home](../README.md)

UX-001 exposes separate views over the shared workflow session and places library management in a dedicated view. Deletion uses the existing persistence reservation and writer lock. The repository deletes only the validated, revision-matched private record.

RPL-001 keeps plan and approval policy in `showhow-core`. The Tauri worker owns a coordinator reservation and drives the controlled receiver in `showhow-platform` under the existing desktop mutex. The renderer supplies the workflow revision and approval identifiers. The renderer cannot supply a native HWND, screen coordinates, a native event tag, or a process to inject into.

## Approved design

ShowHow is an offline-first modular monolith. The React WebView calls Tauri IPC. The Rust application crate is the composition root. It constructs the core services and their adapters, registers the IPC commands, and owns their process lifecycle. The core defines the business rules and ports. OS-specific implementation lives behind those ports. This resembles an AOSP service boundary where the UI consumes a typed interface and the service owns policy.

| Package | Responsibility | Allowed ShowHow dependencies |
| --- | --- | --- |
| showhow-core | Domain state, errors, ports and future policy | None |
| showhow-platform | OS identification and future native integrations | showhow-core |
| showhow-infra | Local workflow storage, image and PDF infrastructure, and planned ZIP adapters | showhow-core |
| showhow-app | Tauri composition root and IPC | All three library crates |

The primary target is Windows 11. An X11 adapter may follow Windows acceptance. The Day 1 spike remains an independent reference. Future runtime data belongs in the user's application data directory. See the [approved ADRs](DECISIONS.md).

## Foundation milestone (historical)

FND-001 established the bundled Vite WebView, local-only Tauri IPC, platform metadata and the coordinator boundary. The current Windows adapter reports recording availability. The infrastructure crate prepares in-memory images and remains the boundary for later I/O.

| Diagram | Meaning |
| --- | --- |
| [System context](diagrams/architecture/system-context.mmd) | Runtime interaction |
| [High-level architecture](diagrams/architecture/high-level-architecture.mmd) | Runtime calls |
| [Crate dependencies](diagrams/architecture/crate-dependencies.mmd) | Compile-time dependencies |
| [Platform abstraction](diagrams/architecture/platform-abstraction.mmd) | Trait implementation and selection |

## Implemented in REC-001

The app injects a Windows target catalog, native input adapter, desktop lock and notification sink into the shared recording service. The coordinator owns lifecycle and draft state. Native hooks, the event pump and the mutex lease live on a per-session worker. The Recording feature uses typed IPC and reads backend snapshots independently of event delivery.

The session worker uses direct Win32 hooks and owns a native, nonactivating Recording/Paused indicator. It gates admission on indicator readiness and keeps the earlier draft reviewable until explicitly authorized replacement activates. Home, the sidebar and Recording share one revision-checked session reader with periodic recovery.

## Implemented in CAP-001

The coordinator attaches screenshot states to accepted actions only. A bounded background worker validates and captures the selected Windows window through an XCap WGC adapter. The infrastructure crate encodes a bounded memory-only PNG preview. Tauri exposes preview bytes separately from recording snapshots and validates the current draft. Screen capture remains opt-in. The Windows adapter rechecks the request through a platform-independent authorization port immediately before entering XCap.

## Implemented in EDT-001

On clean recording completion the coordinator converts recorded rows into an editable workflow with stable step IDs. A typed command permits scoped edits only in Idle at the current draft revision. Recorded steps retain typed action payloads separately from editable instructions. A manual step has documentation text and no action payload. The same coordinator owns capture assets and revokes thumbnail access when screenshots or their steps are removed.

## Planned execution and safety

REC-001 uses Win32 directly for recording because the spike rdev listener cannot provide the required lifecycle. CAP-001 uses XCap and image. RPL-D10 uses direct Win32 SendInput for the controlled receiver. PDF uses printpdf, models use Serde and JSON, and packages use ZIP. Review versions, licenses and offline compatibility as each dependency is introduced. Keep native callbacks nonblocking with bounded queues and cooperative cancellation. The replay emergency stop has a path independent of the WebView.

Recording requires explicit start and visible status, retains allowlisted input only, and excludes replay. Replay requires approval and stops on target mismatch, unexpected focus, cancellation or error. The foreground-to-injection race and earlier extra click remain unresolved. Imported workflows are untrusted data. Validate versioned manifest, actions and assets, bound archive expansion, enforce safe paths, and classify risks locally. Unsupported actions are blocked. Screenshots require review and full-region redaction.

See the [software design](06_SOFTWARE_DESIGN.md), [IPC specification](07_INTERFACE_SPECIFICATION.md) and [test specification](08_TEST_SPECIFICATION.md).


## RED-001 permanent screenshot redaction

React previews a rectangle and invokes a restricted local Tauri command after explicit confirmation. The application schedules blocking work off IPC, the Rust core validates the current editable Idle workflow and prepares the pixel edit, and infrastructure encodes the sanitized PNG thumbnail with the existing image crate. The session coordinator publishes the retained bytes and replacement thumbnail in a single revision-checked update. See [recording and editing sequence](diagrams/sequence/recording-flow.mmd) and [domain models](diagrams/class/domain-models.mmd).

## PDF-001 offline export

The main WebView submits its reviewed identity and content revision. The application requests an explicit destination in the Windows Save As dialog, then revalidates the draft. The core owns eligibility and the read lease. Infrastructure owns A4 layout, font and retained-image embedding, and staged file publication. The worker runs without the coordinator lock while the lease blocks new recording, draft edits and redaction. No destination or screenshot bytes are accepted from the WebView. See the [export sequence](diagrams/sequence/export-flow.mmd).

## PDF-001-FIX workflow text save

Controlled pending text lives above the Home and Recording views. The editor sends a single text-only batch through existing workflow IPC. Core validates the revision, text and step identities before applying any field. PDF export takes only an acknowledged Rust workflow revision after the user saves or discards pending UI edits. See the [export and save sequence](diagrams/sequence/export-flow.mmd).

## PST-001 workflow library

Tauri injects its local app data workflows directory into the infrastructure repository. Core defines the repository port, stored workflow DTOs, revision and dirty policy, and a coordinator reservation. Save snapshots current retained assets under the reservation. Load validates a complete record before replacing the active workflow. Filesystem work runs on a blocking worker outside the coordinator lock. See [persistence flow](diagrams/sequence/workflow-persistence.mmd).

## PKG-001 portable workflow boundary

Core owns the portable manifest and workflow rules. Infrastructure validates and reads the Stored ZIP and PNG entries without filesystem extraction. Tauri owns the file dialogs and one bounded candidate. React presents the candidate and uses the existing dirty-work confirmation flow. [Package sequence](diagrams/sequence/portable-package.mmd)

## CAP-001-FIX2 indicator isolation and FIX3 frame validation

FIX3 permits a nonempty intersection between the verified DWM frame and its associated monitor. WGC still captures the exact external HWND at the verified frame dimensions. Pixels outside that monitor are set to opaque black without rebasing frame coordinates. A disjoint monitor, unstable geometry, or disagreement with XCap still rejects the capture.

The Windows adapter allows the status popup to overlap the selected target when it can establish that the indicator is an independent, unowned ShowHow root and the target is an external foreground root. The pinned XCap WGC path captures the selected HWND's surface. The capture boundary comes from the window item and verified topology. Display affinity is an additional desktop-tool preference. Pointer admission still excludes the actual indicator rectangle.

## RPL-002A attended external replay

The Windows adapter adds a replay-specific target catalog beside recording. Tauri binds a resolved target to the immutable core plan and keeps that binding private. The external worker retains a process handle and watches window destruction while using its own hidden notification window. The core advances a submitted external input only after the user confirms its effect. Controlled-receiver delivery continues to require tagged receipt. The initial external profile covers one standard-user desktop Excel worksheet on a single display, with desktop qualification pending.

## RPL-002B worksheet click qualification

The core compares optional click profile and DPI metadata together with the existing physical client dimensions and coordinate space. The selected workbook remains backend-owned. The Windows adapter checks both the foreground workbook and the exact focused worksheet hit before pointer movement and again before click submission. Recording collects the optional metadata only for qualified worksheet clicks. See the [design](06_SOFTWARE_DESIGN.md#rpl-002b-external-left-click).

## Release candidate boundaries

React presents editor, library, and replay state through typed local Tauri IPC. Tauri owns native dialogs and composes the Rust core, Windows adapter and infrastructure. Core owns lifecycle, approval and portable-workflow policy. Infra owns bounded local serialization and PDF rendering. Windows owns WGC capture and native input. UI click markers are presentation metadata. PDF draws them separately from sanitized pixels. Neither path participates in replay.

RPL-002A desktop evidence is recorded in its dated implementation report. The RPL-002B and 0.1.0 release candidate desktop gates remain open. The controlled receiver and the qualified Excel profile are the supported replay targets. No runtime network service is part of the application architecture.

## Architecture at a glance

Arrows show runtime calls and adapter use. The crate dependency diagram above documents compile-time direction.

```mermaid
flowchart LR
    UI["React workspace"] -->|"Typed local IPC"| APP["Tauri application"]
    APP --> CORE["Rust core: workflow, state, approval"]
    CORE -->|"Platform ports"| PLATFORM["Windows recording, capture, replay"]
    CORE -->|"Infrastructure ports"| INFRA["Local library, ZIP packages, PDF"]
```

## RPL-003 and UX-003

Replay discovery maintains generation-bound selections for each qualified profile. Windows Calculator binds a system ApplicationFrameHost root to one visible CoreWindow with the Microsoft Calculator package application identity. The content must own GUI focus and the click hit. Native validation retains exact geometry, DPI, display, intervention, approval and outcome checks. Calculator F8, incompatible recorded profiles, and clicks without recorded qualification remain manual.

The Import and Export sidebar entries use existing package and export services. Saved exports load an exact Library ID and revision through a coordinator reservation. They never replace the open draft. The core rejects image-bearing exports of the current saved workflow while its redactions or screenshot removals remain unsaved.

## RPL-004 and UX-004

The Windows replay worker makes one foreground request after an approved executable action and released inputs. Its source must be the visible ShowHow owner. For an external observed input, it requests the reverse transition only while the bound target is still foreground. OS refusal leaves existing manual focus and timeout behavior in place. Focus requests neither arm native dispatch nor confirm outcomes. Existing quiet handoff, geometry, display, exact input observation and cancellation remain authoritative. [Windows foreground activation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow)

The Editor keeps one page heading and separates step numbers from instruction text. Replay keeps current approval and confirmation above a scrollable plan preview. Existing Save and Export actions, Library and sharing navigation are retained.
