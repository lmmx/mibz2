# feed-w-composition: whole-call composition at ten workers (climb instance w)

**Status: COMPLETE.** This is the inventor file for the principal feed item "Whole-call composition at ten workers: is
10 GB/s reachable on the direct route, and what minimum set of new operations does it need?". The root is
RawRuns -> Output (the whole call). Pins: decoder 10ffe9de12b6 (map); the measured call is the
contended-first-touch bundle (v0.5.35 sources de62367f); captures per ../../captures/MANIFEST.json.

**Verdicts.**
- **W1 STOP.** 10 GB/s for fresh `decode_parallel` on Wikidata x4 at ten workers on `10t_direct` is not reachable at
  realistic prices. The best exact stack needs a composition factor of at least 3.2 (the best measured is 1.05). With
  every family at its charged ceiling and no visit-structure body, the stack still needs c >= 1.04-1.11.
- The binding resource is **FT + MEM + SHARE**. The fresh-output path (about 120 model ms x1, 37% of the call) is
  untouched by every inversion body. The rest must therefore supply 63-99% of all inversion work. The visit family
  carries the largest remaining lever, and the currency law caps it.
- **W2 candidate, recombination.** The best exact stack, with interference priced, is worth 39.9 model ms x1
  realistic and 121.7 at its charged ceilings, against the 10.58 bar. That projects to 6.7-7.0 GB/s, and 8.0-9.7 GB/s
  at its ceilings.

All money is charged decoder CPU in x1 ms unless marked "wall". Search effort is not reported. No new body has a
measured wall time; projected walls are PRICED projections.

Units:
- **Real x1** is the measured CPU of the 0.5.35 call divided by 4 (329.4 ms).
- **Model x1** is the planner's unit (352.677 for the call). The pool's bodies are priced in it. One model ms is
  0.38534 ms wall (single stage, anchored to 135.9 ms), and one real ms is 0.4126 ms wall at the measured efficiency.
- Both conversions are carried. The real one is the more favourable to the route.

## 0. Inputs and holds

- The measured call comes from bundle `origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz`, sha256
  6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8. It holds 7 time reps, 3 reps for each of the PMU
  groups priv, stall, rfo, llc and tlb, and 3 IMC reps of `insitu-10`, plus the W = 1/4/10 fresh-page micro cells.
  It is read with `git show`, and nothing is fetched.
- The stage table is `T.STAGE_MS` (holes.json, direct) with the corrections in vocab/prices.md. The 0.5.33 stage
  counters are `research/cost-map/results/i9-prices.json` (1t, 10t_stream, 10t_direct).
- **Pool bodies** come from INV1 cells, W00 and instance b:
  - FJ1, the MTF lane swap and the slot floor;
  - Huffman and magic;
  - PES-W and the induction mispredict family;
  - bands C1/C2;
  - aa-interval;
  - b's chain fold 1a-bf, P0 1c, rope V4 and E1/E2.
- Nothing from RANK.md (it does not exist yet) or from another instance is re-invented. Instance b's E1, fold and
  rope are composed here, not repeated.
- **Live holds:**
  - #3940 front-ranks (program-retained-ranks, head 3e28f5db) is priced on its head and, separately, on master.
  - No body here produces Pass 1, run records or ret_start.
  - Scheduling bodies are out of scope while `low-thread-open-unification` holds src/parallel.rs, lib.rs and read.rs.

## A. Where the "unattributed 25-30 ms" sits

**A.1 The total is a model, not the call (MEASURED).** The bundle's in-situ ten-thread call takes 135.9 ms (median
of 7 reps, 134.9-141.3).
- Its CPU is 329.4 ms x1: cycles at 4.898 GHz, equal to task-clock. User is 269.9 and kernel 59.2.
- It runs 2,904 M instructions x1 at IPC 1.80.
- 24.0% of its cycles are stalled on memory (79.0 ms x1), and 8.3% (27.4 ms x1) are store-buffer-full.
- DRAM traffic is 4.116 B/B at 25.39 GB/s (74.9% of 33.9).
- The planner's 352.677 is the 0.5.33 stage counters with two overlays (release removed, wiring x0.65). It is
  **23.3 ms x1 (6.6%) above the measured call**. map/prices.md:24 records the same overstatement as 26.2 ms x1
  through kappa.
- The 0.5.33 stage instructions sum to 3,114 M x1, against 2,904 M measured on 0.5.35 (-6.8%).

**A.2 Against the measured call, the corrected table closes.**
- With scan+Huffman 37.9-39.2, eliminate 18.2-24.6 and chase 29.2, the table is 321.1-328.8.
- The measured call is **+0.6 to +8.3 ms x1** above it.
- If P6's par_fused spelling saving (13.9 ms x1, map/prices.md:123) also holds on direct, it is +14.5 to +22.2.
- So the "25-30 ms of the 352.677 unattributed" is mostly the model's own overstatement. What remains is at most
  about 22 ms x1.

**A.3 That remainder, and the planner's 29.2 ms "largest unexplained pool", is contended first touch (PRICED from
MEASURED).**
- plan.py:372-376 (map/prices.md:104-106) carries 29.2 ms x1 of spelling that is "neither 1-thread row work nor
  first touch at the 1-thread price" on rows.
- The bundle prices in-situ first touch at 70.2 ms x1:
  - kernel 59.2 ms x1, which is 218,452 faults x 5,308 cycles;
  - fresh-line user work 11.0 ms x1, at 1,053 cycles a page from the W=10 micro (extras.txt:25).
- The model charges 41.34. The excess is **+28.9 ms x1**, which matches the planner's 29.2.
- The kernel part rises along the readback chain (x1): one-core split 29.9 -> W=1 34.5 -> W=1 paced 35.6 -> W=10
  paced 44.0 -> in situ 59.2 (extras.txt:10-17). Of the last step:
  - 3.0 comes from the 13,666 scratch faults;
  - 12.2 is the in-situ kernel beyond the matched-pace micro (q = 1.26, the scorer's unnamed "A").
- That residual follows the DRAM-rate coupling of section C.3: the micro's per-fault kernel cost rises from 4,270
  cycles at 9.42 GB/s to 6,374 at 32.15 GB/s, and the call sits between the two at 25.39 GB/s.
- **Consequence for prices:** the map's 2.033 ns a row carries about 29 ms of fault time. That is why the map's
  corrected removed-visit price is 2.17 ns, of which visit work is only 0.557.

**A.4 The Finish path is the fresh-output path (0.5.33 counters, MEASURED cycles).**
- Direct spelling+RLE1+CRC is 127.5 ms x1 against the stream route's settle into reused buffers at 58.2: a
  **fresh-output excess of 69.3 ms x1**.
- The Plan stages are 218.8 against 194.0, a route excess of 24.8. That is the term E1 recovers.
- Direct spends 1.206x the cycles of the one-thread route for 1.017x its instructions.
- spell+check 127.829 = first touch 41.34 + CRC 12.75 + RLE1 3.63 + stores 3.56 + visit work 14.65 + a
  byte-proportional memory remainder of 51.90.

## B. Critical path at ten workers

- **Throughput, not a serial chain (MEASURED).**
  - CPU x4 / 10 = 131.8 ms against a 135.9 ms wall, so serial work plus idle is S = 4.15 ms (stops-c.md:737: 4.2 of
    136.5).
  - Every stage's CPU is on the throughput path. No stage is hidden by idle workers.
  - Scheduling bodies are capped at 0.7% x4, about 2.5 ms x1 (L-record stops-c.md:733).
- **Hidden behind memory: the Finish job's visit compute (MEASURED, L245/L257).**
  - A cheaper visit kernel (uniform-64) saved 8.6-9.1% fresh at one thread and nothing at four threads writing one
    mapping (+1.3, +1.3, -1.3 ms).
  - All visit work is 14.5-14.8 ms x1 (4.1-4.2% of the fresh call).
  - At ten workers the 0.557 ns spelling share of a removed visit therefore does not shorten the call. The visit
    family's free oracle drops from 69.1 to **54.3 ms x1** (2.043 ns x m).
- **Critical and memory-coupled:**
  - Spelling: IPC 1.06; the fresh-output excess is 69.3; first touch in situ is 70.2.
  - Wiring: IPC 1.02, direct/stream 1.70.
  - Chase: IPC 1.12, direct/stream 1.15.
  - other_overhead: direct/stream 2.43.
  - Each of them pays for the shared L3 and DRAM. E1's recovered term (25.96 ms x1) is these stages' direct-minus-stream
    excess.
- **Critical and compute-bound:**
  - Huffman: IPC 1.93, latency-bound, direct/stream 0.99.
  - MTF: 2.68, issue-bound, 1.06.
  - Pass 1: 2.54, 1.12.
  - Induction: 2.47, 1.13.
  - Their savings are real CPU, but see C.2 and C.3 for how much becomes wall.
- **Realisation of a Plan-side saving (MEASURED).**
  - #3940 removes Pass 1 and the records. The planner predicted 0.9500; the i9 measured 0.960 [0.952, 0.967]
    (map/prices.md:441).
  - So a priced front saving realised **0.80 [0.66, 0.96]** of its prediction as wall on this route.

## C. Composition arithmetic

**C.1 Requirement (PRICED from MEASURED).** 10 GB/s is 83.88 ms, so 52.0 ms of wall must go.
- In real CPU that is 126.1 (S proportional) to 130.1 (S fixed) ms x1, 38.3-39.5% of the call. The CPU budget is
  199.3-203.3 ms x1.
- In model units it is 135.0 at the single-stage anchor (map/prices.md:26).

**C.2 Composition factor c (MEASURED ratios).** Priced savings needed = requirement / c.

| c | source | needed (real conv / anchor) |
|---|---|---|
| 1.051 | 0.5.35 stack against the sum of registered arm savings (8.65% / 8.23%, par_fused) | 120.0 / 128.4 |
| 0.836 | planner, 1 - alpha 0.1641 | 150.8 / 161.5 |
| 0.669 | #3940's direct realisation 0.80 x planner alpha | 188.5 / 201.9 |

The "~38% sub-additive" figure is the 0.5.35 stack against its *individually measured* arms (8.65% against 13.89%,
0.623). It applies to stacking measured results, not to stacking priced ones. Priced savings composed at 1.05 there.

**C.3 DRAM-rate coupling of first touch, a new composition price (PRICED from MEASURED points; the causal transfer is
UNKNOWN).**
- Kernel cycles a fault through the W=10 shared fresh cells and the call:
  - 4,270 at 9.42 GB/s;
  - 5,308 at 25.39 (in situ);
  - 6,374 at 32.15.
- The slope is **65.0 cycles a fault per GB/s below the operating point and 157.7 above it**.
- At fixed traffic, each real ms x1 saved shortens the wall by 0.4126 ms. That raises the machine's DRAM rate and adds
  **0.056-0.136 ms x1 of fault time**, a 5.6-13.6% tax on every traffic-neutral saving.
- At the target with shipped traffic the rate would be 41.2 GB/s, above the ceiling. With E1's realistic traffic
  (2.707 B/B) it is 27.07 GB/s: +2.9 ms x1 of fault kernel against now.
- At the realistic stack's wall (123.0 ms) the term is -5.0 ms x1 with E1's traffic and +4.7 without.
- It is shown as a band and not credited, consistently with instance b, which left E1's DRAM-queueing upside UNKNOWN.

**C.4 DRAM floor (E2, instance b; re-derived here).**
- At 4.116 B/B the wall cannot drop below 101.8 ms at 33.9 GB/s, so at most 8.24 GB/s.
- 10 GB/s needs at most 3.39 B/B, or 2.88 at 85% sustained.
- Every 10 GB/s composition therefore contains a traffic cut. E1 is the only priced one.

## D. Candidates

### W1 `w-route-10gbs-stop`: 10 GB/s on 10t_direct at ten workers is not reachable at realistic prices (STOP)

- **Typed signature.** RawRuns -> Output, the whole call: fresh `decode_parallel`, Wikidata x4, ten workers,
  `10t_direct`. This is a bound, not a body.
- **Stages replaced.** All of them, by composition. The inversion work is front 105.6 + construction 55.3 + chase
  and visit work 43.9 = 204.7 model ms x1. The fresh-output path is 120.2 model ms x1: first touch, CRC, RLE1, stores,
  byte-proportional memory and other.
- **Mechanism of the bound.**
  - The requirement (C.1/C.2) is set against the composed union of every family's charged ceiling (W2's table)
    under the measured composition factors.
  - The DRAM floor (C.4) is a hard side constraint.
  - The Finish job's visit compute is hidden (B). With every inversion family free, the planner's "zero-cost
    inversion" bound is 12.31 GB/s anchored (map/prices.md:30). 10 GB/s needs **63-99% of all inversion work removed**
    (128.4-201.9 of 204.7 model ms).
- **The bound in numbers (#3940 head; model ms x1; c needed so that stack x c >= requirement):**

| stack | sum | c needed (real conv / anchor) | best measured c |
|---|---:|---|---:|
| best exact stack, realistic | 39.9 | 3.16 / 3.38 | 1.051 |
| every family at charged ceiling, no visit body | 121.7 | 1.04 / 1.11 | 1.051 |
| same, plus the visit free oracle (spelling share hidden) | 176.0 | 0.72 / 0.77 | 1.051 |
| on master: realistic / ceilings / plus visit oracle | 24.1 / 91.3 / 145.6 | 5.2-5.6 / 1.38-1.48 / 0.87-0.93 | 1.051 |

- **Minimum set (exhaustive over the 63 family subsets that contain the mandatory traffic cut; w_composition.py §6):**
  - At c = 1.051, the smallest set is front + output-memory + visits, all at ceiling. The visit body must be worth
    6.7 ms x1 with every other family at ceiling (anchor; -1.8 at the real conversion), and **80.0-88.5 ms x1 with
    the others at their realistic values**.
  - At c = 0.836, the set is construction + front + output-memory + visits. The visit body must be 29.1-39.8 ms x1
    with the others at ceiling, and 110.9-121.6 with them realistic.
  - At c = 0.669, **no subset reaches the requirement** (union 176.0 against 188.5-201.9). Only the LZ77 phrase-copy
    free oracle (96.2, #4010) gets the union over it, and then the phrase constructor would have to cost at most
    16-29 ms x1. The record's copy routes ran 3.2-37.7x over their budgets (map/live.md:555).
  - The visit body therefore needs at least 80 ms x1 net in the most favourable composition, beyond the 54.3-69.1
    free oracle of visit removal. Under the currency law (one dependent access a level, 8.65 ns a new band), no exact
    visit structure on record clears even the 10.58 bar.
- **Exactness.** The bound changes no value. Every stacked body's exactness is stated in W2.
- **Counts (x1).**
  - n 209,697,662; m 26,567,581; output 838,800,784 B x4.
  - 204,786 output pages x4 and 218,452 faults; 4.116 B/B; S 4.15 ms.
- **Charged cost and bookkeeping.**
  - Not a body: 0 ms. The interference that W2 charges (6.9 realistic, 16.3 ceiling) is inside the sums above.
  - The coupling tax (C.3, 5.6-13.6% of any traffic-neutral saving) is not added. Adding it would only widen the gap.
- **Ceiling and realistic.**
  - Union of charged ceilings: 176.0 model ms x1 (121.7 without the visit oracle).
  - Best realistic: 39.9.
  - Requirement: 128.4-201.9 (anchor) or 120.0-188.5 (real).
- **Held-out regime (PRICED scaling; section F).**
  - The held-out call is 1.31-1.38x the work per output byte, about 4.5-4.7 GB/s now.
  - 10 GB/s needs 231.6-255.6 at c = 1.051, against a union of 249.4: every ceiling plus the full visit oracle.
  - It is unreachable at c <= 0.836.
- **Uncertainty.**
  - c on a direct stack is UNKNOWN (only #3940 measured, as a single body).
  - FJ1's fused IPC is UNKNOWN (3.31 is needed to clear the bar, 4.0 for its ceiling).
  - The DRAM coupling transfer is UNKNOWN.
  - The construction ceilings rest partly on the stale eliminate price, which flatters the route.
- **Plausibility** that 10 GB/s is reachable on this route: 0.02.
- **Prior records.**
  - map/prices.md:26,30 (the 135.0-161.5 cut; zero-cost inversion 12.31 GB/s).
  - L260 (first touch is a floor at fresh semantics; rescue is the reuse lane, an API question).
  - E2 (b-seed-sys-output-l3-evict.md: 102.0 ms, 8.23 GB/s at shipped traffic).
  - L245/L257 (visit compute hidden).
  - #4010/#4029 (copy routes 3.2-37.7x over).
  - map/live.md:47 (every exact construction 1.3-37.7x over budget).
- **Novelty (recombination; facts new to the record):**
  - The planner's 29.2 ms unexplained spelling pool is attributed: in-situ first touch is 70.2 ms x1 against 41.34.
  - The DRAM-rate coupling of the fault cost is priced at 65-158 cycles per GB/s, a 5.6-13.6% composition tax.
  - The direct-route realisation of #3940 is used as a composition factor.
  - It is shown that the visit family must supply at least 80 ms x1 net at realistic incumbents.
- **Verdict: stop.**
  - Binding **FT + MEM + SHARE**: fresh output pages at about 120 model ms x1 (37%) that no inversion body touches,
    and DRAM at 75% of its ceiling with a fault cost that rises with its rate.
  - That leaves the visit family, which the currency law caps, as the mandatory lever.
- **What would reopen it.**
  - A visit-structure body with charged net of at least 80 ms x1 at realistic incumbents.
  - Or a measured direct-route stack composition at c >= 1.04 with every family at its ceiling.
  - Or the reuse lane. That is an owner/API decision and changes the "fresh" objective.

### W2 `w-best-exact-stack`: the best exact stack at ten workers (recombination)

- **Typed signature.** RawRuns -> Output, composed from:
  - Syms -> ThinQ+Strips (#3940) and RawRuns -> ThinQ+Strips (FJ1 fused stream);
  - Syms -> Runs (MTF lane swap);
  - Strips -> Bands (chain fold + PPL, P0);
  - induction (PES-W) and seal/wire bands (aa-interval, rope V4);
  - Output memory (E1 EvictOutput, instance b).
- **Stages replaced.** Pass 1 and the records (#3940), part of scan+Huffman+MTF issue (FJ1, lane swap), part of
  eliminate, seal and wire (fold, P0, PES-W, aa-interval, rope), and part of the Plan stages' route excess (E1).
- **Bodies, interference and values (model ms x1; realistic / charged ceiling after interference):**

| body | family | realistic | ceiling | kept | exactness | source |
|---|---|---:|---:|---:|---|---|
| #3940 front-ranks (held) | front | 17.63 | 25.48 | 1.00 | its tests (held PR) | map/live.md:20; map/prices.md:441; INV1/front-joint.md:18 |
| FJ1 co-issued decode+queue | front | 1.70 | 23.40 | 1.00 | same operations, one stream | INV1/front-joint.md:157-166 |
| MTF lane swap / slot floor | front | 1.88 | 6.40 | 0.75 | lane swap PROVED (mtf--2--check.md:4) | INV1/mtf.md:128 |
| Huffman family | front | 0 | 2.70 | 1.00 | no body | INV1/huffman.md:145 |
| sparse magic scan | front | 0 (checker -0.1) | 3.60 | 1.00 | exact | INV1/huffman--2--check.md:16-23 |
| chain fold 1a-bf + PPL increment | construction | 6.28 | 14.36 | 1.00 | exact | b-seed-words-chainfold-nodebuild.md:13; INV1/bands.md:162-164 |
| P0 paired gap (VM only) | construction | 1.57 | 3.04 | 1.00 | exact layout; no i9 verdict | b-seed-words-chainfold-nodebuild.md:255-270 |
| PES-W / mispredict family | construction | 1.81 | 6.28 | 0.72 | PES-W exact | INV1/induction.md:4,165 |
| aa-interval | construction | 2.62 | 6.22 | 0.82 | UNKNOWN | W00/seed-seed-words.md Pick 3 (3.2 at the 0.65 wire price) |
| rope join-log-replay V4 | construction | 0.49 | 4.84 | 0.60 | exact | b-seed-dyn-rope-elim-fused-sealwire.md:12,294 |
| E1 EvictOutput (instance b) | output memory | 5.98 | 17.99 | (recomputed) | value-neutral | b-seed-sys-output-l3-evict.md:215-216 |
| scheduling, CRC fold | - | 0 | 2.5 / 4.9 | - | no body (STOP) | stops-c.md:733, :640 |
| **total** | | **39.9** | **121.7** | | | |

- **State bookkeeping (interference, charged).** The kept factors make the stack exact as priced. Each term is
  charged on the whole set.
  - The fold removes 740.6k of 2.67M steps (27.7%) and 18.2% of bands. PES-W keeps 0.723, aa-interval 0.818 and
    rope 0.6 (UNKNOWN share).
  - Under FJ1's 4-wide fused stream an MTF slot is worth 0.25 / 0.334 cycle, so it keeps 0.75.
  - E1's recovered route excess loses Pass 1's 3.96 ms x1 (gone under #3940), and 27.7% of induction's and 18.2% of
    wiring's excess (the fold). E1 is then 11.88 x 0.835 - 3.94 = 5.98 realistic and 18.80 - 0.81 = 17.99 ceiling,
    against 10.67 / 25.15 alone.
  - **Interference charged:** 6.9 realistic (0.63 + 0.69 + 0.58 + 0.32 + 4.69) and 16.3 at ceiling.
  - Each body's own bookkeeping is charged in its source file.
- **Projected composition (PRICED; wall = 135.9 - 0.38534 x c x sum):**
  - Realistic: 119.7 / 123.0 / 125.6 ms, that is **7.01 / 6.82 / 6.68 GB/s** at c = 1.051 / 0.836 / 0.669.
  - Ceilings: 86.6 / 96.7 / 104.5 ms (9.68 / 8.67 / 8.02 GB/s).
  - On master (no #3940; FJ1 0.2 / 14.5): 24.1 realistic, so 6.47-6.65 GB/s.
  - The DRAM-rate coupling at the realistic stack is -5.0 ms x1 with E1's traffic (+4.7 without). It is UNKNOWN and
    not credited.
- **Ceiling and realistic saving.** The ceiling is 121.7 model ms x1 and the realistic saving 39.9, both before
  composition (26.7-41.9 composed). The bar is 10.58.
- **Held-out.** 50.4 realistic and 153.2 at ceiling per 838.8 MB (front x1.425; fold+PPL dev 4.37 / 10.33; rope dev
  0.55 / 8.35; construction x1.59 UNKNOWN; E1 unchanged per byte, UNKNOWN).
- **Uncertainty.** 0.6.
  - Seven of the nine bodies are priced only.
  - FJ1's realistic sits at IPC 2.9 (range -3.8 to 8.3).
  - E1's flush price and attribution are UNKNOWN.
  - P0 and aa-interval exactness and transfer are unverified on the i9.
  - The kept factors for rope and MTF are assumptions.
- **Plausibility** that the stack realises at least the bar: 0.8. #3940 alone measured 5.44 ms wall (about 14 model
  ms). The rest of the stack realises at least the bar with probability 0.35.
- **Prior records.**
  - #4010 enumerated recombinations of 34 known operations; its best was -0.10%. This stack differs because it is
    built from the climb's priced sub-bar bodies plus #3940 and E1.
  - The 0.5.35 stack (composition reference).
- **Novelty: recombination.** It introduces no new operation. The new fact is the priced interference:
  - E1's recovered term shrinks by 4.69 ms x1 under #3940 and the fold.
  - The fold takes 27.7% of PES-W's steps and 18.2% of aa-interval's bands.
- **Verdict: candidate (composition; recombination).** It clears the bar composed, but its projected wall (119.7-125.6 ms) is
  36-42 ms short of 10 GB/s.

## E. Minimum set of new operations for 10 GB/s on this route

All four are needed together. No smaller set exists in the record.
1. **A traffic cut of at least 0.73 B/B.** It is mandatory (C.4). The only priced body is E1 EvictOutput.
2. **The front at its issue floor.** This means #3940 plus an FJ1-class fused stream at about 4 IPC (unprecedented;
   the best stage on the route is 3.05), plus the MTF slot floor.
3. **Construction at its charged ceilings.** Fold + PPL, P0, the mispredict family, aa-interval and rope.
4. **Either super-additive composition (c >= 1.04-1.11) or a visit-structure body worth at least 6.7-80 ms x1 net**
   (with others at ceiling or at realistic values). No exact visit structure on record has a positive charged net
   (W1).

The fresh-output path (first touch 70.2 in situ, byte memory 51.9, CRC 12.75) is outside every inversion family.

## F. Held-out regime (m/n 0.2247, 4.45 B a visit)

- **Scaling per output byte (PRICED):** front x1.41-1.44 (INV1/front-joint.md:56); construction x1.41-1.77; chase
  and visit work x1.77 (visits a byte); the fresh-output path x1.0.
- The call is then 424.8-448.1 model ms per 838.8 MB, against 324.9. The projected wall is 177.7-187.4 ms
  (4.5-4.7 GB/s).
- 10 GB/s needs 243.4-268.7 model ms x1 before composition, a 55-58% cut against 41.5% on Wikidata.
- The stack is 50.4 realistic, and 153.2 / 249.4 at ceiling without / with the visit oracle.
- **Unreachable at c <= 0.836, and at c = 1.051 only with every ceiling.** The route is further from 10 GB/s in the
  held-out regime than on Wikidata x4.

## G. Witness and next actions

- **Witness.**
  - From the repository root: `python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/w_composition.py`
  - It reads the bundle above with `git show` and checks its sha256. It also reads synth/tools.py and
    research/cost-map/results/i9-prices.json.
  - It writes `synth/C/scripts/out/w_composition.{txt,json}`.
  - Key output:
    - "CPU 329.4 ms x1 ... kernel 59.2"; "the model is 23.3 higher"; "+0.6 .. +8.3 above it".
    - "in-situ first touch ... 70.2 ms x1 against the model's 41.34 -> +28.9".
    - "fresh-output excess 69.3".
    - "realisation 0.80 [0.66, 0.96]"; "slope 65.0 below the call, 157.7 above".
    - "sum: realistic 39.9; ceiling 121.7 without visits, 176.0 with the visit oracle".
    - "composition factor c at which the stack reaches 10 GB/s: realistic 3.16 .. 3.38; ceilings without visits
      1.04 .. 1.11; with the visit oracle 0.72 .. 0.77".
    - "c 0.669 ... NONE".
    - The held-out line "c 0.836: ... UNREACHABLE".
- **Next action, W2.** The cheapest step that raises or kills it is the E1 x #3940 2x2 on the i9, with the IMC and
  `cycles:k` groups of the contended-first-touch harness. It would measure in one run:
  - the largest unmeasured piece (E1);
  - the Pass 1 interference (E1's term under #3940);
  - the DRAM-coupling term (kernel cycles a fault at lower traffic);
  - a direct-route composition factor c.
  - This is the principal's to queue: workers here may not request the i9.
- **Next action, W1.** None for the route. It returns only through one of its reopen conditions. A visit-structure
  body is the only lever large enough, so the climb's visit cells should price against the 80 ms x1 net requirement,
  not the 10.58 bar.

## H. Evidence classes

- **MEASURED (bundle, counters, readbacks):**
  - the call's CPU, kernel, faults, stalls, store buffer, IMC traffic, S and instructions;
  - the 0.5.33 stage cycles;
  - #3940 0.960 and the 0.5.35 arm and stack ratios;
  - the micro fault costs.
- **PRICED:**
  - the ledger closure;
  - the 70.2 ms first touch (one micro user price);
  - the coupling slopes and tax;
  - the requirement, the c scenarios, every stack value and the interference factors;
  - the minimum-set enumeration (exhaustive over subsets, on priced inputs);
  - the held-out scaling.
- **PROVED (cited, not new):** lane-swap exactness (INV1/mtf--2--check.md:4). E1 is value-neutral by the SDM
  semantics of CLFLUSHOPT (b file).
- **UNKNOWN:**
  - c for a direct stack;
  - FJ1's sustained IPC;
  - E1's flush price and policy;
  - P0's i9 transfer and aa-interval's exactness;
  - the causal transfer of the coupling from micro to call;
  - the held-out construction scale and E1 held out.
