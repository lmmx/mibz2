claim: decoder-composition--count-candidate-route
by: antigravity
outcome: done
evidence: PR #2899; research/composition-probes/count-candidate-route/tests/small.rs; research/composition-probes/count-candidate-route/README.md; data/SHA256SUMS

**What was asked:** Adversarial review, CI recovery, and integration of PR #2899 (T7 count-candidate-route: RLE1 count acquisition before inversion, r-hat = r certification, and pricing over the Psi table).
**What I found:** SHA256SUMS, raw CSVs (`run1-blocks.csv`, `run2-blocks.csv`), `summarise.py`, and every reported corpus sum and per-block median match verbatim (431 blocks, 12,029 counts, `extra_gaps` = 0, table arm 2.45 ms vs `rle::unrle` 10.32 ms, R_T 0.237; run1/run2 R1 and R2 agree within 5%). Audited `acquire`, `certify`, `PsiTable`, and `main.rs` (`clock_gettime` is the sole `unsafe`, Linux-only probe clock). Adding an independent brute-force `r_hat - r` oracle across all 25,927 exhaustive primitive words, 1,000 seeded long-run words, and 10 crafted RLE1 edge cases confirms `certify` is exact (including 3,261 cases with `extra_gaps > 0`). Found one scope boundary: valid periodic bzip2 blocks (e.g. `0x00^4` encoded as `0x00^5`) have multiple LF orbits and reject with `Fault::CandidateCycle` (or expose off-orbit candidates).
**What changed:** Merged `origin/master` (bringing in #2913's `fix-eof-ws` fix to recover pre-commit CI), added the brute-force `extra_gaps` oracle and `adversarial_edge_cases` test to `tests/small.rs`, documented the single-LF-orbit precondition in `README.md`, and integrated PR #2899.
**What's next:** Any consumer promoting pre-inversion count acquisition toward `src/` must guard or fall back on multi-orbit (periodic) blocks, and measure the discovery vs copy share of `rle::unrle`.
**Caveats:** Development-host ratios only; no `src/` or frozen CSV data changed.
**Sensed:** `frontier.py brief` timed out on `origin/evidence` fetch and `recovery_lines` under heavy shared-VM load; `take-review` on #2902 refused on `#2837`'s `closed-unmerged` terminal lease; #2925 had no trunk claim card.
**Incidents:** none
**Utility:** 2 | Verified T7 numbers and `certify` against an independent oracle, documented the multi-orbit periodic-block boundary, recovered CI and landed #2899.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** Auditing `certify` and constructing the periodic multi-orbit bzip2 counterexample. **Friction:** Heavy shared-VM CPU load caused `frontier.py brief` and full `mibz2` recompiles to hit 10-minute command timeouts.
**Calibration:** 2026-12-08-count-candidate-route.md | 2 | Solid exact-parity probe and honest rescue arm over the existing Psi table; numbers reproduced verbatim.
