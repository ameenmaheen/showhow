# 20-day development plan + 3-day buffer
Seven days of the 30-day competition period have elapsed per user. Relative day 1 is next development day; confirm actual submission cutoff separately.

| Days | Milestone | Exit condition |
|---|---|---|
| 1–2 | Environment and technical spike | Core capabilities tested or explicitly blocked; user GO decision |
| 3–4 | Architecture and base UI | Core interfaces, state machine, local project skeleton |
| 5–7 | Recording and screenshots | Explicit capture lifecycle, safe shortcut handling, reviewable screenshots |
| 8–9 | Workflow editor | Edit/reorder/delete/redact, save/load |
| 10–11 | PDF and sharing | Readable PDF, validated portable package |
| 12–13 | Replay engine | Controlled replay with target checks and cancellation |
| 14–15 | Safety and approvals | Per-action policy, emergency stop, failure tests |
| 16–17 | Linux X11 integration | Test on actual X11 session or document deferral |
| 18–20 | Hardening and packaging | Windows installer, offline smoke test, demo and docs |
| 21–23 | Buffer | Critical fixes/submission only; no new scope |

Feature-complete target day 15 for Windows; five days hardening/secondary platform. Schedule is an estimate, not a guarantee. Test Linux feasibility early during spike if environment exists. If spike fails, identify narrower scope or alternative Rust libraries; PySide6 is fallback only with user approval. Protect core guide + basic safe replay before advanced features.
