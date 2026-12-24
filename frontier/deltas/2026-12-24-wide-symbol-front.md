claim: decoder-composition--wide-symbol-front
by: claude-code
outcome: partial
evidence: PR #3992; research/composition-probes/wide-symbol-front/ (PREDICTIONS.md committed before each timing); base 8cc3954e

**What was asked:** make difficult blocks cheaper, those that miss the Open route or barely pass it, without widening the cap.
**What I found:** the inversion was another peer's, so I priced the rest of the block. On Wikidata it is 16% of a refused block. On executables and shared libraries the MTF front was the largest stage: any block with a symbol 256 (all 256 byte values in use) went whole to the scalar front since #3399. Keeping it on the vector front, with short RLE1 pieces written at a fixed width, reads 0.677 and 0.756 of the base at one thread and 0.698 and 0.796 at four on executables and libraries, 0.80 to 0.84 on Rust source. Wikidata: no change in instructions and no loss in time.
**What changed:** src/runs.rs (x86-64 and NEON fronts), src/rle.rs (find_runs), src/placed/contiguous.rs (finish), tests, the ledger.
**What's next:** claim wide-symbol-front, at review: the independent B5 review (changed unsafe in src/runs.rs and src/rle.rs), then CI at that head with the AArch64 job, then merge. An i9 breadth run can ride with a later release sweep; Louis asked on 24 December that it take no release-critical i9 time ahead of the existing candidates.
**Caveats:** VM only. Zero effect on Wikidata x4 by construction. NEON is type-checked here, not run. The first arm failed its rule and was rescued under a new one, registered before timing. #3940's front declines these blocks to this one, so the two compose.
**Incidents:** none
**Utility:** 2 | binaries lose a quarter to a third of their decode time; nothing on the 10 GB/s cell
