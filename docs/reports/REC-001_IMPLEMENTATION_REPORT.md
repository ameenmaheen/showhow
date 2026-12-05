# REC-001 implementation report

**Implementation complete. Windows 11 desktop acceptance PASS (all 14 checks user-confirmed). Independent static source review pending.**

## Baseline and scope

Branch `feature/recording-engine` starts at `d30ab162f7b2cc037e05735fae23d00be7d9cbe0`, the verified FND-001 merge and peeled `milestone/fnd-001-production-foundation` tag. The working tree was clean at branch creation. The feature adds a Windows recording workspace, window discovery, target selection, start/pause/resume/stop, and review of a bounded in-memory draft. Screenshot capture, redaction, PDF, persistent storage, packaging, replay, input injection, and Linux implementation are outside REC-001.

## Files and architecture

| Area | Created or modified |
| --- | --- |
| Core | `src/lib.rs`, `coordinator.rs`, `domain.rs`, `error.rs`, `ports.rs`, `recording.rs` and `recording/tests.rs` under `crates/showhow-core/src/` |
| Windows platform | `crates/showhow-platform/Cargo.toml`, `src/lib.rs`, `src/windows.rs`, and `src/windows/{catalog,exclusion,input}.rs` |
| Desktop composition and IPC | `src-tauri/src/{main,foundation,recording}.rs`, `src-tauri/build.rs` and `src-tauri/capabilities/foundation.json` |
| React | `src/app/App.tsx`, `src/lib/ipc.ts`, `src/styles/app.css`, `src/types/{foundation,recording}.ts` and `src/features/recording/{Recording.tsx,useRecording.ts}` |
| Lock and documents | `Cargo.lock`, architecture, software design, IPC, tests, ADR implementation note, progress, this report and seven diagram sources |

Core uses constructor-injected catalog, input, session lock and event ports. The authoritative coordinator owns snapshots and the latest draft. Windows owns all native identities and resources. The app composes adapters and translates requests and notifications through Tauri. React renders backend snapshots, requests explicit controls, and rejects older revisions and decreasing counts within a revision. No architecture ADR was replaced.

## Listener lifecycle and Day 1 reuse

Day 1 established the Win32 foreground plus root hit-test approach and a named session mutex. Its locked rdev 0.5.3 source under `src/windows/listen.rs` installs a global callback, calls key-name translation before delivering keypresses to the recorder, and waits in `GetMessageA` without an exposed shutdown and unhook path. The Day 1 recorder exited the process to stop. A wrapper would leave that API constraint in place. A helper process would add another lifecycle to supervise. REC-001 uses Win32 low-level hooks directly on the worker so allowlisting precedes domain event creation and the owner thread can explicitly unhook.

The service reserves Starting, acquires the Windows-session-local named mutex, resolves the token, builds the listener and enters Recording after readiness. The same thread pumps Win32 messages, polls target identity, processes batches and owns keyboard, mouse and target-destruction hooks. It moves to Stopping before clearing callback state, unhooking and releasing the mutex. Failed cleanup keeps the service in Stopping and retries with admission disabled. An abandoned mutex is surfaced as a startup failure and released, so the user can explicitly try again. App exit signals cancellation independently of ordinary input and joins the worker. User desktop acceptance confirmed repeated recording, native stop, process exclusion and active-session closure. Failure recovery and edge conditions still require broader validation.

The only new direct dependency is Windows-only `windows-sys = 0.61.2` (MIT OR Apache-2.0), already present transitively in the foundation lock. Features cover Win32 Foundation, GDI coordinate conversion, Security, LibraryLoader, SystemInformation, Threading, Accessibility, HiDpi, KeyboardAndMouse and WindowsAndMessaging. The lockfile adds the platform crate's direct edge without changing package versions.

## Target isolation, privacy and boundaries

Discovery scans at most 512 top-level windows and exposes at most 128 targets. It uses executable basenames and discovery ordinals, omitting window titles, paths, PIDs and HWNDs from IPC. Entries for ShowHow, invisible windows, tool windows, nonactivating windows, empty clients and unqueryable processes are excluded. Refresh invalidates older tokens. Startup resolves a catalog entry and checks its process creation time, thread and process identity. Active capture checks identity and observes target destruction. The target can be selected while ShowHow is foreground. Input is admitted only when the target itself is foreground, visible to the session and not minimized. Focus loss and minimization suspend admission without ending the session. Target destruction or loss of identity ends it with an incomplete draft. A move or resize uses the current client geometry for later accepted samples.

Left and right button-down and signed horizontal or vertical wheel events require the hook point to hit a window whose root is the selected target and to fall inside its client area. The worker uses a per-monitor DPI-aware context. F8 requires the selected foreground identity. Injected events, motion, arbitrary keys, repeat key-downs and modified function key combinations are ignored. F6, F7 and F9 are control signals only. The hooks pass all input through to Windows, so target applications can have their own function-key bindings. F10 is reserved for replay and has no REC-001 behavior.

Each accepted row has session ID, sequence, monotonic milliseconds, a closed action variant and a deterministic instruction string. Mouse rows include target-client pixel coordinates and client dimensions at admission. The recorded value uses relative coordinates and is separate from any future portable workflow schema. No recording data is persisted.

The ordinary callback batch is capped at 64 samples. A separate control slot gives F9 priority, and app shutdown uses an independent flag. Pause/stop establish an ordered boundary at the worker. The adapter disarms subsequent samples in a control batch and uses wrapping hook timestamps to reject buffered samples at or before rearming. UI commands use an eight-entry queue and a session ID plus expected revision. The latest draft is capped at 1,000 actions and the session at 15 minutes. Overflow, limit exhaustion, target loss or listener faults produce an incomplete outcome. Successful stop produces a complete outcome after confirmed cleanup. The lifecycle revision advances across session boundaries and is separate from action sequence numbers.

## IPC and events

Foundation commands remain registered. REC-001 adds `discover_recording_targets`, `start_recording`, `pause_recording`, `resume_recording`, `stop_recording` and `get_recording_draft`. IPC errors use a stable code and safe message. Session, progress and failure notifications are emitted as `showhow:session-changed`, `showhow:recording-progress` and `showhow:operation-failed` for the local main WebView. React uses notifications and fallback queries to refresh authoritative snapshots and drafts. CSP, origin restriction and popup denial are retained.

## Automated verification

Executed at the repository root using the local Cargo and npm caches and the x64 Visual Studio developer environment. Rust and Cargo were 1.100.1. The Tauri build used `CARGO_NET_OFFLINE=true`.

| Command | Actual result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS. 19 tests, 0 failures. Core 8, platform 5, app 6. |
| `cargo test -p showhow-core --locked --offline` | PASS. 8 tests, 0 failures. |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS. TypeScript and Vite. |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS. Built `target/debug/showhow-app.exe`. |
| `git diff --exit-code d30ab16 -- spike docs/FEASIBILITY_REPORT.md` | PASS |

Automated tests use mock listeners or pure Windows adapter functions. They do not start live desktop hooks. Day 1 experiments were not rerun. Seven editable diagrams were updated. SVG rendering remains deferred.

## Interactive Windows 11 acceptance

**PASS (user-confirmed).** All 14 checklist items passed, covering window discovery and selection, supported mouse and keyboard input, typed-text exclusion, shortcut and UI pause and resume, off-target rejection, F9 stop, draft review, consecutive sessions, target closure, cross-process exclusion, and closing ShowHow while recording. The user confirmed normal termination with no remaining ShowHow processes. These results are user-reported desktop evidence, separate from the automated verification above. Independent static source review is pending.

### Reproduction procedure

Use standard-user Windows PowerShell on the interactive desktop. Use only synthetic inputs against the test fixture. From the repository root, launch ShowHow and a harmless off-target window.

```powershell
Set-Location 'C:\Users\ameen\Documents\Workspace\ShowHow-bootstrap\ShowHow'
$exe = (Resolve-Path '.\target\debug\showhow-app.exe').Path
$first = Start-Process -FilePath $exe -PassThru
Start-Process calc.exe
```

In a **second Windows PowerShell** window (`powershell.exe -NoProfile -STA`), paste the following fixture. The colored panel is an inert click and wheel surface. Use the text box only for synthetic typing.

```powershell
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.Text = 'REC-001 synthetic target'
$form.ClientSize = [Drawing.Size]::new(440, 240)
$entry = New-Object System.Windows.Forms.TextBox
$entry.SetBounds(16, 14, 400, 28)
$panel = New-Object System.Windows.Forms.Panel
$panel.SetBounds(16, 54, 400, 160)
$panel.BackColor = [Drawing.Color]::LightBlue
$form.Controls.AddRange(@($entry, $panel))
$form.ActiveControl = $entry
try { [void]$form.ShowDialog() } finally { $form.Dispose() }
```

| Check | Procedure and expected evidence |
| --- | --- |
| Launch and Home | Confirm version and Windows/CPU details load. Session is Idle. Recording is Available. Five other capabilities remain Not implemented. |
| Discovery and selection | Open Recording, click Refresh windows and select the `powershell.exe` entry for the fixture. Prefer a desktop with one PowerShell-owned fixture window. ShowHow is not listed. |
| Start and supported input | Click Start recording and wait for Recording. Alt+Tab to the fixture. After a brief pause, left-click and right-click the blue panel and wheel over it. Press F8 once. Review expects left, right, scroll and F8 in that order. If hardware supplies horizontal wheel input, verify the corresponding signed horizontal row too. |
| Text privacy | Click into the fixture text box, type `REC001 synthetic 123`, then press Backspace and Enter. Only the admitted client click can add a row. The draft contains no typed characters or raw key data. |
| Pause and resume | In the fixture press F6, wait for the UI to report Paused, then click, scroll and press F8 there. The count stays fixed. Press F7, wait for Recording and verify the next fixture F8 adds exactly one row. Also test the UI Pause and Resume controls in a separate run. |
| Off-target isolation | In Recording, use Alt+Tab to Calculator, click a number and press F8. Neither input adds a row. Return to the fixture and verify an F8 adds one row. |
| External stop and review | With the fixture foreground, press F9. Confirm Stopping then Idle or just Idle if teardown is fast. The draft is Complete, ordered, and contains no control shortcuts. Inspect mouse coordinates, dimensions and wheel delta. |
| Same-process repeat | Without relaunching ShowHow, start again with the fixture and record one F8, then use Stop in ShowHow. The new draft has only that F8 and the first process ID is unchanged. |
| Target closure | Start again, focus the fixture and close it with Alt+F4. Expect Idle and an Incomplete draft explaining the unavailable target. Recreate the fixture and refresh before another start. |
| Cross-process exclusion | While the first instance is recording, launch `$second = Start-Process -FilePath $exe -PassThru` in the first PowerShell. Discover and select the fixture in the second instance and try Start. Expect its Incomplete draft to say another instance owns the session. Stop the first with F9, then start and stop successfully in the second. Close the second instance. |
| Close during capture | Start recording again in the first instance. Close ShowHow while active. Verify normal process exit with the commands below. Reopen ShowHow and verify a fresh fixture session can start and stop, demonstrating the desktop lock was released. Close all test windows normally. |

```powershell
$first.WaitForExit()
"First ShowHow exit code: $($first.ExitCode)"
if ($second) {
    $second.WaitForExit()
    "Second ShowHow exit code: $($second.ExitCode)"
}
Get-Process -Name showhow-app -ErrorAction SilentlyContinue
```

Expected after closing the instances is exit code 0 for each and no remaining `showhow-app` process. Record actual outputs and any unexpected draft counts. A second successful recording in the same process, followed by process closure and a fresh session in a new process, checks the visible lifecycle behavior. Desktop acceptance was performed by the user.

## Risks and handoff

The controlled desktop checks passed. Live hook timing under load, process exclusion in failure and abandonment scenarios, focus edge cases, mixed-DPI mapping, elevated or specialty applications, and teardown under failure still require broader Windows evidence. Win32 can silently remove a low-level hook that exceeds the OS callback timeout. Keep callback work bounded and investigate if action counts stall. Discovery labels use executable names and window ordinals, so windows from the same application can be hard to distinguish. A future milestone should improve target identification while preserving privacy. This is a non-blocking usability improvement. The foreground and hit-test rules observe Windows state at callback time. They do not establish future replay delivery guarantees. Keep Day 1's replay focus race and unexplained extra click open. Complete-region redaction, offline installation and shared workflow acceptance remain deferred.

For CAP-001, integrate at the core admitted-action and session-identity boundary. A separate bounded capture worker can correlate completion to session and sequence and discard stale results. Define screenshot approval, privacy, coordinate mapping and cancellation before enabling capture. CAP-001 has not started.

The working tree on `feature/recording-engine` contains 26 modified tracked files and 14 untracked additions. All REC-001 source, documentation and lockfile changes are unstaged. No commit, merge, tag or push was performed.
