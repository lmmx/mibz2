claim: rle1-2load-filter-build
by: claude-code
outcome: done
evidence: PR #1567 (head df6c129a, CI bench comment, run 46259897573); origin/build/rle1-2load-filter-ship; prototype e82a7785

**What was asked:** ship the preserved 2-load `m1` AVX2 `find_runs` and raw-AVX2 `unrle` in `src/rle.rs` under the claim's frozen two-clause stop test.
**What I found:** Clause 1 passes. Clause 2 fails, so the result is **STOP** (dead-end row added).
- *A real fix:* the prototype's `reserve(n + 512)` broke the worker ledger (`trace::tests::ledger_matches_a_workers_buffers`, 141028 vs 140132). The head keeps `n + 64`. A `room!` check grows only when the remaining input must overflow (`r` bytes give at least `r - r/5`); otherwise it finishes in `unrle_scalar` (< 480 bytes left).
- *Clause 1 (exactness, B5, codegen):*
  - new tests: two runs at offsets `0..=130` × gaps `0..=70`; 2/3-letter interference; capacity == `n + 64` whenever the output fits; a roomy-buffer decode so the AVX2 expansion runs at short lengths; a Miri test of both `room!` branches;
  - Miri passes scalar *and* with `-Ctarget-feature=+avx2,+bmi1` (probe confirmed AVX2 detected);
  - objdump as frozen: 4+1 `vpcmpeqb` and 0 `vpand` in find_runs; unrle has no memcpy/memset and its `vzeroupper` only at cold `grow_out` and the tail call.
- *Clause 2 (CI paired, EPYC 7763, 10 rounds):*
  - gains: RLE1 stage −56.5% (−57.0, −56.0) on the wikidata blocks; text 1T −5.9%, 2T −3.7%; onebyte and runs −3.0..−4.3% at 1/2/4T; wikidata 1T −1.8%; no primary loss beyond noise;
  - failures: `random` +2.6% (1T), +5.1% (2T), +3.9% (4T) beyond noise (bar: secondary ≤ 2%), and runs 2T RSS +0.6% (bar 1.005x). It would also fail PERFORMANCE-POLICY §2 at random 2T (> 5% with text's 2T gain under 2×).
**What changed:** no `src/` merge (PR #1567 closed, branch kept); `dead-ends.tsv` row; surface row R; new open claim `rle1-2load-random-discriminator` (P2).
**What's next:** on random, RLE1 is 0.6% of the decode (`examples/phases`, 4-vCPU Intel VM: 0.29–0.35 c/B head ≈ base; MTF 55%), so RLE1 cannot explain +2.6% wall. The successor runs a placebo arm (new kernels compiled, old ones dispatched) to tell layout from mechanism, then re-registers. Do not re-run `df6c129a` unchanged.
**Caveats:** the layout explanation is a hypothesis; the local 8-round VM A/B (all hashes equal) was too noisy to decide anything.
**Incidents:** none
**Utility:** 2 | a −56% RLE1 kernel, exact and Miri-checked, held back by a discriminable secondary loss; the ledger bug would have shipped silently from the prototype.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** confirming AVX2 really ran inside Miri. **Friction:** none.
