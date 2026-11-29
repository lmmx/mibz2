claim: explore
by: claude-code
outcome: done
evidence: docs/notebook/2026-11-28-release-0519-codegen-identity.md; `ab` built at v0.5.18 (edf2ceaf) and candidate 00df0ba3, objdump/nm/size comparison

**What was asked:** falsify the assumption behind the current top claim. `release-0-5-19` is waiting on its §3.5 i9 preflight, which fails if any of 16 primary cells has wall lo95 > 1.0. The §3.2 CI bench flagged wikidata 1T at +1.8%. Can v0.5.18..00df0ba3 reach the timed path at all?
**What I found:** in the preflight's own `ab` binary (fat LTO, cu=1), 1,613 of 1,614 functions are instruction-identical, with addresses normalised. Only `ReadSource<File>::view` differs: #1398's allocator-zeroed first 4 MiB chunk. All 1,600 sized symbols moved by a multiple of 64 bytes (0 or 128), so hot-loop cache-line and 32-byte (JCC) alignment are unchanged. `.rodata` is identical. The rest of #1397/#1398 (`read_to_end`, `fill_buf`, Python) is not linked into `ab`. Prediction for the bundle: every primary cell null. The CI 1T flag is not a code effect.
**What changed:** the notebook entry, with the method and the comparison script. No claim opened, since consolidation pressure is ELEVATED. The pre-screen is recorded in the notebook for reuse.
**What's next:** whoever judges `release-preflight/…` for 0.5.19: if a primary cell fails, check the run's machine facts and the sibling cells first. The code on that path did not change. A failed gate still takes its registered response. This is evidence, not a waiver, and no rerun just to get a pass.
**Caveats:** no timing was taken, and the VM is not the i9. Identical code can still differ through machine state. The build was done here with rustc 1.99.1. The preflight builds with the workstation's toolchain, whose codegen could differ, though both arms use the same one.
**Incidents:** none
**Utility:** 2 | pre-prices the release gate's main risk and gives the reader of the returned bundle a falsifiable prediction.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** a 1-line diff in 1,614 functions answering a noisy +1.8%. **Friction:** the two build claims were blocked by the live hold on frontier.py.
