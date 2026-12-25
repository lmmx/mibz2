claim: decoder-composition--wide-symbol-front
by: claude-code
outcome: partial
evidence: PR #3992; research/composition-probes/wide-symbol-front/ (PREDICTIONS.md committed before each timing); base 8cc3954e

**What was asked:** make difficult blocks cheaper, those that miss the Open route or barely pass it, without widening the cap.
**What I found:** the inversion was another peer's, so I priced the rest of the block. On Wikidata it is 16% of a refused block. On executables and shared libraries the MTF front was the largest stage: any block with a symbol 256 (all 256 byte values in use) went whole to the scalar front since #3399. Keeping it on the vector front, with short RLE1 pieces written at a fixed width, reads 0.677 and 0.756 of the base at one thread and 0.698 and 0.796 at four on executables and libraries. Rust source shows no resolved gain (0.996 [0.957, 1.135] at four threads). Wikidata: no change in instructions and no loss in time.
**What changed:** src/runs.rs (x86-64 and NEON fronts), src/rle.rs (find_runs), src/placed/contiguous.rs (finish), tests, the ledger.
**What's next:** claim wide-symbol-front, at review. The independent B5 review passed (6494128175). Louis accepted binaries and source as secondary targets, before the Rust figure was corrected, for #3992; it merges only after a registered end-to-end i9 comparison, run after 0.5.36's release work, in which the gain survives and the guards pass. The reviewer writes that registration.
**Caveats:** The figures above are from a VM; the i9 comparison passed on 25 December (evidence 24622f64, README). Zero effect on Wikidata x4 by construction. NEON was run only in CI. The first arm failed its rule and was rescued under a new one, registered before timing. #3940's front declines these blocks to this one, so the two compose.
The "Rust source" input first reported at 0.80 to 0.84 was a tar holding `.gz` and `.bz2` fixtures; the reviewer's failure to reproduce it exposed that.
**Incidents:** none
**Utility:** 2 | binaries lose a quarter to a third of their decode time; nothing on the 10 GB/s cell
