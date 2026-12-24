# Check: R5 i9-residency-repricing (independent adversarial check, build-free)

State: FINAL (2026-12-24). Checker, round R5. Scripts and raw outputs are in
rounds/R5/checks/i9-residency-repricing/ (c1 lane recount, c2 tier classes, c3 ledger, c4 band identity).
**Verdict: the headline CONDITIONAL is NOT upheld at >= 1 bar.** P10-SIMD K-T is exact, but at the right budget
(V6 35.28) with the P10.2/P10.4 band-handling realisation applied it saves 0.08-0.95 bar (central about 0.6), and it
is STOP once the P9.3 walk realisation is applied. That is the principal's parked break-even P10-SIMD CONDITIONAL
again (P10/P10.2), with no changed premise. The other verdicts largely stand. The exception is V5-D direct: it sits
at the bar, so it is UNDECIDED rather than a robust STOP.

## Question
The candidate (FINAL) claims:
- P10-SIMD K-T (P10 prefix reuse on R4's gather-free K-T lanes) is CONDITIONAL at 0.9-1.6 bars. Its M-realised
  cost is 34.7-40.8 ms against Strips->Bands 39.79, which makes it "the best construction candidate on the i9".
- P8-SIMD K-T stays CONDITIONAL.
- Every chase-region CONDITIONAL is STOP on the i9; V5-D direct flips to -0.08.
- The one reversal channel is Open's chase L3 premium, 12.52 ms x1.

The check covers four things:
- exactness;
- uncharged operations and free oracles;
- independent recounts on fresh blocks, including held-out ones;
- re-pricing against the right budget, with the P9/P10 realisation evidence applied.

Blocks: none was used by the inventor, P8, R4 simd-realisation or the R4 check.
- c1/c2: 30 89 157 210 (fit) and 261 319 346 415 (held-out).
- c4 adds 54 and 216 (fit). With 415, these are three blocks whose primary row lies inside a thick run. Only 7 of 233
  blocks have that property (R2 census p_in_thick).

## Exactness (attack)
The P10-SIMD K-T lane form needs three changes to P10's row-order scalar walk:
- the frame cache resets at every unit start;
- lanes own chunks taken dynamically;
- seed rows sit inside wide components, and each is resolved by the left margin dl.

c1/c4 mirror harness lane.rs (`Fsim::build`, `simulate_pr`; read, not run) in Python on unbalanced pieces. Each band
is compared on its start, height, word (F bytes from bucket bounds) and terminal-row offset. Four variants were
tested, all against fresh P8 walks and Open's counts:
- row-order cache (P10 native);
- cache reset per component;
- chunks of X = 64 rows, with left-margin seeds and the published-start ownership;
- the same with X = 256.

Results:
- **IDENTICAL on 7/7 blocks.** bands and long bands equal Open's block-costs.tsv: 3609/512, 2212/216, 3575/488,
  3535/423, 4332/470, 4338/572 and 2733/324.
- Primary row inside a thick run: its own component (p, p+1), and the strip is split at p (blocks 415, 54, 216). No
  failure.
- Bucket boundary: LF(R) gaps are built per bucket, so a band cannot cross a bucket. No failure.
- Component end: h is clipped at ce, and the step-0 margin excludes ce. This is what enables cross-component reuse.
  No failure.
- Periodic blocks: 0 of 233; the R1 gcd contract runs first. RLE1 seams and CRC are downstream and unchanged.
- No free oracle in the mechanism. c2 uses sa, lcp and T only to classify visits, as s4 does.

Remaining labels, owed by any build:
- u16 record fields need every piece to be at most 65,535 rows, with a 32-B fallback. This is R4's label, not
  re-checked on all 233 blocks.
- B5 for the unsafe AVX2 kernel.
- P10's restart scan on balanced sub-pieces.

**Exactness holds.**

## Counts (independent recounts)
**c1: P10 under lane schedules** (8 fresh blocks, 28,313 bands = Open).

| quantity | value |
|---|---:|
| P8 lookups | 395,987 |
| P10 native own lookups | 166,437 |
| own / P8 | **0.4203** (x1 native 0.4110: confirmed) |
| own lookups with the cache reset at every component start | **x1.262** |

Lanes that own whole components lose the cross-component reuse that P10's 4,961,365 includes. For example, every
"full reuse" band is cross-component (186 of them on block 30; 0 after the reset).

Chunked dynamic schedules keep the cross-component reuse. A chunk is about X retained rows, with the cache persistent
inside it, left-margin seeds inside wide components, and the straddling band emitted by the seed's lane. Paid
lane-steps over native lane-steps:

| schedule | paid / native lane-steps (best X) | candidate's factor |
|---|---:|---:|
| K8 W1 | 1.217 (X = 256) | R 1.177 |
| K8 W2 | 1.121 (X = 512) | F 1.016 |
| K16 W1 | 1.488 (X = 256) | - |
| K16 W2 | 1.228 (X = 256) | M 1.052 |

- So the P8 drain factors do not transfer to P10.
- The candidate's extra seed term (99k x 8.59 lookups at M) over-compensates. It also counts literal terminal lookups
  (0.911 of own lookups are lane-steps) as lane-steps. Its M lane-step total is 6.07M paid, against the recount's 5.55M
  (about 0.9 ms in the candidate's disfavour).
- **Net: the lane-step count is not a refutation.** The recount replaces it in c3.

**c2: chase-visit tier classes.** This is an independent two-level set-associative LRU model (L1 32 KiB 8-way, L2
256 KiB 4-way) of Open's shipped chase: 96 anchors, 12 lanes, 32-step quanta.
- Absolute miss@256K (loads + stores) is 0.119-0.167, against footprint-233.tsv's 0.110-0.146 on the same blocks.
  That is better calibrated than s4's "+25%".

| class | factor (checker) | factor (candidate) |
|---|---:|---:|
| twin | 0.930 | 0.936 |
| rep64 | 0.875 | 0.900 |
| lit | 0.942 | 0.940 |

- **C4 is confirmed in direction:** the removed visits are the cheap ones.
- The factors apply to the whole visit price only if the price scales with the tier mix. Above the chase's port-6
  floor (0.933 ns 10T, i9f:56-58) the factors are 0.977 / 0.959 / 0.981.

**Table residency.** Pieces = fragments + LF(R) gaps, which equals the census n_strips + n_roots exactly on 8/8
blocks (45,271). The K-T SoA tables are 46-122 KiB, so they are L2-resident. **The residency-neutral claim for the
P8/P10 K-T table holds.**

## Charged budget (x1 ms pf; c3_ledger.out)
**F1: wrong budget.** The candidate prices Strips->Bands at the stale 39.79. RANKING-2 K2 corrects it: replaced work
goes from 47.84 to 43.33, because 2,668,970 steps move from elim_step_l2_prod 6.19 to elim_step_l2_v6 4.5
(i9p:5012-5019). The bar budget is therefore **35.28**, as principal P10.3 uses. On the candidate's own lines:
- M-realised saves 1.07..0.31 bars, not 0.9-1.6.
- P8-SIMD K-T F saves 1.67..1.50 bars and M saves 0.39..0.22.

**F2: band records not realised.** Records, words and LONG are priced at R4's 1.45 ms, i.e. 1.75 ns per band, which
is "a band record at a store". P10.2 measured the word copies plus five record stores at about 5 ns per band (about
4 ms x1, VM). Correction: +2.69 ms.

**F3: walk not realised.** Lane-steps are priced at R4's static tiers: F is one MLP hop (1.33), M is 1.766. The only
measured SIMD interval-walk realisation is P9.3 walk16 at 2.82-2.88 ns per lookup, and P9.3's price fact says to use
it as the realised price. Correction: +6.0 ms.

**F4: band control.** The candidate's realised range, 11.0-17.1 ns per band, is P10.2's VM 15-20 ns times Open's
VM->i9 ratio, a cross-machine conversion. P10.4's measured scalar split (literal 6.1 ns, non-literal 15.2 ns) averages
**10.1 ns per band**. That figure comes before the SIMD lane extract/insert and refill-loop exits, which AVX2 cannot
avoid (there is no scatter).

**F5: path-cache stores** (R5-A2, 0.10-0.50 ns per own lookup) are unmeasured. With no AVX2 scatter, each lane-step
must move at least piece, frame row and prefix-min into per-lane storage. The allowance is kept, labelled.

P10-SIMD K-T after recomposition. Lanes from c1 at K16 W2 (5.553M paid), seeds 101.5k x 3.68, cache 1.24, R4 M fixed
11.16, misc 0.59, residency +0.01..+1.21:

| line | ms x1 | V6 margin | saving (bars, vs 43.33) |
|---|---:|---:|---:|
| R4 M tiers (control 8.06, records 1.45) | 31.30-32.50 | +3.98..+2.78 | 1.49..1.34 |
| + control 11.0-17.1 (R5-A3) | 33.75-39.97 | +1.53..-4.69 | 1.19..0.42 |
| **+ records realised (P10.2)** | **36.43-42.66** | **-1.15..-7.38** | **0.86..0.08** |
| control 10.1 (P10.4 split) + records realised | 35.70-36.90 | -0.42..-1.62 | 0.95..0.80 |
| + P9.3 walk 2.85 (all realisation) | 41.72-48.68 | -6.4..-13.4 | 0.20..-0.66 |
| stale budget, records realised, R5-A3 control | 36.43-42.66 | +3.36..-2.87 | 1.42..0.64 |

Per band, the best realised line costs 44-51.5 ns, against the V6 budget of 42.6 ns per band.

**Threshold for >= 1 bar at V6**, with realised records, 17.51 ms of fixed terms and 17.77 ms of room:
- lane-step 1.33 ns: band control must be at most 12.5 ns;
- lane-step 1.766 ns (R4 M): at most 9.6 ns;
- lane-step 2.85 ns (P9.3): at most 2.3 ns.

So >= 1 bar needs a SIMD band control at or below P10.4's scalar average (before lane overhead) together with a
lane-step at or below R4's static M. Neither is measured. Arithmetic rules out >= 1 bar at the measured
realisations.

## Verdicts on the candidate's other lines
- **P8-SIMD K-T:** at V6, F gives 1.50-1.67 bars and M 0.22-0.39. With realised records, M gives 0.06..-0.11. With
  the P9.3 walk it loses. CONDITIONAL at static F prices only; this matches the R4 check (F1/F2 there).
- **prb scalar STOP, tower STOP, C-thin STOP, skip-wiring STOP, oracle-allowance arithmetic:** confirmed. Their
  i9 corrections push in the stated direction, and nothing here reverses them.
- **Lazy-claim DRAM scratch:** void by wall bandwidth (52.0 + 25.4 + 52.0 = 129.4 > 107.15 ms x4); confirmed. The
  wall price used as CPU in R1 is a real error.
- **V5-D direct: UNDECIDED at the bar, not STOP.** The correction is -0.71 with the factor applied to the whole price,
  which the candidate itself calls an upper bound for lazy claims. The direct margin depends on how the factor is
  applied:

  | factor (source) | applied to the whole visit price | applied above the chase floor only |
  |---|---:|---:|
  | 0.900 (candidate) | -0.08 | +0.40 |
  | 0.875 (c2) | -0.26 | +0.34 |

  It still needs the free parse A1.
- **Reversal channel:** right in direction; links are L2-resident on the VM and L3 on 232 of 233 blocks on the i9.
  - Its size is a fitted decomposition. With c2's 0.267 L3 share per load, a mechanistic tier sum would exceed the
    measured price. The size is bounded by the chase floor gap, (1.390 - 0.933) x m = **12.1 ms** at 10T (13.3 pf),
    so 12.52 slightly overstates the reachable part.
  - "Link reads within 256 KiB per lane group" needs at most 2.3 B per row at median m and 1.1 B at max. That cannot
    hold a 17-18-bit D-rank plus code. Tour locality fails too: P5 shows no right-end locality, and row renumbering is
    STOP (DE:20).
  - So the channel is an observation, not an opening, without a changed premise.

## Verdict
- **P10-SIMD K-T: exact, but STOP-leaning, below one bar.** It is break-even (0.08-0.95 bar at V6 with measured band
  handling; STOP with the P9.3 walk), and it is the principal's parked P10-SIMD CONDITIONAL again. It is not
  "0.9-1.6 bars", and not lane-admissible.
- It reopens only with a measured branch-free SIMD refill (control <= ~9.6 ns per band all-in, including the reuse
  search) and a measured K-T lane-step <= ~1.77 ns on the i9. The R5 band-record-floor screen is the right test.
- Strongest single objection: the stale budget (-4.51 ms) plus unrealised band records (+2.69 ms) turn "0.9-1.6 bars"
  into at most 0.86 at the candidate's own R5-A3 control.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/checks/i9-residency-repricing
timeout 170 python3 -B c1_run.py 30 89 157 210 261 319 346 415 > c1_run.jsonl   # ~2 s: P8/P10 counts, lane schedules
python3 -B c1_agg.py c1_run.jsonl > c1_agg.out
timeout 170 python3 -B c2_tiers.py 30 89 157 210 261 319 346 415 > c2_tiers.jsonl  # ~1 s
python3 -B c2_pool.py > c2_pool.out          # factors, V5-D flip test, footprint-233 validation, floor-gap ceiling
timeout 170 python3 -B c3_ledger.py > c3_ledger.out                                  # corrected ledger
timeout 170 python3 -B c4_band_identity.py 30 157 261 319 415 54 216 > c4_band_identity.out
```
