# Competition submission preparation

[ShowHow documentation home](../../../README.md)

Date: 2026-12-17. ShowHow 0.1.0. Working branch feature/external-click-replay. Feature development frozen.

The local submission folder is `target/submission/ShowHow-0.1.0/`. It contains the existing offline installer and frozen build-time review archive, updated documentation, release and demo material, notices, exact source links and submission-relative SHA-256 hashes. The archive retains its original source manifest. Documentation finalized after the build is supplied separately. Existing implementation reports and Day 1 evidence are preserved.

## Verification

- Installer and source archive matched their recorded SHA-256 hashes. Every source ZIP entry was checked against its embedded manifest. Installer version resources identify ShowHow 0.1.0. Existing setup is unsigned.
- npm registry audit of the frozen lockfile, including development dependencies, returned zero vulnerabilities.
- OSV batch query returned complete results for 279 unique crates.io package/version pairs from the locked x86_64-pc-windows-msvc ShowHow application tree, including build edges. Three advisories affect serde_json 1.0.154. They describe invalid RawValue serialization through a map, stack exhaustion while parsing untrusted input, and invalid UTF-8 in an error path involving boolean map keys. The first two list 1.0.157 as the first patched version and the third lists 1.0.156. Treat these as an unresolved release security gate. Reachability across library, package and framework paths has not been established. No runtime attack reproduction was performed. [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) · [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) · [RUSTSEC-2026-0659](https://rustsec.org/advisories/RUSTSEC-2026-0659.html)
- Candidate desktop acceptance and clean-machine offline install, launch and uninstall are **NOT TESTED**. Earlier milestone results remain historical evidence.

## Publication gates

1. Authorize a narrowly scoped security update outside the freeze, then resolve to a patched compatible serde_json version, re-audit, run regression tests and rebuild the installer and checksums. Hold external distribution meanwhile.
2. Decide the ShowHow project license and publisher identity. Confirm actual competition rules, deadline, size limits and required media. The supplied demo script uses synthetic data. No demo recording is included.
3. Complete third-party redistribution review and desktop acceptance on the exact artifact to be distributed. Evaluate unsigned installer acceptance under the competition rules.
4. Approve Git closure, publication and submission separately. See the [proposed sequence](GIT_AND_PUBLICATION_PLAN.md).

## Patched candidate

The pre-patch scan above is retained as historical evidence. See the [serde_json security update and re-audit](SERDE_JSON_SECURITY_UPDATE.md) for the current build and checksums. Desktop acceptance, licensing and publication approval are separate gates.

## Final handoff

The historical submission snapshot above remains intact. Use the [final distribution record](FINAL_DISTRIBUTION_REPORT.md) for the accepted RPL-004 and UX-004 artifacts, the current dependency verification and owner decisions.
