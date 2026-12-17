# ShowHow 0.1.0 final distribution record

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. Branch: feature/external-click-replay. Base: 05c75434078d3276e6fc2b0e050421a7b85ab282.

## Artifacts

The local packet is `target/submission/ShowHow-0.1.0-final/`. It includes the following files:

- `ShowHow_0.1.0_x64-setup.exe` is the final offline Windows 11 x64 setup. It contains the ShowHow MIT license and the offline WebView2 setup.
- `ShowHow-0.1.0-Final-Review.zip` is the final source snapshot, including untracked source and documentation, the MIT license and the review manifest.
- `ShowHow-0.1.0-Third-Party-Notices.zip` contains the upstream notice copies and corresponding source links.
- `ShowHow-0.1.0-Final.patch` contains the full working-tree Git diff against the base, including new files.
- `SHA256SUMS.txt` verifies the artifacts above. The packet also includes the release notes, competition materials, installation guide, dependency audit evidence and distributor checklist.

## Verification

- The owner confirmed completion of all RPL-004 and UX-004 desktop acceptance. The final build adds the subsequently approved MIT license and author attribution without changing replay or sharing behavior. The Settings attribution passed a synthetic Tauri UI check.
- Earlier user evidence records successful ShowHow installation, Calculator recording, PDF export and .showhow export. **Clean-machine installation, launch and uninstall of the final installer are NOT TESTED.**
- 127 Rust tests passed, 12 opt-in tests were excluded, and formatting, Clippy with warnings denied and the production TypeScript/Vite build passed.
- The final audit returned zero advisories across 279 locked Rust package/version pairs and zero npm findings. The installer uses the existing serde_json 1.0.157 security patch.
- SignTool verified the Microsoft signature on the staged Evergreen standalone installer. The staging file reports version 1.3.327.23, which is the setup executable's file metadata, and SHA-256 `00e9d4b9a1fc262393234092f4aa5ec565479caed2801d2df01634a7429674eb`. The ShowHow setup is unsigned.
- The earlier installers and their separately named hash manifests remain historical. The evidence for the final accepted source is in the [RPL-004 and UX-004 review](RPL-004_UX-004_IMPLEMENTATION_REPORT.md).

## Publication gates

- The owner approved the [MIT License](../../../LICENSE), copyright 2026 Ameen Maheen. The attribution appears in the README, user documentation and Settings. Third-party terms remain separate. The local packet includes 519 collected notice files, including the patched serde_json texts, corresponding sources and the canonical terms referenced by the source headers where applicable. Confirm exact WebView2 redistribution terms, along with any remaining distributor obligations, before publishing. [Third-party notices](THIRD_PARTY_NOTICES.md)
- Public probes of the GitHub Releases page and proposed installer asset both returned HTTP 404. The README and installation guide point to this local artifact record. Direct public links can be activated only after approved publication and successful checks of the actual asset and checksum. Do not add release binaries to Git.
- Confirm competition requirements, unsigned-installer policy and any submission media. Follow the [approval-gated Git and publication plan](GIT_AND_PUBLICATION_PLAN.md). Nothing was committed, merged, tagged, pushed, published or submitted.
