# R4 simd-realisation: realistic AVX2 prices for the CONDITIONAL interval-walk constructions

Status: FINAL (2026-12-24). Build-free: Python 3 + numpy on the captures, mechanism inputs L and p only (sa, isa,
lcp and T are not used). Scripts and raw outputs are in research/inversion-discovery/rounds/R4/simd-realisation/.

## Question
Three constructions are CONDITIONAL on a per-event price near one MLP hop:
- (a) P8 forward band simulation: 12,072,613 dependent piece lookups x1. Scalar kernels are STOP at the VM (P9).
- (b) R2 cut-orbit-bands: 6,040,140 compressed events at 1.33 ns, under allowances A1-A4.
- (c) R1 orbit-ruling-sets lazy claim: needs c_t <= 0.28 ns per walked step.

For each one I ask four things:
1. What is the minimal AVX2 kernel on the i9 (no AVX-512)?
2. How many uops does it cost per event?
3. What does it cost at map/prices.md rows, with explicit throughput assumptions and the P9 realisation evidence
   applied?
4. Does it survive by at least one bar (8.05 ms) against its hole budget?

For P8 I also count, in numpy on fresh blocks, the Nishimoto-Tabei balancing that a branchless fixed window needs.

The hole budgets are taken after the bar (BRIEF s3):
- Strips->Bands: 39.79 pf, replacing 47.84 (arena 8.82 + elimination 29.35 + seal 9.67).
- Links->Output: 90.61 pf, replacing 98.66.

A mechanism therefore "survives by >= 1 bar" when its charged cost is within the budget, which is the same as
saving at least 8.05 ms against the replaced stages. Margins inside the budget are also reported.

## Mechanism or bound (exact)

### M0. Throughput assumptions (stated, not measured)

**Core and clock.**
- The target is the i9-10900K: a Comet Lake (Skylake) core, AVX2 only, with GDS (Downfall) mitigation.
- The clock is 4.88 GHz, implied by the 10T branch_miss row (17.8 cycles = 3.65 ns, i9p:5146).
- The core issues at most 4 fused uops per cycle, so 0.0513 ns per uop.
- Vector ALU work runs on p0, p1 and p5; shuffles and unpacks run on p5 only.
- Per cycle it has 2 loads and 1 store. L1d is 32 KiB and L2 is 256 KiB.

**Uop and latency counts.**
- `vinserti128 ymm, m128` costs 2 uops (a load plus p015).
- `vpblendvb` costs 2 uops.
- A store-forwarded reload has about 6 cycles of latency; an L2 hit has about 14 cycles.

**Gathers under GDS.**
- These come from the physical-i9 catalogue (cost-map/results/primitive-catalogue.json; map/prices.md s5).
- chase_k8_gather (vpgatherdd) costs 0.951 ns per row, against 0.450 for scalar chase_k4. The catalogue notes
  "slower than scalar K=4 on GDS-mitigated CPUs". That implies about 37 cycles per dependent ymm gather.

**Memory price.** The price of a dependent L2-resident hop with 8-way MLP is rand_hop_mlp_open_l2 at 1.33 ns 10T
(i9p:4961). There is no row with more than 8 lanes, so the analysis never takes credit for 16-lane MLP.

**P9 realisation calibration.**
- The VM's walk16 measured 2.85 ns per lookup, which is about 6.0 VM cycles.
- My static bound for walk16 on the VM is 3.0-3.75 cycles: it is latency-bound by its two gather levels, and its
  load ports need 48 gather loads per 8 lane-steps.
- Realised over static is therefore **x1.6**, and that factor is applied to non-memory core work below.
- For scalar code, P9 and P10 show that a compiled interval-walk step runs at about 1.7-2x its essential
  instruction count and is bound by instruction throughput and mispredicts. MLP does not help (P10: "interleaving
  makes it slower").

### M1. P8 on AVX2: three kernel shapes

**K-G: walk16 as it stands.** The P9.3 kernel (`simd::walk16`, harness/src/bin/lane.rs) works per 8-lane
half-step:
- It gathers mend, add and target|byte at the piece, then the ends at target+0..2. That is 6 vpgatherdd per 8
  lane-steps, plus about 27 uops of compare, blend and store work.
- Under GDS the 2-level gather chain costs about 2 x 37 + 10 cycles per group-step.
- With two groups overlapped, that is **1.08 ns per lane-step at best**, and only if a gather issues every 7.5 cycles
  or faster. That throughput is unmeasured.
- At catalogue serialisation it is **5.71 ns per lane-step** (6 x 0.951).
- The VM's fast gathers do not transfer to the i9. K-G is dominated by K-T below and is not recommended.

**K-T16 / K-T8: gather-free transposed loads (new).** The balanced piece table holds one 16-B record per
sub-piece. This is P10's inline window (`prb`/Mv32), shrunk to 16 B by u16 relative fields:

| dword | content |
|---|---|
| 0 | tgt:16, g:16. g = image start - start(tgt) |
| 1 | s1:16, s2:16. Interior piece starts inside the image, relative to its start; 0xFFFF = none |
| 2 | s3:16, mend:16. mend = ORIGINAL end - sub start - 1 |
| 3 | lst:16, byte:8, flags:8. lst = sub start - ORIGINAL start |

- **State.** Each lane holds (i, o, dr, dl): the piece, the offset, the right margin and the left margin.
- **Step.** Let c = [s1 <= o] + [s2 <= o] + [s3 <= o]. The next state is i' = tgt + c and o' = o - sel, where sel is
  -g if c = 0 and s_c otherwise. The margins update as dr = min(dr, mend - o) and dl = min(dl, lst + o). The byte is
  emitted.
- **One dependent load per lane-step**, and no gather.

Uops per 8-lane group-step:

| part | uops |
|---|---:|
| index extraction: vpslld, one 32-B store, 8 reloads | 10 |
| record loads: 4 vmovdqu xmm + 4 vinserti128 m128 | 12 |
| 4x4-dword transpose: 8 unpck on p5 | 8 |
| field unpack (and/shift) | 7 |
| compute: o+1, 3 cmpgt, 3 mask-sum, -g, 3 blendv, o-sel, dr min (2), dl min (2), terminal flag + movemask, blend | 23 |
| byte log: vpshufb + combine + vmovq store | 5 |
| loop and any-terminal branch | 3 |
| **total** | **68 = 8.50 per lane-step** |

- **Issue bound:** 2.12 cycles = 0.436 ns per lane-step.
- **Latency chain** per group-step is about 30 cycles: vpslld 1 + store-forward 6 + L2 14 + insert/unpack 5 + compare
  and sum 4. That is 1.88 cycles per lane-step with 2 groups (K-T16) and 3.75 with 1 group (K-T8).
- **Ports:** loads take 16 per 8 lane-steps, about 1 cycle per lane-step; p5 takes about 11-12 uops per group-step.
- K-T16 is therefore issue-bound and K-T8 is latency-bound. Both sit below the 1.33 ns row statically, so the core
  work fits under the cited memory price only if it overlaps with it. Tier F assumes that.

**Byte emission.**
- The kernel writes one transposed qword of 8 bytes per group-step. Every 8 group-steps an 8x8 byte transpose turns
  these into per-lane tapes, at about 0.5 uop per word byte. A band's word is then a contiguous slice of its lane's
  tape.
- The band-end code (literal, inline16 or LONG) uses R2's rows.

**Refill (scalar, per band).**
1. A movemask and tzcnt loop finds the lanes that terminated.
2. Write the band record.
3. The next start is x' = x + dr + 1.
4. Find its piece with one 16-B load of the following sub-piece ends and 3 compares. This is the `prb` restart
   scan.
5. Literal starts (an LF(R) piece) are finished in place: width min(original end, component end) - x', word = the
   piece byte.
6. At the end of a component, take the next one.
- P10 measured about 1-2 mispredicts per band in the scalar kernels. Here I charge 1.0, 1.25 and 1.5 per band.

**The lane schedule is a new obstruction, not visible in the P9.3 floor.**
- walk16 takes its starts (x, piece, margin) from the scalar walk's `starts3`, so its lanes never wait for a band
  start.
- In a real P8 kernel the next band start inside an R-component is x + dr + 1, which is serial in the previous
  band. Lanes must therefore own whole components.
- Components are heavy-tailed. On block 45 one component (rows 14,007-14,992) holds 46 bands of about 690 lookups,
  which is **54.2% of the block's lane-steps**. With 16 lanes and one block in flight, lockstep groups pay
  **2.65x the useful lane-steps** (C2).

**Seeding with left margins (exact).**
- A lane started at any row s of a component, carrying the left margin dl as well as dr, finds exactly the band
  containing s: [s - dl, s + dr], clipped to the component. This follows from the glue law, because all rows of a
  band share the same original piece at every step.
- Cut wide components at seed rows every X rows. Segment j owns the bands whose start lies in [seed_j, seed_j+1). Its
  lane first walks the band straddling seed_j to learn where its own bands begin, and publishes it; it never
  emits that band.
- When the owner of the straddling band reaches its start, it emits the published walk if that walk has finished,
  and walks the band itself otherwise. Each band is then emitted exactly once, deterministically, in one thread.
- Cost:
  - 2 uops per group-step for dl;
  - a few uops per band start;
  - one start-piece search per seed;
  - duplicate walks when the publication is late. These are counted by timed simulation (C2).

**Balancing, Nishimoto-Tabei style, with margins on the original ends.**
- An image holding k >= K+1 interior starts is cut at u_K, u_2K, and so on. Sub-pieces keep the translation, the
  byte and the ORIGINAL end.
- K = 3 gives the 4-window that K-T uses. K = 7 would allow an 8-wide compare but doubles the record to 32 B and
  the tables to 86-278 KB. K = 1 explodes (C1).

### M2. R2 tower on AVX2

**The scalar form is R2's own design.** Eight interleaved depth-first lanes do, per event:
- pop;
- a nested-chain jump (chain record, offset, depth, chain-string push), or a 16-ary SIMD search of the cut list;
- the overlaps (band emit or child push).

The essential count is about 30 instructions per event. At IPC 3 that is 2.05 ns per event, which matches the
event, push and search rows of R2's Tier B (12.36 ms / 6.04M). Compiled code costs about 45-55 instructions (P9's
1.7-2x).

**Lockstep AVX2 form, K-R2.** Eight lanes each run their own DFS, with every event taking A4's uniform path (a
chain step, then a search). Uops per 8-lane group-step:

| part | uops |
|---|---:|
| pop: stack-top extraction 9 + 8 record loads/transposes 20 + unpack 6 | 35 |
| chain record: extraction 9 + loads/transpose 20 + unpack 6 + 3 updates | 38 |
| chain strings as (pointer, length) references | 17 |
| 16-ary search: per lane horizontal, about 10 uops per level | 160 |
| overlap enumeration for span <= 16: per lane 16-record compare/select, about 20 | 160 |
| compress-stores (children, bands): vpermd LUT per lane | 80 |
| loop | 5 |
| **total** | **about 495 = 62 per event** |

- The search pays 2 levels. 29.5% of searches need at least 2 levels, so P(any of 8 lanes needs 2) = 0.94.
- 62 uops per event is **3.18 ns per event static**, worse than the scalar form. R2's work is horizontal inside a
  lane: a search in that lane's own list, and variable-count outputs that AVX2 can only compress-store per lane,
  with no scatter. SIMD therefore buys nothing for R2.
- Lane drain does not matter here, because the kernel is core-bound. The R2 check gives 1.02-1.21x for an
  interleaved root schedule.

### M3. R1 lazy claim on AVX2

There is no SIMD route.
- Open's chase stays scalar on the i9: gathers lose under GDS (chase_k8_gather 0.951 against chase_k4 0.450 ns
  per row).
- The lazy claim adds about 7 uops to every walked visit:
  - shr+and to extract the twin/twinR bits from the link word (2);
  - a 4-entry LUT load giving the reset mask (1);
  - a packed two-byte counter, add and and (2);
  - a biased-overflow test plus jnz, which takes the claim branch, rare and predictable (1-2);
  - about 0.5 uop of spill for the 4-lane GPR pressure.
- The dynamic ruler bit reuses the TAG bit that the chase already folds once per K-lane iteration, so it adds 0
  uops. The claim's store into the partner's link word is rare.
- Fully exposed, this is 0.359 ns per walked step; with 6-10 uops, 0.31-0.51.
- The chase at 10T is memory-stalled: 1.433 ns per visit realised, against its 0.933 floor (port 6, i9f:56-58).
  That leaves about 16 issue slots per visit in which these uops could hide. How much of them hide is the
  open question.

## Exactness

**K-T transition.**
- (i, o) to (tgt + c, o - sel) is exactly the piecewise translation restricted to sub-pieces, since a sub-piece keeps
  its parent's translation.
- The window is exact when every image holds at most 3 interior starts. K = 3 balancing guarantees this:
  - here, window position <= 3 on 100% of 409,498 band-start steps (C1);
  - P9.3 native, 233/233 with CRC.
- The u16 fields need pieces of at most 65,535 rows. That holds on 8/8 blocks here, but it must be checked at table
  build, with a fallback to 32-B records.

**Bands equal Open's.**
- The margins use the ORIGINAL ends (mend, lst), so the glue law (same original piece at every step) is unchanged.
  The band list is unchanged: 30,773 = Open's on 8/8 blocks, including long bands 3,944 = Open's.
- Seeded segments emit each band exactly once (published-start rule), deterministically.

**Literal bands, primary row, periodicity, RLE1/CRC.**
- Literal bands are finished in the refill exactly as Open finishes them.
- The primary row p is retained (p in R), as in P8.
- Periodic and cyclic blocks: the band list is Open's, so the R1 periodicity (gcd) contract carries over unchanged.
- RLE1 seams and CRC sit downstream (spell/settle) and are unchanged.

**Memory safety.** K-T's loads at computed addresses must be bounded at table build:
- tgt + 3 at most the padded table length;
- every offset field within its piece;
- 3 trailing dummy records.

The kernel is unsafe AVX2, so B5 applies, as in walk16's asserts. Malformed input is rejected by Open's checks
before any table is built.

**R2 and R1** keep their own exactness arguments: R2 233/233 exhaustive, R1 at count level. Nothing here changes
them.

## Counts
All counts use 8 fresh blocks: fit 45, 97, 122 and 170; held-out 249, 333, 383 and 388. None was used in the P8 or
R1-R3 screens.

### C1. Balancing (`bal.py` -> `bal8.jsonl`, `agg_bal.py` -> `bal8_agg.txt`)
- The bands from the glue law equal Open's on 8/8: 30,773, with long bands 3,944 = Open's.
- Lookups (word bytes) 440,271; lane-steps 423,681; literal bands 16,590.
- Unbalanced interior starts per strip image, by count (0 / 1 / 2 / 3 / 4-7 / 8-15 / 16+):
  21,347 / 3,884 / 1,255 / 433 / 471 / 158 / 125, maximum 204.

| K (window K+1) | new pieces | growth | rounds per block |
|---|---:|---:|---|
| 1 | 224,529 | 5.82x | 174-836 (mean 445): explodes |
| **3** | **3,260** | **1.070x** | 3,4,3,3,3,3,4,3 (mean 3.25) |
| 7 | 896 | 1.019x | mean 2.38 |

- This agrees with the native P9.3 balancer: x1 1.065x (1,272,957 -> 1,355,411, 82,454 new), 3.3 rounds per block.
- Window position at K = 3: 0: 66.44%, 1: 20.00%, 2: 12.20%, 3: 1.37%.
- Steps with an empty window are 47.7%.
- With 16-B records the tables are 43-139 KB per block (L2, not L1); with 32-B records, 86-278 KB.

### C2. Lane drain (`drain.py` -> `drain8.txt`; `pipe2.py` -> `pipe2_8blocks.txt`; `split2.py` -> `split2_8blocks.txt`)

Lanes own whole components, so paid lane-steps run well above useful (+0.933 means 1.933x):

| lanes | per block | 2 blocks in flight | 3 in flight |
|---|---:|---:|---:|
| 8 | +0.933 | +0.319 | +0.149 |
| 16 | +1.60 to +1.74 | +0.88 to +1.03 | +0.605 |

- The longest single band is 1,608 lookups (block 383).
- Block 45's heaviest component takes 26,775 lane-steps (54.2%); block 249's takes 17,000 (28.2%).

Seeded splitting with the published-start rule, timed (waste includes duplicate walks):

| X (rows per seed) | seeds / 8 blocks | G1 W1 | G1 W2 | G2 W1 | G2 W2 | duplicates |
|---|---:|---:|---:|---:|---:|---:|
| none | 0 | +0.933 | +0.319 | +1.652 | +0.877 | 0 |
| 256 | 1,169 | +0.287 | **+0.016** | +0.752 | +0.198 | 0.002 |
| 128 | 3,413 | +0.187 | +0.025 | +0.497 | **+0.052** | 0.014 |
| 64 | 9,350 | **+0.177** | +0.070 | +0.294 | +0.114 | 0.04 |
| 32 | 22,994 | +0.257 | +0.226 | +0.357 | +0.223 | 0.14 |

- G is the number of 8-lane groups and W the number of blocks in flight.
- An untimed "no duplicate" bound (`split.py` -> `split8.txt`) is optimistic at small X, because publication
  races the owner.

## Charged budget
x1, pf/10T prices. `price.py` -> `price.txt`. The clock and uop prices are from M0.

**Lane-step price per tier (P8):**
- **F:** rand_hop_mlp_open_l2, 1.33 (i9p:4961). Core work is fully hidden, 8-lane MLP, matching the row.
- **M:** the row plus K-T16's static issue time: 1.33 + 0.436 = 1.77.
- **R:** the row's memory chain (1.33 x 4.88 GHz x 8 = 52 cycles) plus the P9-calibrated non-memory chain
  (16 cycles x 1.6), credited at 8-lane MLP only: 1.99.

**P8-SIMD (K-T), ms:**

| op | F | M | R | rows / basis |
|---|---:|---:|---:|---|
| piece table | 5.88 | 6.82 | 7.73 | F: 0.755M fragments x 7.79 (P8 convention, i9f strip floor). R: bucket 755k x radix_pass_8b 4.1 + target merge 1.36M x radix_pass_4b 2.9 + records x word_copy_le16 0.52 (i9p:5111-5118, 4975) |
| balancing K=3 | 2.26 | 3.50 | 5.00 | F: 82,454 new x (2 x 2.9 + 13 x rand_hop_l1_32k 1.024 + 0.52) + new records x 7.79. M/R: P9.3 estimate 3-8 |
| component-start pieces | 0 | 0.84 | 1.68 | 578,685 R-blocks x merge 2.9. F: inside the table merge |
| **lane-steps** | **15.69** | **21.57** | **27.15** | 11,613,622 x s x (1 + drain): F K-T8 W2 X=256 (+0.016); M K-T16 W2 X=128 (+0.052); R K-T8 W1 X=64 (+0.177) |
| seeds (piece of seed row) | 0.13 | 0.37 | 4.18 | 34k / 99k / 272k seeds x (16-ary 4 x rand_hop_mlp_open_l1 0.67 + 1) [A3-like]. R: binary 14 x 1.024 + 1 |
| left margin + publish checks | 0.28 | 0.28 | 0.28 | 2 uops per group-step + 3 per band at 0.0513 ns/uop |
| byte-log de-interleave | 0.31 | 0.31 | 0.31 | 0.5 uop per word byte |
| band records, words, LONG | 1.45 | 1.45 | 4.90 | R2 rows (records/inline16 0.57 + LONG 0.88). R: seal floor 5.92 per band (P8 convention) |
| refill logic | 0.83 | 1.24 | 1.66 | 1.0 / 1.5 / 2.0 ns per band x 827,858 |
| refill mispredicts | 3.02 | 3.78 | 4.53 | 1.0 / 1.25 / 1.5 per band x branch_miss 3.65 (i9p:5146) |
| **total** | **29.85** | **40.15** | **57.41** | budget 39.79 |
| margin to budget / saving vs 47.84 | +9.94 / 2.24 bars | -0.36 / 0.96 bar | -17.62 / -1.19 bars | |

**Break-even lane-step price:**
- 2.17 ns with tier-F fixed costs.
- 0.70 ns with tier-R fixed costs. That is below the 1.33 row, so no walk kernel saves P8 if per-band, table and
  balancing costs land at R.
- So P8-SIMD's fate is decided mostly by the per-band and table side, not the walk. This is P10's finding again.
- A branch-free batched refill (vpermd-LUT compaction of terminated lanes, vector x' = x + dr + 1, about 0.4
  mispredicts per band) would move M from 40.15 to about 37.6, saving 1.27 bars.

**Paired-ratio check (reject-only).** P9.3's full P8-SIMD VM estimate of 50-65 ms, against Open's 48-70 ms on the
same VM, gives a ratio of 0.71-1.35. That projects to 34.0-64.7 ms on the i9. The optimistic end is within 39.79,
so the check does not reject.

**R2 tower** (setup 12.21 and bands 1.45 from R2's Tier B):

| realisation | ns per event | total ms | margin | saving |
|---|---:|---:|---:|---:|
| F: R2 Tier B (A1-A4; events + pushes + search) | 2.05 | 33.86 | +5.93 | 1.74 bars |
| M: scalar, 45 compiled instructions at IPC 3, A4 mispredicts | 3.08 | 40.07 | -0.28 | 0.96 bar |
| R: scalar, P9-calibrated 55 instructions at IPC 2.75 | 4.10 | 46.27 | -6.48 | 0.20 bar |
| SIMD K-R2 static (62 uops), span > 16 mispredicts only | 3.18 | 36.93 | +2.86 | 1.36 bars |
| SIMD K-R2 x1.6 (P9.3 realised/static) | 5.09 | 48.45 | -8.66 | -0.08 bar |

The walk allowance inside the budget is 26.13 ms, which is 4.33 ns per event all-in, including mispredicts. A1's
1.33 ns per event is below even the static minimum: 30 instructions at IPC 4 is 1.54 ns.

**R1 lazy claim** (19,606,875 walked steps; margins from R1: +5.41 hot, +2.54 DRAM at c_t = 0):

| c_t (ns per walked step) | hot scratch margin / saving | DRAM scratch margin / saving |
|---|---|---|
| F: 0 (all 7 uops hidden) | +5.41 / 1.67 bars | +2.54 / 1.32 bars |
| M: 0.179 (50% hidden) | +1.89 / 1.24 bars | -0.98 / 0.88 bar |
| R: 0.359 (exposed) | -1.63 / 0.80 bar | -4.50 / 0.44 bar |

To survive, 23% of the added uops must hide with hot scratch, or 64% with honest DRAM scratch.

**Conditional allowances (labelled):**
- **S1:** a K-T lane-step costs the 8-lane L2 MLP row (1.33), with core work overlapped (F).
- **S2:** two blocks' 16-B tables are co-resident in L2 (W2), at 86-278 KB per pair. This is false for the largest
  pairs.
- **S3:** the published-start rule's duplicate rate is as simulated.
- **S4:** the refill costs at most 1.0 mispredict per band (F).
- **S5:** balancing is fused with the table build, at 2.26 ms (F).
- **S6 (A3-like):** a seed search costs 4 L1 MLP levels.
- **R2's A1-A4** and **R1's c_t, hot scratch and wiring bits** stay as their rounds label them. The P9 realisation
  applied above prices A1 at 3.1-4.1 ns per event.

## Verdict

**P8-SIMD (K-T16/K-T8, gather-free, balanced K=3, seeded): CONDITIONAL, at about one bar.**
- Tier F costs 29.85 ms, saving 2.24 bars. Tier M (realistic) costs 40.15 ms, 0.36 ms past the budget, saving 0.96
  bar. Tier R costs 57.41 ms and loses to Open.
- It survives by at least one bar only under S1-S5.
- The walk16 port (K-G) is not viable on the GDS i9 (1.08-5.71 ns per lane-step). A gather-free kernel is required.
- New obstruction: serial band starts inside components cost 1.65x lane-steps unless seeded. Left-margin seeds with
  published starts bring this down to +1.6-5.2%.

**R2 tower: STOP for an AVX2 realisation.**
- Lockstep K-R2 is no cheaper than scalar: 36.93 static and 48.45 realised, against scalar Tier B at 33.86.
- At realistic scalar prices the tower costs 40.07-46.27, which saves less than one bar.
- Scope: i9, AVX2. Reopen only with a measured scalar tower walk of at most 26.13 ms x1, including mispredicts.

**R1 lazy claim: CONDITIONAL (premise unchanged, now with a uop count).**
- Exposed c_t is 0.359 ns, against a break-even of 0.276 (hot) or 0.130 (DRAM).
- It survives at M only with hot scratch: 1.24 bars.
- There is no SIMD route.

**Overall.** No construction survives by at least one bar at realistic (M) prices with honest premises. P8-SIMD and
R2 each land about 0.3 ms past the budget line at M. The expected value is at most about one bar, which agrees with
the principal's parked ~1-bar CONDITIONAL for P8-SIMD (P9.3).

The most informative next step, only if one bar is wanted: a native K-T16 kernel with the real refill (serial
starts, seeds, byte log, branch-free batched refill). Measure it on the VM by paired ratio, rejecting if the
optimistic projection exceeds 39.79. Then measure on the GDS-mitigated i9.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/simd-realisation
python3 bal.py 45 97 122 170 249 333 383 388 > bal8.jsonl         # ~7 s: balancing, window, bands == Open
python3 agg_bal.py bal8.jsonl > bal8_agg.txt
python3 drain.py 45 97 122 170 249 333 383 388 > drain8.txt       # whole-component lanes, per block
for G in 1 2; do for W in 1 2 3; do python3 pipe2.py $G $W 45 97 122 170 249 333 383 388; done; done > pipe2_8blocks.txt
python3 split.py 45 97 122 170 249 333 383 388 > split8.txt       # untimed seed bound (dup / no-dup)
python3 split2.py 45 97 122 170 249 333 383 388 > split2_8blocks.txt   # timed published-start simulation
python3 price.py > price.txt                                      # all tiers
```
