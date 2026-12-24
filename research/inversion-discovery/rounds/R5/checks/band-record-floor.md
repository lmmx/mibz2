# Check: R5 band-record-floor (independent adversarial check)

Status: FINAL (2026-12-24). Build-free (Python 3 + numpy; Lean for the candidate's lemma). Scripts and raw outputs:
`rounds/R5/checks/band-record-floor/`. Own code: nothing imports the inventor's `brf_*.py`. The Open oracle is the
shared replay `rounds/R3/forward-band-sim/fsim.open_bands`, validated here per block against block-costs.tsv.

## Verdict (for the principal)
- **Exactness: holds. No counterexample.** I rebuilt the forward band law from (L, p) only, as co-travel of row-adjacent
  retained rows. It equals Open's sealed bands on 8 fresh blocks, on 2 captured blocks with p inside a thick run, and on
  15 synthetic cases (periodic u^k including R = {p}, p at thick-run head / tail / interior / 0 / n-1, all-thin,
  all-thick, LIMIT 16/17 boundary, RLE1 quartets, arbitrary L). The literal law L2, L3 (bands partition segments), the
  maximal merge and the Lean minimality lemma all check.
- **Counts: confirmed.** Every decisive ratio transfers to fresh blocks within 0-6% (tour crossings 15%, informational).
- **B1 (per-band floor): valid as a lower bound, overstated as a conclusion.**
  - F0 = 0.48-0.99 ms reproduces. It bounds a stage that is handed finished band parameters.
  - A forward walk must handle its terminal events. The candidate's own B3 prices the cheapest lane handling at >= 2.5
    ms static, and predication at 5.1 ms (fresh).
  - At realised per-band prices, the V6 room left for P8 lane-steps is 0.64-1.87 ns/lane-step. P9.3 measured 2.85.
  - For P8-SIMD the question is moot: its lane-steps alone at 2.85 ns cost 35.4-37.6 ms, at or above V6 35.28, even
    with free per-band handling and no setup.
  - "Per-band handling cannot be what holds band-for-band constructions at Open's cost" is not shown. It is true only
    that the walk price binds first.
- **B2 (fewer records): STOP confirmed.** The ceiling is 3.55 ms = 0.44 bar. Even if the walks of the 15,604 merged
  non-literal bands were also skipped, it is 5.09 ms = 0.63 bar. Translation-piece and component records lose to
  per-visit resolution: 14.5% and 38.6% of m (fresh).
- **B3 (batched emitter BE): CONDITIONAL not sustained as a saving. BE is exact, but under-charged by 1.6-2.0x.**

  | BE (P8 workload) | static | realised | pessimistic |
  |---|---:|---:|---:|
  | candidate, ms | 2.51 | 3.70 | 7.24 |
  | check, ms | 3.13 | **5.97** (model) to 7.33 (measured anchor) | 7.69 (model R) to 9.45 (principal's P10.2 estimate) |
  | check, ns/band | 3.79 | 7.21-8.85 | 9.29-11.42 |

  - Against R4's M per-band lines (6.47), BE saves **+0.50 to -0.86 ms (about +-0.1 bar)**, not 2.77.
  - A **record-order / wiring interface change is required and unpriced (A-wireD)**: up to about one L3 MLP access
    per band, sign unknown, +-3.7 ms. Native measurement needed.
- **Family: unchanged, decided by the walk price.**
  - P8-SIMD M + BE costs 40.9-42.2 ms at R4's lane price with fresh drain, and 54.8-56.2 at P9.3's 2.85 ns. Both
    fail V6 35.28.
  - P10-SIMD (indicative), corrected at 2.85 ns/lane-step: lo / mid / hi 32.0 / 39.4 / 45.8 ms. That saves +1.41 /
    +0.49 / -0.30 bars. The candidate had 25.5 / 30.7 / 38.3 at the 1.77 lane price.
  - P10's break-even lane-step price at V6 (M setup) is 1.46-3.02 ns against 2.85 measured, so only the most
    favourable reuse composition passes. This is consistent with P10.4's cap of about 1 bar and the P11 kill line.

## Exactness attack (all passed)
| test | blocks / case | result |
|---|---|---|
| Open replay == block-costs (bands, short, long, final_nodes, steps, m) | fresh fit 17 73 150 173, held-out 239 275 317 348 | 8/8 |
| own co-travel law == Open sealed bands (D-starts, widths, I-starts, word lengths) | same 8 | 8/8 (26,327 bands) |
| band word bytes (first AND last row, oracle T) == Open's word | same 8 | 8/8 |
| every sealed band inside one maximal band / one R-component / one segment | same 8 | 8/8 |
| literal law: literal segment == one literal band == whole (component x piece); mixed segments | same 8 | 8/8; 0 mixed |
| tour return length == band word length | same 8 | 8/8 |
| p inside a thick run | captured 54 (p = tail of a 33-row run), 101 (interior of 3,024 rows) | all tests pass |
| periodic u^2, u^3, u^5 (bands 15-51); u^17, u^40 (R = {p}, one band of word length \|u\|) | synthetic, index ties | law == Open, words, L2, L3 |
| p at thick-run head / tail / interior / 0 / n-1 | arbitrary L, n = 60,284 (multi-cycle psi) | all pass |
| all-thin (m = n), all-thick (R = {p}), runs 16/17 alternating, (aaaa\xfb)^600, random text | synthetic | all pass |
| merged (maximal) records never join different buckets; span over a chunk/epoch cut | synthetic + source | ok; `wire_fwd_slow` handles spans that cross a cut (outq.rs:1114-1130) |
| LONG words without dedup (A-tape) vs packed-link code limit 2^(31-bits) | all 233 (block-costs) | 0 over; worst block 268 at 0.475 |
| MaximalMin.lean | `lean +leanprover/lean4:v4.37.1` | rc 0 |

## Recounts (fresh 8 vs the inventor's 8; `agg_fresh8.txt`)
| quantity | inventor | check | ratio |
|---|---:|---:|---:|
| maximal / sealed bands | 0.7247 | 0.7293 | 1.006 |
| internal boundaries / bands (x1 census 229,598 = 0.2773) | 0.2753 | 0.2707 | 0.984 |
| literal share of internal | 0.9335 | 0.9324 | 0.999 |
| internal crossing an R-component | 0.9923 | 0.9927 | 1.000 |
| tau pieces / maximal; tau resolve rows / m | 0.9755; 0.1376 | 0.9745; 0.1454 | 0.999; 1.056 |
| component pieces / maximal; resolve rows / m | 1.3769; 0.3867 | 1.3686; 0.3856 | 0.994; 0.997 |
| tour steps crossing a sealed boundary in a maximal band / m | 0.0022 | 0.0025 | 1.149 |
| non-literal segments / NL bands | 0.5223 | 0.5218 | 0.999 |
| P8 lane-steps per NL band | 33.37 | 34.72 | 1.040 |
| ideal queue: terminal group-steps / NL; q | 0.7068; 0.1652 | 0.7251; 0.1659 | 1.026; 1.004 |
| ideal: mispredicts / NL (h8 guard + c>=2) | 0.7166 | 0.7197 | 1.004 |
| segment-serial: terminal group-steps / NL; q | 0.8331; 0.1172 | 0.8341; 0.1134 | 1.001; 0.968 |
| segment-serial: mispredicts / NL (h0 + c>=2) | 0.9722 | 0.9753 | 1.003 |

Not in the candidate: seeded lanes (R4 left-margin seeds; the straddle walk ends in a refill slot without a record).
- X=256: 1.027 slots / NL band, mispredicts (h0 + c>=2 + second loop exit at c>=3) 1.022, idle 13.8%.
- X=64: 1.099 slots / NL band, mispredicts 1.091, idle 3.9%.
- Without seeds, lanes idle 41.0%, so the candidate's segment-serial mispredict count does not match the seeded drain
  that its own R4 lane-step lines assume.

## Uncharged or under-charged items in BE
- **U1. Record order and format (A-wireD is an interface change, not a neutral allowance).**
  - Open's `Band(u64)` is end:20 | dst:20 | code:24 (src/open.rs:80-101). Wiring walks bands bucket by bucket in seal
    order, sets span = end - previous end, and consumes byte a's queue sequentially (src/open.rs:1858-1932).
  - The queues are linked 1008-rank chunks of u16 ranks inside `out`. Their epochs are recovered from `Spill::cuts`
    by reading in order (src/open/outq.rs:1-20).
  - BE emits records in lane-completion order. Each record must therefore carry dst, I-start, span and code, which is
    74+ bits (16-B records; charged +2 uops and +8 B per record, +0.25 ms).
  - Wiring then needs a per-byte chunk directory, per-band epoch resolution, and one random queue read per band
    instead of one scattered link-write start. **Unpriced: up to +-3.7 ms** (827,858 x rand_hop_mlp_open_l3 4.45,
    i9p:4968). The native lane wires from a flat q array (harness lane.rs:441-451), so no family measurement covers it.
- **U2. Seed straddles.** +2.7-9.9% slot executions, and mispredicts 1.02-1.09 per NL band instead of 0.972.
- **U3. Slot operations missing from the 62 uops (+11):**
  - successor I-start: reload o, load the terminal piece's I base, add (3);
  - dst (1);
  - lane insertion: vpblendd takes only an immediate, so a variable lane needs vpblendvb, 2 uops x 4 vectors (+4);
  - deferred inline16 copy queue after the 8x8 transpose (3).
- **U4. Literal path.** The segment merge advance and the 2-stream split are not in the 10 uops (+8 per segment, about
  651K segments x1).
- **U5. Realisation factor.** x1.6 is P9.3's SIMD walk ratio. The slot is scalar refill code, so P9/P10's scalar 1.7-2.0x
  applies.
- **U6. Refill latency on the lockstep critical path.** The refilled lane's state must be in the vectors before the next
  group-step. The chain is tzcnt, store-forward reload, x' = e+1, restart-scan load, compares, initial state, then
  vmovd + vpbroadcastd + vpblendvb: about 30 cycles per terminal group-step (0.85-0.88 per NL band). It is free in the
  candidate's throughput model. Charged at 0 / 50% / 100% for F / M / R.
- **Minor.**
  - Malformed-input budget compare: +1 uop per group-step, about 0.15 ms.
  - A-tape: lane tapes are about 2x Open's deduplicated LONG tape. Spelling reads them from L2 on the i9 either way.
    Not priced; the code limit was verified above.

## Charged budget (`chk_price.py` -> `price_check.txt`; x1 pf, V6 35.28, replaced 43.33)

**Reproduction.** The candidate's formula on its own counts gives 2.510 / 3.699 / 7.241 (P8) and 2.240 / 3.428 / 6.970
(P10). On fresh counts the same formula gives 2.514 / 3.703.

**Corrected BE, P8 workload** (fresh counts):

| tier | config | ms | ns/band |
|---|---|---:|---:|
| F | static, ideal h8, x1.0, no latency | 3.13 | 3.79 |
| M | X~128 seeds, x1.7, 50% latency | 5.97 | 7.21 |
| R | X=64 seeds, x2.0, 100% latency | 7.69 | 9.29 |

Two anchors bracket the realised value:
- **Measured:** P10.4 scalar band control, 36 us/blk VM x paired ratio 43.33/236, gives 6.61 ms. Adding SIMD lane
  management (22.4 uops x 1.7) gives **7.33 ms**.
- **Principal's estimate:** P10.2's P8-SIMD refill + emission, 12 ms x1 VM, paired, gives 9.45 ms.

**Family substitution:**

| body | at R4 lane price, fresh drain (R4 check) | at P9.3's 2.85 ns/lane-step | V6 break-even lane-step |
|---|---:|---:|---:|
| P8-SIMD F + BE | 28.52 | 47.41 | 1.87 ns |
| P8-SIMD M + BE | 40.86-42.22 | 54.79-56.16 | 1.23-1.33 ns |
| P8-SIMD R + BE | 53.06-54.83 | 64.41-66.17 | 0.50-0.64 ns |
| P10-SIMD M setup (indicative; P10 lane stats are the inventor's, seeding increments from P8) | 26.55 / 33.17 / 38.67 | 31.96 / 39.41 / 45.75 | 1.46-3.02 ns |

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/checks/band-record-floor
python3 chk_brf.py 17 73 150 173 239 275 317 348 > fresh8.jsonl                       # ~1 s; exactness + counts + lanes
python3 chk_agg.py fresh8.jsonl ../../band-record-floor/counts8.jsonl > agg_fresh8.txt
python3 chk_edge.py > edge.jsonl                                                       # p in thick runs, periodic, synthetic
python3 chk_codes.py > codes.txt                                                       # code limit without LONG dedup
python3 chk_price.py fresh8.jsonl ../../band-record-floor/counts8.jsonl > price_check.txt
cp ../../band-record-floor/MaximalMin.lean /tmp/x.lean && lean +leanprover/lean4:v4.37.1 /tmp/x.lean   # PATH=$HOME/.elan/bin:$PATH
```
