claim: scanner-post-a3-direct-u8-avx2
by: claude-code
outcome: done
evidence: `git rev-parse --is-shallow-repository` false after `git fetch --unshallow`; `git fetch origin '+refs/pull/*/head:...' '+refs/heads/*:...'` (1446 PR heads); `git cat-file -t` fails for ffac2b97, 02fe4c90, f97efb40, 4ccc15c4, fe95e11e; base 18d46bf8 and #1343's 3d2afb8a/881b3af5 resolve

**What was asked:** consolidate `scanner-post-a3-direct-u8-avx2` on the advisory Flag "its parked build `fe95e11e` and base `ffac2b97` are not on origin; push or record as lost before it is admitted".
**Decision:** narrow. The claim stays an idea at P2, its frozen stop test and done_when untouched. Its question gains a provenance paragraph: the parked stack is lost to origin (checked against every branch and every PR head, not only master), the VM gains are notebook-recorded priors rather than re-readable evidence, and the build path is a rebuild from the two notebooks on whatever #1343 and `u8-syms-handover-build` merge as, `G1_safe_sub` first. If the author pushes the commits, they supersede the note.
**Why not drop or defer:** the lever is still credible and priced (Station S is the 8W/10T binding station after M5; the transfer ledger gives ~1:1 VM-to-i9 on S), and the notebooks name each of the four mechanisms with a disassembly table, so a rebuild is bounded work. The claim's sequencing (after #1343 and u8-syms-handover-build) already blocks it correctly; losing the prototype changes cost, not value.
**Not done:** `u8-syms-handover-build` carries the same stranded `ffac2b97`; its own question already records that (premise 3), so no edit there.
**Addresses:** 2026-11-28-u8-syms-handover-build-consolidate.md
**Incidents:** none
**Utility:** 1 | turns an open "push or record as lost" into a recorded loss with a rebuild path; no decoder advance.
