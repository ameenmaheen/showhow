# Third-party notices and redistribution review

[ShowHow documentation home](../../../README.md)

The submission folder includes locally available upstream license and notice files grouped by component and version. The [license inventory](THIRD_PARTY_LICENSE_INVENTORY.md) records declared licenses, including Rust build dependencies. This inventory is intentionally broader than the executable's runtime contents.

- ShowHow includes React, React DOM, Scheduler, Tauri, Rust libraries and Noto Sans Regular. The font uses SIL OFL 1.1. See the exact local license texts in the submission folder.
- For the MPL-2.0 dependencies, include the license and point recipients to the corresponding source packages. The submission includes exact crates.io source links; verify the shipped component list, any local modifications and access to the corresponding published sources before distribution. [Mozilla MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/)
- Tauri built the setup using NSIS 3.13 and nsis_tauri_utils 0.6.1. Locally available NSIS and plugin notices are included. Confirm all incorporated stub and plugin terms in the final distributor packet.
- Microsoft documents bundling the unmodified Evergreen Standalone Installer with the application installer. The frozen ShowHow setup uses that method. Exact embedded payload signature and accompanying terms were not independently inspected. Verify them before public distribution and retain the applicable Microsoft terms and notices. [Microsoft WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)
- ShowHow is released under the [MIT License](../../../LICENSE), copyright 2026 Ameen Maheen. Third-party terms remain separate.

## Final distribution notices

The final submission packet includes the upstream texts available for the locked dependency versions, including serde_json 1.0.157, the Noto Sans OFL, installer tool notices and a corresponding source index. The index covers build and test dependencies as well as runtime dependencies. For MPL-2.0 components, provide recipients with access to the exact corresponding upstream sources and retain their notices. [Mozilla MPL FAQ](https://www.mozilla.org/en-US/MPL/2.0/FAQ/)

NSIS 3.13 and the installer plugin notices are retained. NSIS identifies separate terms for some compression components. [NSIS license and exceptions](https://nsis.sourceforge.io/License)

SignTool verified the staged Microsoft-signed WebView2 Evergreen Standalone Installer used during packaging. Microsoft documents this embedding method. Payload signature verification establishes provenance. The exact terms and accompanying notices for this runtime still need distributor sign-off. [Microsoft WebView2 distribution](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)

The owner approved the MIT License for ShowHow. Publication approval and final distributor review of third-party obligations remain pending.
