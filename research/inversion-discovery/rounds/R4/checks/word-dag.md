# R4 check: word-dag (independent adversarial check)

Status: FINAL (2026-12-24). Checker: R4 adversarial check of `rounds/R4/word-dag.md`. Build-free (Python + numpy).
Scripts and raw outputs: `rounds/R4/checks/word-dag/`.

**Verdict, short.**
- **A. Content suffix DAG from the strip IET: STOP confirmed, and strengthened.** A1 uses R2's uncorrected Tier B
  (33.86). With the R2 check's corrected central (38.59) it becomes 50.70, still over 39.79. There is also a cleaner
  bound: content nodes merge row-disjoint pieces and give no band geometry. Even a free content DAG could therefore
  save only the tower's word handling, about 2-4.5 ms, which is under one bar.
- **B. Forward same-past tower (FT): exactness CONFIRMED; the cost claim is NOT sustained at its headline.**
  - Exactness: 838,662 exhaustive (L, p, LIMIT) cases, malformed L included, plus 22 captured blocks end to end.
  - Counts reproduce (22/22 fields on block 47). On 21 fresh blocks walk searches are 3-4% higher than claimed
    (0.925 x Open steps, against 0.887), and scalar exits are exactly 0.44 per band.
  - The recharge with P9/P9.3/P10 realisation applied, plus an uncharged lane drain, gives **38.76 ms x1 pf (range
    34.0-43.9) against 39.79**. The claim was 27.82, a margin of 1.49 bars beyond the first. The corrected central
    margin is +1.0 ms (0.13 bar beyond the first), about 1.1 bars of total saving against Open's stale stages.
  - The VM-shaped estimate is 0.74-1.01x Open. Its central, 0.48 C0, lies above the inventor's own kill line of
    0.457 C0.
  - It fails if A2 fails (47.05), with scalar events (49.84), or if an FT-shaped SIMD event costs more than
    3.21 ns (P9.3 measured 2.82-2.88).
  - **Corrected verdict: marginal CONDITIONAL, about break-even with the bar.** It belongs to the same family as
    P8-SIMD and P10-SIMD: park it, and build it native only after A2 and an FT-shaped SIMD event are measured.
- **Defects:**
  - (1) The fn-chain precompute has no cycle guard. It would hang on 262,515 malformed cases (the forward mirror
    of the R2 check's finding). The fix costs about 0 ms.
  - (2) The periodic-block text misstates the R1 contract. 432,432 cases have a closure c that does not divide n.
  - (3) The lane drain is uncharged: the largest subtree holds up to 32.5% of a block's events.
  - (4) The LONG mispredicts are uncharged (R2 check C2, inherited).
  - (5) The 16-ary SIMD level (A3) and the scalar exits are priced at one L1 hop or one mispredict, against P9's
    realisation evidence.

## Question

The candidate makes two claims.
- (A) A content-level suffix DAG of band words built from the strip IET is a cost-bound STOP: 45.97 / 55.15 /
  >= 62.34 / 62.09 against Strips->Bands pf 39.79.
- (B) The forward same-past tower (FT) gives Open's bands exactly, using:
  - 2.37M dependent walk events x1, which is 0.887x Open's elimination steps;
  - 0.440 scalar exits per band, with 55% of bands leaving through a branch-free merge.

  It is charged at 27.82 ms pf under C1 + A2-A6, and the verdict is CONDITIONAL, about 1 bar at best.

The checker tried to refute three things: exactness, the decisive counts on fresh blocks, and the charging with the
P9 realisation evidence applied.

## 1. Exactness

**Proof review.**
- W3 is sound. FT and R2's backward tower both partition R by the same signature: the R-block of x, the strips
  holding psi(x) .. psi^(w-1)(x), and the root holding psi^(w-1)(x). The equivalence is G_j = LF(S_(j+1)) iff
  psi^(j+1)(x) is in S_(j+1).
- Each class is an interval, because psi is a translation on every strip image. So the two partitions coincide for
  every L, malformed L included.
- Termination of the walk holds for every L, because every forward path from R returns to R. The precompute's
  termination does not hold: see the first defect.

**Exhaustive (`exh_ft.py`).** The checker's own setup, FT and BT are built from runs + p only, with LF bases
C[c] + occ and no psi/sa/T. Four comparisons are made:
- FT against a brute-force signature partition from psi;
- FT against the checker's BT;
- FT against Open's sealed bands, using the R2 checker's `open_sealed_breaks` (dsl.py arena, a Lean RankGaps
  mirror, plus an elimination replay and the seal), imported read-only;
- a decode from FT bands with closure semantics, against bzip2's n-step walk.

| alphabet, n, LIMIT | cases | single-cycle | g > 1 | fn-chain cycle | FT = BT = brute = Open | decode = walk | c does not divide n | secs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| ab, <= 12, 0-4 | 450,570 | 40,160 | 7,920 | 144,894 | all | all | 250,560 | 30.1 |
| abc, <= 8, 0-3 | 295,248 | 38,820 | 3,732 | 86,285 | all | all | 149,040 | 17.0 |
| abcd, <= 6, 0-2 | 92,844 | 16,068 | 1,680 | 31,336 | all | all | 32,832 | 5.0 |
| **total** | **838,662** | 95,048 | 13,332 | **262,515** (0 single-cycle) | **838,662** | **838,662** | 432,432 | |

Coverage includes p inside a thick run (402,539 cases), every bucket boundary, periodic L (g > 1) and multi-cycle
malformed L. The failure lists are empty.

**Captured blocks (`recount_ft.py`).** Construction uses runs + p only; the oracles serve only for checking.
- Blocks, none of them used by the inventor:
  - fit: 1, 65, 114, 176, 26, 77, 143, 200;
  - held-out: 218, 333, 377, 429, 252, 289, 365, 397;
  - with p strictly inside a thick run: 63, 101, 216 (fit) and 231, 415 (held-out). These are 5 of the corpus's
    6 such blocks; 303 is the inventor's. Block 54, also the inventor's, has p on its thick run's last row.
  - 54 is added as the deepest block (8,692 levels).
- All 22 pass every check:
  - bands equal Open's per class (literal / short / long, from block-costs.tsv);
  - every band word equals T at its first and last row;
  - a full decode (bands + per-byte thin-queue order, tour from the mark) equals T;
  - the RLE1 decode has the stored CRC-32/BZIP2;
  - floor widths sum to n - m;
  - lane starts = lane exits + all-root splits.
- Block 47 reproduces the inventor's check47.jsonl on 22/22 fields.

**Defects found.**
1. **Malformed-input hang (inherited mirror of R2's).**
   - The fn-chain precompute loop (wdag.py:381-387) has no cycle guard.
   - fn-strip cycles occur on exactly 262,515 of 838,662 cases, R2's nested-chain cycle count, and on none that is
     single-cycle. The loop would never terminate there.
   - The cycles are psi-closed sets of thick rows, so no walk from R reaches them. A visited-mark guard (mark them
     dead) fixes it at about 0 ms.
   - The file's guards (32 B chain cap, stack cap, the vacuous floor-width check) do not catch it. The cap
     terminates only if the precompute iterates up to 32 hops per record, and that is not the memo hop it is priced
     at.
2. **R1 contract misquoted.**
   - "If [the tour length] is less than n ... (n % length == 0, repeat the primitive word)" is not R1's contract.
     R1 reduces by g first, then emits W^inf cut at n for any closure c (or routes to the plain walk).
   - 432,432 exhaustive cases have c not dividing n.
   - This is not a band defect: FT bands equal Open's on every case, so Open's unchanged chase keeps today's
     behaviour. The wording must still be fixed before any native build.
3. Minor: "p is a singleton R-block" holds only when p lies in a thick run (7 of 233 blocks, 6 of them strictly
   inside); elsewhere p sits inside a thin-run R-block. Either way p is in R, so nothing changes.

## 2. Counts (independent; runs + p only)

| quantity | inventor, 16 blocks -> x1 | checker, 21 fresh blocks | pooled 32 (16 + 16) -> x1 |
|---|---:|---:|---:|
| walk searches / Open steps | 0.887 -> 2,367,494 | **0.925** (per block 0.696-1.153; > 1 on 6 of 21) -> 2,469,891 | 2,443,378 (0.915) |
| chain jumps | 1,418,937 | | 1,476,991 |
| span > 16 searches | 502,623 | | 550,209 |
| lane exits / walk splits | 255,342 / 108,782 | | 254,056 / 109,889 |
| scalar exits per band | 0.440 | **0.438** (0.382-0.506) | **0.440** |
| literal bands / bands | 0.554 x1 exact | 0.579 (sample) | |
| fn strips / chain bytes | 585,688 / 1,778,811 | | 585,250 / 1,752,672 |
| max span of a searched strip | <= 256 | **200** (no third 16-ary level) | |
| max depth (lane stack) | 981 B | 7,172 (377), 8,692 (54): spill path needed | |
| content suffix nodes / band floors | 0.533 | 0.477 / 0.499 / 0.630 (blocks 1, 218, 429) | |

Per-block values are in `fresh8a.jsonl`, `fresh8b.jsonl` and `pthick6.jsonl`; totals are in `agg_check.txt`.
- The inventor's decisive counts reproduce.
- The walk-search projection is about 3-4% low.
- The "0.887x" claim survives as "about 0.92x". It is below 1x pooled, but above 1x on 6 of 21 fresh blocks.

**New: lane drain (uncharged).** The FT lane model is one lane per step-0 subtree, run depth-first, with siblings on
the lane's own stack.
- The largest subtree holds 5.6-21.7% of a block's walk searches (median 12.4%), 32.5% on block 47 and 28.9% on 54.
- The model is a greedy 16-lane schedule in D order. The cost per iteration is min(16 x 2.85, active lanes x 6 ns),
  switching to scalar on the tail at P10.2's latency-bound ~6 ns.
- Under that model the walk-event term costs **1.176x** the ideal on 21 fresh blocks, search-weighted (1.02-1.41;
  47: 1.59, 54: 1.47).
  - With a 7.9 ns tail it is 1.28x. With 8 lanes it is 1.08x, at a likely higher per-event cost.
- Work stealing would copy only 7.5-12.6 KB of prefixes per block. But the critical path, the dependent searches on
  the deepest chain, exceeds total/16 on 2 of 16 blocks (47: 393 of 3,503), so stealing cannot remove all of it.

**Working set (model).** The model counts 16 B per F-segment, 8 B per cut entry, the chain bytes, 8 B per
component and 16 x 1 KiB stacks.
- That gives 159-262 KiB per block. Block 377 is above 256 KiB before any output buffers.
- This is the same i9-L2 risk as R2's A1. It is not priced.

## 3. Charging (`price_check.py` -> `price_check.txt`; x1 ms pf)

- **Budget.** Strips->Bands pf 39.79 and direct 42.67 (holes-output.txt:196; prices.md s2). The 10 GB/s cap is
  "none" for this hole, so FT is a bar-level lever at most.
- **No free oracle.** wdag.py takes LF from `b.lf()`, J from `R[psi]` and root bytes from `F = L[psi]`. All three
  follow from runs + p, as the checker's construction shows, so nothing in the construction is a free oracle.
  sa/T/lcp/tour feed only the checks and the content-DAG SA statistics.

**Reproduction.** The inventor's V2 rows with pooled counts give 12.00 + 14.92 + 1.45 = **28.37** (inventor 27.82).

**Corrections.**

| # | correction | low | central | high | basis |
|---|---|---:|---:|---:|---|
| K1 | lane drain (above): x1.08 / 1.18 / 1.28 on the walk-event term | +0.56 | +1.25 | +1.95 | P9.3 2.85 ns; P10.2 ~6 ns latency-bound scalar step; P9 floor2 7.9 |
| K2 | LONG entry + hash-loop exit + dedup outcome mispredicts (256,320; high adds split loop exits) | +0.94 | +0.94 | +1.34 | R2 check C2; branch_miss 3.65 i9p:5146 |
| K3 | scalar exits (363,945) at the measured per-band-start control, 15 / 17.5 / 20 ns, replacing A4's 3.65 + 0.67 pops | +3.85 | +4.76 | +5.67 | P10.2 (VM): 828K band starts at 15-20 ns |
| K4 | AVX2 has no scatter, so per-lane stack bytes and chain pushes are extracted and stored in scalar | +1.30 | +1.95 | +2.60 | P9.3 (+11 ms stores/records for P8); P10.2 5 ns/band |
| K5 | V1 (balanced fixed window, the only measured SIMD shape) in place of V2: A3's 16-ary per-lane levels have no measured SIMD form (16 gathers per level per 8 lanes); balancing 3 / 5.5 / 8 replaces levels 2.01 + span mispredicts 2.01 | -1.01 | +1.49 | +3.99 | P9.3 (balancing estimate 3-8 ms) |
| | **corrected FT body** | **34.00** | **38.76** | **43.92** | against 39.79 |

**Reading the corrected body.**
- **Central:** margin +1.03 ms (+0.13 bar beyond the first). The saving against Open's stale 47.84 is 9.08 ms, or
  1.13 bars. It loses 13.75 ms to Open's floors (25.01).
- **Range:** the saving is 0.49-1.72 bars. The high end fails the budget by 4.13 ms.
- **A2 fails** (overlay at interval_isect 7.4, i9p:5089): central 47.05, over budget. A2 is now decisive on its own.
- **Scalar events** at P9 floor2 7.9 ns: 49.84. The scalar STOP is confirmed, and it is worse than the inventor's
  39.78.
- **Break-even price** of an FT walk event at the corrected central, drain included: 3.21 ns, against P9.3's 2.82-2.88
  for the simpler P8 step.
- **VM-shaped reject check** (P9.3/P10 method):
  - components: pieces table 9 (measured), balancing 3.5-8.2, precomposition 3-4, step-0 overlay 5-8, events with
    drain 7.5-8.9, stores 2.2-3.5, exits at 15-24 ns 5.5-8.7, bands and words 4.1, LONG mispredicts 0.9-1.3;
  - total 40.7-55.7 ms (central 48.2), against Open's ~55 (48-70);
  - so 0.74-1.01x, or 0.41-0.56 C0, central 0.48 C0. That is above the 0.457 C0 kill line the inventor proposes
    for a native A/B. The check does not reject FT, but the central prediction falls on the kill side.

**Labelled allowances still standing:** C1 (2.85 ns per event, for the V1 shape), A2 (branchless overlay at
2.9 ns), A5 and A6.

## 4. Part A (content DAG) review

- W1 holds by construction: lockstep equals R2's tower. W2's characterisation is consistent with the recount: the
  content suffix nodes come from the checker's own FT words.
- A1 rests on R2's pre-check Tier B. With the R2 check's corrected central, 38.59 - 0.88 + 12.99 = **50.70**. With
  R2's events at 2.85 ns it is 55.15. A3 is 62.09 (DE:164). A2 is not an algorithm: its τ filter is circular. Its
  "2 ranks per node" overstates a run-toehold step, but even 1 rank per node plus the filter is no route.
- **Stronger bound.** Bands need the per-piece geometry (D, I, width), and content nodes merge row-disjoint pieces.
  A content DAG can therefore only replace the word handling of the tower it rides on:
  - band records, inline16 and LONG, 1.45 ms;
  - stack bytes and chain pushes, about 2.3 ms.

  Even a free content DAG saves at most about 4.5 ms, under one bar (8.05). STOP, with no changed premise needed.

## 5. Verdict

- **A: STOP, confirmed and strengthened** (cost-bound, scope as stated).
- **B (FT): exact, confirmed** on 838,662 exhaustive cases and 22 captured blocks (21 fresh, incl. held-out), with
  RLE1 and CRC end to end. It is exact for any L once a visited-mark guard is added to the chain precompute.
- **B cost: downgraded from "CONDITIONAL, 1.49 bars beyond the first under allowances" to a marginal CONDITIONAL at
  about break-even with the bar.**
  - Central 38.76 ms pf (34.0-43.9) against 39.79, under C1 (V1 shape) and A2. That is about 1.1 bars of total
    saving against Open's stale stages, and a loss against Open's floors.
  - The VM-shaped central is 0.88x Open, 0.48 C0, above the proposed kill line.
  - The structural content is real but small: 2.44-2.47M dependent events (about 0.92x Open steps) and 0.44
    scalar exits per band.
  - Per-band control remains the crux, as P10 found: K3 is the largest correction.
- **Recommendation.** Park FT beside P8-SIMD and P10-SIMD. A native A/B is worth building only if two things are
  measured first:
  - the overlay merge at or under 2.9 ns per piece (A2);
  - an FT-shaped AVX2 event, with interval width, splits and the precomposed chain, at or under about 3.2 ns
    including drain.

  Neither is likely to move the verdict beyond about one bar.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/checks/word-dag
python3 -B exh_ft.py ab 12 0,1,2,3,4 > exh_ab12.json      # 30 s
python3 -B exh_ft.py abc 8 0,1,2,3 > exh_abc8.json         # 17 s
python3 -B exh_ft.py abcd 6 0,1,2 > exh_abcd6.json         # 5 s
python3 recount_ft.py 47 > recount47b.jsonl                # regression vs the inventor's check47.jsonl
python3 recount_ft.py 1 65 114 176 218 333 377 429 > fresh8a.jsonl
python3 recount_ft.py 26 77 143 200 252 289 365 397 > fresh8b.jsonl
python3 recount_ft.py 63 101 216 231 415 54 > pthick6.jsonl
python3 recount_ft.py 1 218 429 > content3.jsonl           # content suffix nodes
python3 agg_check.py > agg_check.txt                       # writes agg_check.json (pooled 32)
python3 price_check.py > price_check.txt                   # writes price_check.json
```

`exh_ft.py` imports `open_sealed_breaks` from `rounds/R2/checks/cut-orbit-bands/exh.py` read-only, with bytecode
writing disabled. Each script runs in under 2 minutes, on at most 8 captured blocks.
