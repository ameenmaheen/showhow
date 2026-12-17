# Proposed Git and publication plan

[ShowHow documentation home](../../../README.md)

The owner approved MIT licensing. Git closure and external publication still require explicit approval. Main and the working branch share base `05c75434078d3276e6fc2b0e050421a7b85ab282`.

1. Review the final patch, workspace status, tests, notices and checksums. Stage only reviewed source, tests and documentation with `git add -- <reviewed paths>`. Review `git diff --cached --check` and `git diff --cached`. Installer EXEs, ZIPs, checklists generated outside source, local caches and personal data stay out of Git.
2. After commit authorization, run `git commit -m "Release ShowHow 0.1.0"` on `feature/external-click-replay`. Verify main is still at the expected base, then run `git switch main` and `git merge --ff-only feature/external-click-replay`. Stop on divergence.
3. After tag authorization, verify that `v0.1.0` is unused and the tree is clean. Run `git tag -a v0.1.0 -m "ShowHow 0.1.0 Windows release"` and confirm it resolves to the reviewed main commit.
4. With separate external authorization, push main and the annotated tag without force. Prepare a GitHub Release using the final notes. Upload the installer, source review ZIP, third-party notices ZIP and SHA-256 manifest as release assets. Keep the review patch available to the owner.
5. Verify the published Releases page, installer and checksum URLs for the intended audience. Download the published asset and verify it against the final manifest before adding active direct installer and GitHub Releases links to README and the installation guide. Proposed URL paths appear below as plain text. Both public probes returned HTTP 404 during preparation.
6. Publish or submit only after final owner sign-off and review of competition requirements, permissions, size limits and any required media.

```text
https://github.com/ameenmaheen/showhow/releases
https://github.com/ameenmaheen/showhow/releases/download/v0.1.0/ShowHow_0.1.0_x64-setup.exe
```
