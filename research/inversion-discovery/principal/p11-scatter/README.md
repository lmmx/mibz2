# P11.1: can the gather-free forward band simulation (P10-SIMD, K-T lanes) avoid the prefix-reuse scatter writes?

Status: FINAL (2026-12-24, principal). Build-free: Python mirror of harness `Fsim::build` + `simulate_prb2` on the
captures; mechanism inputs only (maximal L runs + primary row). **All costs below are MODELED CPU time (x1 ms pf, i9
cost-map prices); nothing here is a measured whole-call throughput.** No native build, no VM timing, no i9.

## Answer
1. **Yes, the scatter is avoidable, exactly.** P10's reuse needs only the prefix-min *staircase* of the frame path.
   That is the depths where the running right-margin minimum strictly drops, with the state one step earlier. It
   does not need the per-depth cache (cy, cp, cpm, cb) that forces per-lane scatter stores in AVX2.
   - Restart law (from the harness logic): for a band offset g, j = #{k : cpm[k] >= g} = the depth of the lowest
     staircase point with value < g. The restart state is the one stored with that point.
   - For an unclipped successor (g = v_j + 1), the restart row is the first row of the next ORIGINAL piece.
   - The word prefix is the previous band's word prefix, already on the tape (one memcpy at refill, already charged
     in P10.2's ~5 ns/band record realisation).
2. **Counts (24 fresh blocks, ids in `ids24.txt`, 12 fit + 12 held-out, none used by P8/R4/R5).** Bands equal
   block-costs.tsv on 24/24, and every variant emits bands identical to P10 (asserted).

   | variant | own / P10 | lane-steps / P10 | fallbacks | notes |
   |---|---:|---:|---:|---|
   | unbounded staircase (memory stack) | 1.0000 | 1.0000 | 0 | drops 0.0666 per own lookup, max stack 11, pops 0.38 per band |
   | **drop log**: per group-step, unconditional contiguous stores of (dr, i\|o) + a drop-mask byte; refill extracts the lane's drops | 1.0000 | 1.0000 | 0 | own part <= 919 steps, so a 1024-step ring loses nothing |
   | register window, last 3 drops per band (blends) | 1.0128 | 1.0140 | 321 | needs ~10 slot YMM per 8-lane group, so it spills |
   | last 2 / last 1 | 1.068 / 1.326 | 1.074 / 1.357 | 1,542 / 7,143 | |
   | cache reset per comp (lanes own comps) | 1.265 | 1.279 | - | R5 check: 1.262 |

   Drop-log cost:
   - ~0.75 uop per lane-step (2 vector stores + movemask + byte store + pack), i.e. 0.038 ns at R4's 0.0513 ns per
     uop.
   - Plus ~1 ns per non-literal band of pext/lzcnt decode at refill.
   - Against the R5-A2 scatter allowance of 0.25 ns per own lookup (M tier).
3. **Independent recount of the paid lane-step factor (schedules; `sched.py`, `sched2.py`, `sched3.py`).**

   | schedule | paid / native lane-steps |
   |---|---:|
   | chunk-spanning, published-start straddlers, K16 W2 X=256 (R5's config) | **1.350** (R5 checker c1: 1.228) |
   | K8 W2 X=512 | 1.150 (checker: 1.121) |
   | per-comp units, cache reset per unit | 1.495-1.741 |
   | new: guided chunking from remaining rows only (sizes [128, 1024]), K8 W2 | **1.114** |
   | guided chunking, K16 | >= 1.76 (heavy chunks dominate a two-block group) |

   Why the K16 W2 figure differs: the checker's chunk run carries the frame cache across units in row order, which
   one lane cannot do when units go to different lanes. Its model is optimistic.
4. **Ledger (`price.py` -> `price.txt`).**
   - Fixed terms: R4 M fixed 11.16, P10.2 records 5 ns/band, P10.4 scalar control split (literal 6.09, non-literal
     15.15 ns), seeds 3.68 ns, misc 0.59, residency +0.01..+1.21.
   - V6 frozen budget: 35.28 (replaced 43.33, bar 8.05).

   | pairing (kernel price consistent with its schedule) | central ms | V6 margin | bars |
   |---|---:|---:|---:|
   | K-T16 static M 1.766, K16 W2 X256 (my recount), drop log | 36.66 | -1.38 | 0.83 |
   | K-T8 ~R tier 1.99, K8 W2 guided, drop log | 35.59 | -0.31 | 0.96 |
   | K8 W2 guided at the K-T16 price 1.766 (inconsistent, optimistic) | 34.46 | +0.82 | 1.10 |
   | any schedule at F 1.33 (all core work hidden under one L2-MLP hop) | 32.3-34.0 | +1.3..+3.0 | 1.16-1.38 |
   | any schedule at the only measured SIMD walk realisation (P9.3 walk16 2.85) | 39.9-43.3 | -4.7..-8.0 | 0.00-0.42 |
   | scatter-emulated per-step cache instead of the drop log | +1.1 to +1.4 ms on every line | | |

   - An unmeasured literal-band sweep allowance (literal bands as a branch-free merge of comp and piece boundaries,
     1-2 ns per event) moves lines by -1.05..+0.70 ms.
   - SIMD lane extract/insert at the refill, which R5 calls unavoidable without scatter, is NOT in these lines. It
     would only add cost.

## Verdict
**Scatter question RESOLVED: avoidable, exact (drop log), worth about 1.1-1.4 ms.**

**The family does NOT earn the frozen V6 budget at consistent static prices.** The central result is 0.83-0.96
bars, i.e. 0.3-1.4 ms short of 35.28. It earns only if the K-T core work is fully hidden (F tier), and it fails at
the only measured SIMD walk realisation.

So, by the lane rule, it is **not admitted to the native harness**, and no paired VM kill test is run. A VM test
can only reject, and the modeled line already misses at realistic prices.

The binding terms are not the scatter. They are:
- the K-T lane-step realisation;
- band control, 8.4 ms (scalar split; SIMD can only add);
- the fixed table/balancing/pieces cost, 11.16 ms;
- band records, 4.14 ms.

Together these are about 24 ms of non-walk terms against 35.28. This agrees with P10.3, P10.4 and the R5 check.

**Reopen** only with one of:
- (a) a measured K-T lane-step at or below ~1.5 ns all-in on the i9 (i9-dependent; not available in this campaign);
- (b) a constructor change cutting the non-walk terms (control + fixed + records) by >= 2 ms with exact bands;
- (c) a schedule with paid factor <= 1.05 at K16 and L2 residency.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/principal/p11-scatter
python3 -B stairlast.py $(cat ids24.txt) > tl24.jsonl && python3 agg.py tl24.jsonl   # ~10 s
python3 -B sched.py $(cat ids24.txt); python3 -B sched2.py $(cat ids24.txt); python3 -B sched3.py $(cat ids24.txt)
python3 price.py > price.txt
```

## Addendum: the measured gather-free K-T16 floor (VM, reject-only), 2026-12-24 ~20:10Z
This is the one unmeasured price the rankers named (R4 RANKING-1 pre-screen; R5 U1). It is measured here as a floor
in the existing harness, not as a candidate body.
- **Kernel.** `simd::kt16` in `harness/src/bin/lane.rs`, enabled by `FLOOR_KT=1`, next to the gather floor
  `FLOOR_SIMD=1`.
  - One 16-B record per balanced piece: tgt:24 | byte:8, g or terminal mrel, s1 | s2, s3 | mrel:16.
  - 2 x 8 lanes; per group-step, 8 x 128-bit loads, 4 inserts and a 4x4 transpose. No gather, no scatter.
  - Window compare and blends as R4 specifies; literal bands finish in the scalar refill.
  - Unsafe code: record loads only, with bounds asserted before entry (tgt + 3 < n, starts in range).
- **Exactness.** All 233 blocks pass, with 0 blocks needing the u16-limit fallback. Margins 25,739,723, successors
  52,098,602,939, word bytes 977,553,463 and lookups 12,072,613 match the scalar reference, the same sums as the
  gather floor.
- **Run.** `FLOOR_SIMD=1 FLOOR_KT=1 lane stage CORPUS 3 8 bal`. Raw output is in `kt16_stage.err` and
  `kt16_stage.csv`; the run is in-process and per-block interleaved with Open C0 (94.1-99.4 ms).

  | floor (VM) | ns per lookup | ns per lane-step (excl. 458,991 literal lookups) |
  |---|---:|---:|
  | gather walk16 | 2.70-2.79 | - |
  | **K-T16 gather-free** | **1.99-2.08** | **2.07-2.16** |

  K-T16 costs 0.75x the gather floor. The record build, done naively with per-block Vec allocations, takes 13.5-14.0
  ms on the VM.
- **Against the frozen lines** (`price.py`, VM section; C0 = 96.4 ms; components measured on the VM in P10.4: pieces
  ~39, Mv32-class records ~30 and balancing 15-35 us/blk, scalar band control 10.1 ns/band; records 5 ns/band):

  | pairing | sub-span walk + control + records | all-in |
  |---|---:|---:|
  | K16 W2 (consistent with the measured 16-lane floor) | **109-111 us/blk**, above the R5 kill line of 108 | **0.472-0.526 C0**, against earn <= 0.405 and kill > 0.491 |
  | K8 W2 at the K16 price (optimistic: K8 is latency-bound) | 99-103 us/blk | 0.448-0.505 C0, still above the earn line |

  - Under the campaign's convention of taking VM ns as the realised price (P9.3), the central i9-unit ledger is
    36.25-38.83 ms against V6's 35.28.
- **Verdict.** The gather-free K-T form is real: 25% cheaper than the gather floor, and exact. The forward band
  family is still **STOP at the bar**.
  - The consistent pairing crosses the R5 sub-span kill line, and no pairing reaches the earn line.
  - This is a projection from a measured floor plus measured components, not a measured body. That is enough to
    reject, and the lane rule admits only on an earned margin. So no `prbkt` body is built.
  - Reopen only if band control falls to <= ~6 ns/band all-in (which removes ~3.4 ms VM), together with a K16
    schedule factor <= 1.15.
  - Nothing here is a whole-call throughput measurement.
