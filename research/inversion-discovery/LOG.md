# Campaign log (append-only)

- 2026-12-24 15:40Z R0: corpus built (431 blocks, 233 Open); captures written for all 233 Open blocks
  (L, T, sa, lcp; F/T, single cycle, RLE1+CRC checked). Self-test: n 209,697,662, r 15,141,602,
  m 26,567,581, 0 mismatches with block-costs.tsv. VM baseline Open invert_runs 0.94-1.06 ns/row.
  Hole pricer run: Runs->Output budget 180.85 ms x1 (par_fused), 260.99 (direct).

## 2026-12-24 ~17:20Z: R1 nearly closed; P8 native body STOP (P9)

- R1 verdicts (checks in rounds/R1/checks/): periodicity-cyclic STOP (Q1 contract kept); visit-lower-bound
  IMPOSSIBILITY scoped (offset rules a0/a1 UNDECIDED); sadic-grammar STOP; orbit-ruling-sets STOP (lazy-claim
  CONDITIONAL <= 0.28 ns/step); kempa-lz STOP upheld with narrower scope; lyndon-cycle-splitting STOP partial,
  C-thin OPEN-CONDITIONAL (needs a run-only predictor); literal-streaks STOP (parked by price);
  cut-orbit-copy-lengths STOP; cylinder-copies STOP; compressed-permutation-ops STOP. Pending:
  group-motion-lcp, phrase-end-ranks, oracle-price-list check, rankers.
- P8 native: exact (233/233, CRC) in 8 kernel variants; band discovery measured 1.35-1.8x Open's replaced
  stages on the VM; the dependent-step floor alone is above them. STOP for the body, scope and reopen in
  principal/notes.md P9. Lesson for later waves: per-word-byte dependent lookups cost >= ~8 ns on this VM;
  elimination's sharing (2.67M node steps vs 12.07M word bytes) is why Open's construction is competitive.
- 2026-12-24 ~18:25Z: wave 2 complete (5 inventors, 5 checks, 2 rankers; checkpoint 7e5fc649). P10.2 recorded (prb emission decomposition: band control and step latency dominate, not emission). Lane: tower not admitted (P10.3). Wave 6 launched (wf_7ffaa000-285): completeness-audit, mtf-window, identifier-io-bound, a-ind-census, hybrid-regions; ranker computes the structure x floors frontier.
- 2026-12-24 ~18:50Z: wave 1 complete (34 agents; both R1 rankers: no lane candidate). Seeds recorded in MANIFEST R1 RANKING row. P10.4 (literal fast path, exact, ~1.5 ms) recorded.
- 2026-12-24 ~18:55Z: wave 7 launched (wf_061e3b96-a89): F2 obstacles (certificate, sources, delivery) + pair-quotient induction.
- 2026-12-24 ~20:15Z: waves 3, 4 and 5 completed and recorded in MANIFEST, with their rankers; the native lane is
  EMPTY from R4-2 and R5, and R3/R4-1 asked only for decision kernels. P11.1 is done:
  - the prefix-reuse scatter is avoidable exactly (staircase drop log);
  - the paid counts are recounted independently (the checker's K16 W2 1.228 is optimistic; my recount is 1.350);
  - the gather-free K-T16 floor is built in the harness (`FLOOR_KT`), exact on 233/233, 1.99-2.08 ns/lookup on the
    VM against 2.70-2.79 for gather;
  - the projected body is above the R5 kill line, so the forward band family is STOP at the bar and no body is
    built.
  Waves 6 and 7 are still running.
- 2026-12-24 ~20:25Z: R6 and R7 arrivals recorded. Launched R8 (wf_7af1ec60-de5), a narrow round of 2 inventors
  and 2 checks, not a mapping wave. Its changed premise is the measured gather-free select price, applied to R5 seed
  W6-1 (intra-block chains, the copy route's one open escape) and to the W6-3 residency closure.
- 2026-12-24 ~20:40Z: wave 6 completed (ranker: structure x floors frontier T1 101.88 / T2 92.51 / T3 80.76;
  spell_settle is the binding stage up to T2; native lane EMPTY). Checkpointed. Next: a narrow round R9 from the
  checked ranker seeds W7-1, W7-2 and W7-3; W7-4 is already covered by R8.
- 2026-12-24 ~20:45Z: launched R9 (wf_f0002c8b-273): 3 inventors + 3 checks from R6 seeds W7-1..W7-3.
- 2026-12-24 ~20:55Z: wave 7 completed. Its ranker found that the R8 intra-block premise omitted the source side,
  closing that window at realised select prices; the correction is routed to R8's checker through MANIFEST. F2's
  swing premise is the consumer K, which has never been measured. Next: a principal native decision measurement of K
  (paired VM ratio, reject-only), and R10 = W8-1 (resume-acquisition lower bound).
- 2026-12-24 ~21:20Z: P11.2 done. The realised F2 consumer K was measured natively (exact 233/233): K = 42.0-47.3 ms at the i9 by the cycle transfer, above R7's 38.6 kill line. The last F2 window is closed at measured realisation.
- 2026-12-24 ~21:25Z: R8 arrivals: intra-block-chains STOP (95.3 central vs 72.0); link-decoder-residency IMPOSSIBILITY scoped, check confirmed (Links->Output closed by probe count x price; the residency law is false).
- 2026-12-24 ~21:35Z: R8 complete. The intra-block-chains check confirms and strengthens the STOP (the realisable hint costs 2.76 ns per select; central 110.2 before acquisition).
- 2026-12-24 ~21:55Z: R9 complete, all three checks confirm STOP. T2 is unattained (frontier rho at T1 1.170). The spell/settle STOP hinges on settle <= 0.0664 ns/B. CER is exact but a value non-earn. Typed-hole handoffs recorded in P12.
