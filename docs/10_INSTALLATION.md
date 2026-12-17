# Install ShowHow 0.1.0

[ShowHow documentation home](../README.md)

ShowHow was created by Ameen Maheen and is available under the [MIT License](../LICENSE).

**Download:** [ShowHow 0.1.0 Windows 11 x64 installer](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/ShowHow_0.1.0_x64-setup.exe) · [SHA-256 manifest](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/SHA256SUMS.txt) · [Third-party notices](https://github.com/ameenmaheen/showhow/raw/refs/heads/main/assets/release/v0.1.0/ShowHow-0.1.0-Third-Party-Notices.zip).

Use Windows 11 x64 and a standard user account. The submission setup contains the Microsoft WebView2 Evergreen offline installer. ShowHow has no end-user Python, Node.js, Rust or developer tool prerequisite.

1. Download the installer and checksum manifest using the links above. Open PowerShell in their folder. Compare the 64-digit output of this command with the `ShowHow_0.1.0_x64-setup.exe` line in `SHA256SUMS.txt`:

   ```powershell
   Get-FileHash -Algorithm SHA256 .\ShowHow_0.1.0_x64-setup.exe
   ```

2. Run **ShowHow_0.1.0_x64-setup.exe** after verifying the hash and obtaining normal permission under your Windows policy. This build is unsigned. Follow organization policy if Windows blocks it.
3. Select **ShowHow** from Start. The app should open at Home. In **Settings**, check screenshot capture preferences before starting.
4. To uninstall, close ShowHow, then use **Settings → Apps → Installed apps → ShowHow → Uninstall**. Save or export any work you want to keep before uninstalling. Check independently whether the local data you intend to remove remains.

Clean disconnected Windows 11 install, app launch and uninstall for the final installer are **NOT TESTED**. Earlier successful installation is recorded in the [final release notes](review-artifacts/2026-12-17/SHOWHOW_0.1.0_FINAL_RELEASE.md).
