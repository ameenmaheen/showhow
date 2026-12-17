# Development plan

[ShowHow documentation home](../README.md)

The approved internal target is a complete Windows 11 MVP by Day 10. Day 20 is the hard development deadline. These are relative development days. The competition submission cutoff remains unverified. Preserve the three-day buffer for critical fixes and submission work.

| Planned days | Increment | Exit condition |
| --- | --- | --- |
| 1 | Windows feasibility | Prototype evidence and preserved baseline |
| 2 | Production foundation | FND-001 builds and passes foundation acceptance |
| 3–4 | Recording slice | Explicit lifecycle, safe allowlisted capture, target and screenshot review |
| 5–6 | Workflow editor and redaction | Editable steps, complete-region redaction and local save/load |
| 7–8 | Export and sharing | Readable PDF and validated portable packages |
| 9–10 | Approval-controlled replay and integration | Target guards, cancellation and emergency stop verified with controlled fixtures; Windows MVP |
| 11–20 | Windows hardening and packaging | Lifecycle, DPI, display, installer and offline acceptance; optional X11 only after Windows acceptance |

The sequence after FND-001 is an implementation outline subject to feature specifications. Each milestone updates applicable documents and editable diagrams and records automated, interactive and pending evidence separately. [Day 1 evidence](FEASIBILITY_REPORT.md)

### FUT-001 ? User-approved target window resizing

Future replay enhancement. For a saved or imported workflow with validated recorded client dimensions, offer a separate, explicit resize approval for the selected and qualified external window. Show the current and requested client dimensions before asking for consent. Treat imported dimensions as untrusted. Reject unsupported sizes, windows or display contexts. After the OS resize settles, revalidate window identity, client dimensions, window DPI, system DPI, focus and the existing target guards before allowing replay. Keep the action manual if any value still differs or cannot be verified. Resizing never grants plan or step approval. FIX5 leaves target sizes under user control.

## Release roadmap

Qualify the final unsigned per-user Windows installer on a disconnected standard-user machine. Retain the remaining multi-monitor and DPI cases, external Excel input-observation limitations and foreground-to-dispatch race in release gates. FUT-001 approved target resizing, broader replay qualification, OCR, adaptive replay and Linux support remain deferred.
