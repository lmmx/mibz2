# Check: parse-vs-ranks (R5) -- independent adversarial check
Status: COMPLETE. Verdict: **STOP stands (IMPOSSIBILITY scoped, 10 GB/s), but the decisive frame-R count is mis-carried.**
Replace the frame-R RL argument by the parse-independent "B2 x residency price". Scripts: `checks/parse-vs-ranks/var_R.py`;
raw output: `checks/parse-vs-ranks/out_b.jsonl` (fresh blocks 202, 57 fit; 299, 268 held-out; none in the author's 16).

## Question
Is the IMPOSSIBILITY sound? Check B1 (W1 floor), B2 (first-visit law), the all-parse DP lower bound and C1-C4.

## Findings
1. **B2 is sound and is the real result.** Source time s+d lies in [1, q-1]. x_0 is never a source row, so every
   maximal run gets one crossing or step at its first visit at time >= 1. The only exception is a singleton {x_0}.
   The Lean core checks this claim. The nesting lemma (c_sigma lower-bounds any sigma-copy) holds because LF/psi keep
   order while lcp >= 1. Any earlier source is on one side, so "one-sided" is not a restriction.
   - Recount on 4 fresh blocks: fv = r - 1 on all 4 (56124/56125, 56419/56420, 63054/63055, 108334/108335).
   - W1/r on the same blocks: 0.75, 0.69, 0.70, 0.67.
2. **Frame L exclusion is robust.** It needs no DP: B2 alone x 2.85 = 15.14M x 2.85 = 43.2 ms > 28.92.
   At L2 (CA) it is 20.1 + bytes 3.56 + CRC 10.09 = 33.8 > 28.92, with no copy body charged. Only L1 (CA,
   residency-contradicted) depends on the 2-per-crossing charge, which the author concedes (dp_prices 28.07).
   C1 (CRC floor inside the Links->Output cap) is confirmed: holes-output.txt part2_links_output.par_fused.floors has
   crc 10.09 and stores 3.56.
3. **Frame R at RL 2.85: the "+16.3 EXCLUDED" is carried by an unnecessary charge.** dp_full R charges an IDX insert
   (1.33) on every stepped row. That is about 0.92 r x 1.33 = 18.5 ms, which exceeds the whole margin. The model is
   also inconsistent: its reach assumes an index of all earlier positions, while it charges inserts for copies and
   steps only. With a held index S, reach is <= the all-position reach (lcp-min property), so the DP with no step
   insert is still a valid LB for that sub-class. Re-run with only the charges the model needs (ns/run, table 0.86 included):

| variant | 202 | 299 | 57 | 268 | vs 4.76 |
|---|---:|---:|---:|---:|---|
| V0 author (2/crossing, step p+IDX, copy search+IDX) | 5.75 | 5.83 | 5.95 | 5.92 | over (reproduces 5.70-6.05) |
| V1 no insert on steps | 4.43 | 4.51 | 4.65 | 4.62 | **under** |
| V2 V1 and no insert per copy | 4.31 | 4.37 | 4.46 | 4.45 | **under** |
| V3 V2, 1 access/crossing (source rows stream from the time-ordered row array) | 4.12 | 4.16 | 4.23 | 4.20 | **under** |
| V4 V3 + 1 mispredict 3.65 (i9p:5146) per copy | 4.41 | 4.51 | 4.65 | 4.60 | **under** |
| V5 V1 + 1 mispredict per copy | 4.73 | 4.86 | 5.08 | 5.03 | straddles |
| V6 V3 + 25 ns per copy (P10 per-band handling analog, low end) | 5.73 | 6.07 | 6.49 | 6.32 | over |

   At RL, then, frame R is **not excluded by necessary charges**. Exclusion needs step inserts, per-phrase handling
   (the P10 analog, which is realisation evidence and not a proof) or a real index search cost. Each of these is
   plausible, but the claimed rigour is missing.
4. **Rescue (changed decisive argument; parse-independent).** Claim D allows one chain per block, so MLP needs >= 8
   interleaved blocks per core. A per-block select/run table holds r ~ 56-108K entries, >= 160 KB per block by the
   author's count. Eight such tables far exceed the 256 KiB L2, so the residency-consistent select price is L3 MLP 4.45
   (i9p:4968). Then B2 alone gives (r - 1) x 4.45 + table 0.86 = **5.31 ns/run > 4.76**: 15.14M x 4.45 = 67.4 ms,
   plus 13.02 = 80.4 ms > 72.0. No parse, copy or index charge is needed.
   - Premise: the run table is > 256 KiB / (interleave factor). A sub-32 KB-per-block select structure would break it,
     and none is known (the author's L1 note).
   - At the 2.85 price (L2-like lanes on >L2 data), frame R is CONDITIONAL, not excluded.
5. **Break-even (8.83 ns/run): CONDITIONAL, as the author says.** Nothing in this check contradicts that.

## Strongest objection
The headline frame-R exclusion at the "admissible" RL price rests on IDX inserts for stepped rows, which the model
does not need. With necessary charges only, the exact DP LB is 4.1-4.65 ns/run < 4.76 on 4 fresh blocks. The
verdict survives only through residency (L3 price x B2 r - 1 selects, 5.31 ns/run) or through P10-type per-phrase
handling.
