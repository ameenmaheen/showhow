# PST-001-FIX implementation report

PST-001 architecture review passed seven of eight approved decisions. This correction addresses unsaved-work protection on `feature/workflow-persistence` from PDF-001 baseline `007ebda747f172064b4b1229e185b86baa659573`. The user later confirmed Windows desktop Batch A passed and Batch B failed. The user confirmed T01 Save, restart and reopen and T02 Update saved workflow passed on FIX. The final independent review passed for the combined milestone. See the [PST-001-FIX2 report](PST-001-FIX2_IMPLEMENTATION_REPORT.md) for the later correction and acceptance.

| Finding | Correction and regression coverage |
| --- | --- |
| PST-R01 | `SessionCoordinator::reserve` now uses the same authoritative dirty state as Open and close after verifying lifecycle and revision. The regression saves and opens a workflow, verifies a clean nonempty draft needs no discard approval, deletes the final step, and checks that stale and unapproved starts are rejected. It also checks that an approved startup failure preserves the dirty draft, and that saving the empty draft permits a clean replacement. |
| PST-R02 | `useRecording` binds deferred discard to the acknowledged starting session and revision. The latest accepted draft review can prove activation even if it arrives before the start response or after a quick stop. Failed or cancelled attempts retire without clearing pending text. Successful Open clears the old attempt before applying the loaded review. Tests cover failed activation followed by Open and new pending text, missed terminal reviews, cancellation, and matching successful activation. |
| PST-R03 | The Recording capture notice explains that screenshots remain in memory until the workflow is saved locally. |

## Verification

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | PASS |
| `cargo test --workspace --locked --offline` | PASS, 79 tests |
| `cargo test -p showhow-core --locked --offline` | PASS, 43 tests |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | PASS |
| `node --test scripts/test-workflow-text.mjs scripts/test-replacement-discard.mjs` | PASS, 6 tests |
| `node scripts/test-workspace-boundaries.mjs` | PASS |
| `npm.cmd run build` | PASS |
| `npm.cmd run tauri -- build --debug --no-bundle` | PASS |

No dependency or storage-format changes were needed. Day 1 evidence is unchanged.

## Targeted Windows 11 acceptance

Launch the corrected debug build using the [PST-001 desktop procedure](PST-001_IMPLEMENTATION_REPORT.md#windows-11-desktop-acceptance). Use synthetic workflows and keep two saved records available.

1. Open a clean saved workflow and verify a new recording can replace it without a discard prompt. Reopen the one-step workflow, delete its final step, then start another recording. Verify Save, Discard and Cancel are offered. Choose Cancel and confirm the empty, dirty workflow remains.
2. Open a saved workflow, enter pending title and manual-step text, and select a harmless external target. Choose Start and close the external target before confirming Discard so startup fails. Verify the pending values survive. Open a different saved workflow with explicit Discard, type fresh pending text, revisit Home and Recording, and wait for a refresh. Verify the fresh text remains.
3. Repeat with a valid target and approve Discard. Verify the old pending text is cleared only after the new recording activates. Stop the recording, verify the revised screenshot notice, then complete the original PST-001 save, reopen, Alt+F4 and failure-path checklist.

The [documented storage limitations](PST-001_IMPLEMENTATION_REPORT.md#remaining-limits) still apply. A failed redaction save can leave the previous saved file with sensitive pixels. First publication requires hard-link support, and atomic visibility does not establish power-loss durability or secure erasure.
