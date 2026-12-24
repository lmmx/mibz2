# C/b seed-words-rankcut-level-composition: branch-free level-batched nested composition with rank cuts

Inventor worker of `explore--paid-inversion-climb` (climb instance b, seed pick from
`synth/W00/seed-seed-words.md` pick 2a). Root **Strips->Bands** (budget 42.67 x1 ms, 10t_direct, 0.5.35;
replaces arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251). Build-free: Python 3 + numpy on the shared
captures only. Pins: decoder origin/master `10ffe9de12b6`, captures per `../../captures/MANIFEST.json`.

Status: **COMPLETE** (build-free). Three results: **C1** STOP for the seed body as stated (its own kill test:
5.29x compositions); **C2 FCLW2**, a new exact representation (forest-compressed lane walk on the first-return map to
the root images, with a second static kid forest) that halves the dependent iterations against shipped elimination
steps, MARGINAL (realistic +2.6 ms x1 at corrected elimination prices, ceiling 27.3, kept for composition);
**C3** STOP for the level-synchronous (BSP) reading of #4010's nested composition (dominated by C2).

## 0. Pick, budgets, holds

- Root `Strips->Bands`, budget 42.67 (`T.budget`), replacing arena 9.819 + eliminate 32.666 + seal 10.766 = 53.251.
  Narrower root `Strips->Induced` 31.90 (replaces arena + eliminate = 42.485).
- **Corrected prices** (vocab/prices.md, corrections from the climb's first cells; synth/INV1/induction.md:18-24):
  eliminate is 0.5.33-era stale; 0.5.35 ships elim-v6b and atlas-elim-bm8, so eliminate is **18.2-24.6 ms x1**
  (6.8-9.2 ns a step), not 32.666. Arena and seal are also stale (kernel changed), with no corrected value. This file
  prices against the replaced total **38.8 / 42.0 / 45.2** (corrected low / mid / high) and quotes the stale 53.25
  beside it. Ceilings use the corrected high (45.2), realistic savings the mid (42.0).
- Seam (map/code.md section 10): inputs `edges[..4ns]` = strips with absolute `to` plus `image_order` (strips sorted
  by image start), `thin` per byte, n, ns, `rle_meta.first`; outputs `cursors[256]`, `bands` (Band u64 `end:20 |
  dst:20 | code:24`, in byte then retained-rank order), the dictionary (256 literals, inline 1..15, deduped LONG),
  `rle_meta.ret_start/raw_mass/suffix_bands/interior_bands/valid`. Every body here reads `image_order` as given
  and produces all of these.
- The seed (W00 pick 2a): process the container forest level-synchronously from roots (images in thin rows, or
  straddling); a strip's pieces = its container's pieces cut to the image by two rank queries on a global piece-start
  bitvector plus a bulk translated copy, stream-compacted; words as suffix references, distinct LONG band words
  flattened at seal; exact-chain fold pre-pass. Seed lb 15.2 / est ~48, unc 1.0, p 0.03. Seed kill test: simulate the
  level schedule; STOP if the level-synchronous work exceeds about 3x #4010's compositions.
- Holds (map/live.md): no live hold covers arena, eliminate or seal; `elim-order-expensive-steps` expired 16:11:45Z and
  is STOP. This body reads the shipped Strips only: it does not draw on Pass 1, the run records or `ret_start`, and
  builds no second producer of them. The exact-chain fold is the sibling task `seed-words-chainfold-nodebuild`; it is
  not re-priced here.

## 1. STOPs and records that bind this pick

- **L282 / #4010 nested strip composition** (stops-c.md:374): exact 233/233, 863,799 nodes against 1,802,974,
  1,052,020 compositions + 446,349 hops against 2,668,970 steps, but **1.971x** shipped build+elimination+seal (v2
  rescue 2.103x); callgrind 1.52x instructions, **2.57x** simulated mispredicts. Binding **MISP** ("where an image is cut
  depends on the data"). Rescue: cut work without adding data-dependent branches; price mispredictions beside steps.
- **L192 / L224** (stops-c.md:291, 306): branchless selection inside the elimination turns control dependence into data
  dependence on the next-node chain: 45% fewer mispredicts, 46-49% slower (BM1-BM6 1.05-1.34x). Binding **CHAIN**.
  Batching helps only where the elements of a batch are independent.
- **L16** (stops-a.md:306): 50% of step time is `join()`; 8 B SLP rules cut steps 33.7% and lost (dictionary 0.203 ->
  0.385 ns/row). Rule creation is the cost, not latency.
- **L246** (stops-c.md:325): per-strip fixed work 33 ns x 755,021; an arena-free producer saves <= about 2.2 ms.
- **L13** (stops-a.md:281): any replacement must keep random accesses <= m and the working set within Open's L2.
- Currency law (map/theory-structure.md section 2.7): one dependent access a level (1.33 ns L2 MLP, 4.45 L3) plus 8.65 ns a
  new band, plus detection.

## 2. The level schedule on the captures (the seed's kill test)

Script `scripts/rlc_census.py` (exact on the captures; x1 band counts equal production's `bands` on 8/8 blocks,
27,235 = 27,235). Per strip, x1 captures (8 blocks, 21,957 strips) / dev (8 blocks, 24,469 strips):

| quantity | x1 total | x1 per strip | dev per strip |
|---|---:|---:|---:|
| images inside one domain (container exists) | 17,791 | 0.810 | 0.760 |
| images in thin rows only | 1,050 | 0.048 | 0.072 |
| straddling images | 3,116 | 0.142 | 0.168 |
| strips in a strip-level dependency cycle (SCC of s -> every domain overlapping I_s) | 16,186 | **0.737** | 0.573 |
| flat pieces of all domains (the seed's piece-start bitvector content) | 162,067 | **7.381** | 6.890 |
| thin runs (the other global cells) | 16,638 | 0.758 | 0.889 |
| #4010 nested: nodes | 25,502 | 1.161 | 1.214 |
| #4010 nested: compositions | 30,650 | 1.396 | 1.330 |
| #4010 nested: entry hops | 15,770 | 0.718 | 1.088 |
| #4010 nested: kids | 67,982 | 3.096 | 3.166 |
| shipped elimination steps (production) | 84,488 | 3.848 | |
| shipped initial nodes (production) | 53,584 | 2.440 | |
| bands (= production) | 27,235 | 1.240 | 1.694 |

- Flat pieces / compositions = **5.29 (x1), 5.18 (dev)**: above the seed's 3x kill line before any discovery,
  ordering or word work is charged. Flat pieces / (compositions + hops) = 3.49 / 2.85.
- Piece levels (LF distance to the first thin row = word length): mean 36-148 a block, max 128-1,606; 44% of x1 pieces
  are at level >= 64. A level-synchronous fill by word length has hundreds to 1,606 levels a block.
- The container forest is not a schedule: 73.7% of x1 strips (57.3% dev) sit in one giant strongly connected
  component of the strip dependency graph (largest SCC 2,867 of 3,448 strips on x1-b1). Every cycle passes through a
  straddler (the inside-only subgraph is a forest of depth <= 42). A straddler's pieces need its overlapped domains'
  pieces, which need its own. The seed's "roots first" order exists only at sub-strip granularity.

## 3. Candidates

Scaling to x1: per-strip quantities x 755,021 / 21,957 (34.39); per-step quantities by the ratio to shipped steps on
the same captures x 2,668,970; per-band quantities x 827,858 / 27,235 (30.40). The x1 captures run about 9-13%
heavier per strip than the 233-block average (bands 1.240 against 1.096 a strip), so step and band scaling are used
wherever a count follows steps or bands. Held-out (8 dev captures) is priced per strip beside it.

### C1 `rankcut-flat-level-composition` (the seed as stated): STOP

- Signature `Strips -> Bands` via `FlatCells` (domains cut at the backward psi-orbits of domain boundaries strictly
  inside images; one cell = one LF itinerary to thin; types.md). Replaces arena + eliminate + seal.
- Kill test, pre-registered by the seed: work > ~3x #4010 compositions. **Flat cells / compositions = 5.29 x1, 5.18
  held-out** (162,067 / 30,650 and 168,584 / 32,546), before discovery, order or words are charged. STOP.
- The schedule the seed assumes does not exist at strip granularity: 73.7% of x1 strips (57.3% held-out) lie in one
  strongly connected component of the strip dependency graph; every cycle passes through a straddler.
- Discovery of the cut boundaries is itself 140,110 orbit hops on the x1 captures, 1.66x shipped steps (pruned
  independently by climb a, synth/INV1/bands.md P1). Piece levels reach 1,606 a block.
- PRICED (x1 ms): floor = discovery 4.43-4.82M hops x 1.33 (5.9-6.4) + fills 5.57M x 1.33 (7.4) + order >= 1.0 +
  band emission floor 3.34 (C2's R9) + setup 1.1 + words >= 1 = about 20; ceiling 45.2 - 20 = 25.2 (33.3 stale).
  Realistic = discovery 4.43M x 2.9 (12.8) + bitvector/cell build 7.9 + fills 5.57M x 1.8 (10.0) + ordering 8-11
  + emission 10.1 + words >= 5 + setup 3 = **57-60, saving -15 to -18** (mid; -4 to -7 stale).
- Dominated by C2, which produces the same Bands exactly with 1.92 locate-iterations a strip instead of 7.38 cells
  plus 5.9 discovery hops a strip.

### C2 `fclw2-forest-compressed-lane-walk`: MARGINAL (kept for composition)

**Signature.** `Strips (+ image_order, rle_meta.first, n, ns) -> Bands` (bands, cursors, dictionary, rle_meta as the
seal writes them). Replaces arena 9.819 + eliminate 18.2-24.6 (32.666 stale) + seal 10.766. New types
`ForestState`, `RootLocal`, `KidForest` (types.md).

**Mechanism.**
1. R1, one pass over strips in `from` order: partition-A cells (strip domains and maximal thin runs, 1.757 a strip)
   as 16 B records with thin-rank bases; a rank structure over cell starts (64 B lines: u32 base + 480 bits,
   120 KiB a 900k-row block); `ret_start` on master.
2. R2, per strip: `cell = rank(to_s)`; the image is inside one domain (parent = that strip), in thin rows only, or
   straddling. Images not inside one domain are the **roots** (0.19 a strip x1, 0.24 held-out).
3. R3, `ForestState`, parent-first with an explicit stack (17.8% of strips meet an unfinished parent in L order):
   composed translation to the root's image, `L_s = R_root + disp_s - to_root`, forest word `fw_s` (the chain's
   bytes, root first; 3.60 B mean, 43 B max, materialised).
4. R5, `RootLocal`: the root images concatenated into a local space (30.6% of n x1, 30.0% held-out); kids =
   partition-A cells cut to each root image (0.694 a strip x1, 0.827 held-out), record (local start, end, kind,
   `delta = to_r - R_r + L_k` for a domain kid k, or `dterm` for a thin kid); local rank lines. This is the
   first-return map of LF to the union of root images, as a translation-piece table.
5. R5b, `KidForest`: a domain kid whose whole image lies in one kid t points to t; composed parent-first
   (`D* = delta + D*_t`, `W* = W*_t ++ fw_k`, end kind; a thin end folds `dterm_t` into `D*`). Kid depth mean 2.0-2.8,
   max 22; composed words 3.42 B a strip.
6. R4, J pieces: gaps between consecutive images in `image_order`, split at F-bucket starts and cell ends (rank):
   literal bands (thin) or entries (`x = a + L_j`, word `fw_j`).
7. R6/R7, lane walk: K independent walkers interleaved; an iteration is `i = rank_local(x)`, then the kid record:
   straddling range -> split at kid ends; thin kid -> band (`d = x + dterm`); domain kid -> `x += D*_i`, word
   `W*_i ++ word` (prepend: 5.64 B a jump mean, one 32 B chunk for 99.48% of jumps x1 and 99.80% held-out, a short
   loop for the rest, max 112 B); a thin chain end -> band.
8. R10, a per-entry output index restores k order (lanes finish out of order); R9 emits the bands, inline and LONG
   dictionary entries (dedup by word object as the seal does by handle), cursors and rle_meta, with the seal's
   content.

**Exactness.** PROVED pieces: LF translates every constant-L run (`research/lean-bwt/LeanBwt/BWT.lean:140`
`lf_const_run_translate`); first returns compose through nested sets with concatenated return words
(`LeanBwt/FirstReturn.lean:116` `firstReturn`, `:161` `firstReturn_subset_one`, `:180` `firstReturn_subset_two`); the
container relation is a forest, since a containment cycle s0 -> ... -> s0 would give LF^k(D_s0) = D_s0 (an interval
translated into itself) and keep an orbit off the thin rows, against the single-cycle tour (the `hcyc` hypothesis of
`LeanBwt/Cost.lean:791` and `LeanBwt/NestedRef.lean:238`) whenever m > 0; a kid-forest edge is exact because any
sub-range of a kid follows the kid's own chain while the kid's whole image lies in one kid. Fallback: m = 0 or a
cycle met by R3's stack goes to the shipped path. Exhaustive check: every band row (k, d, word) equals the tour on
**16/16 captures** (`rlc_fclw2.py`; the one-level body `rlc_fclw.py` and its local form `rlc_fclw_local.py` also
16/16); x1 band counts equal production's (27,235).

**Counts** (8 x1 / 8 held-out captures):

| quantity | x1 captures | ratio | held-out | ratio | x1 scaled |
|---|---:|---:|---:|---:|---:|
| shipped steps (replay, = production on x1) | 84,488 | | 110,758 | | 2,668,970 |
| FCLW2 locate-iterations | 45,807 | **0.542 of steps** | 56,147 | **0.507** | 1.447M |
| FCLW2 jumps (incl. first jump of entries) | 48,343 | 0.572 | 60,104 | 0.543 | 1.527M |
| one-level FCLW jumps (no kid forest) | 98,352 | 1.164 | 107,177 | 0.968 | 3.107M |
| walk segments / splits | 12,259 / 2,638 | | 20,735 / 5,017 | | 373k / 80k |
| entries / literal J pieces | 9,512 / 13,939 | | 15,763 / 18,085 | | 289k / 424k |
| cells / roots / kids / domain kids a strip | 1.757 / 0.190 / 0.694 / 0.392 | | 1.889 / 0.240 / 0.827 / 0.408 | | 1.327M / 143k / 524k / 296k |
| walk working set (local rank + kids) KiB mean / max | 65.7 / 88.1 | | 74.7 / 81.4 | | L2 |
| global rank + cells KiB mean / max | 192.6 / 238.0 | | 207.5 / 221.8 | | L2 |
| bytes written: jump words + W* + forest words | 426,694 | **0.45x put bytes** (948,218) | 418,856 | 0.46x (905,840) | |

Random accesses about 6.7M x1 (<= m = 26.57M, L13). No new bands (currency law: no wire_band charge); one rank
line and one kid record per iteration, the currency law's one dependent access a level paid twice.

**Charged cost** (x1 ms; floor / realistic; derivations):

| item | floor | realistic | derivation |
|---|---:|---:|---|
| R1 cells + global rank + d bases (+ ret_start) | 1.33 | 3.5 | 28.0 MB line fill at L2 store rate 0.18 / 0.4; line bases 437k x 0.5 / 1.0; 1.327M cells x 0.7 / 2.0 |
| R2 image classification | 2.0 | 2.6 | 755k x 2 hops x 1.33 / 755k x 3.5 |
| R3 ForestState | 1.4 | 4.1 | 755k x (1.33 + 0.5) / 755k x 4.5 + 0.25 misp x 3.65 a strip |
| R4 J pieces + entry start | 2.3 | 3.5 | 713k x 2.66 + 289k x 1.33 / 713k x 4 + split loops 0.26 + 0.38 |
| R5 RootLocal kids + local rank | 0.75 | 2.3 | 524k x 0.5 + 296k L_k gathers x 1.33 + 0.1 / 524k x 2 + 0.39 + 143k loop exits x 3.65 + 0.3 |
| R5b KidForest | 1.33 | 3.1 | 296k x (2.66 + 1.33 + 0.5) / 296k x 9.5 + 0.25 misp a kid |
| R6 walk iterations | 3.85 | 5.5 | 1.447M x 2 hops x 1.33 / 1.447M x 3.8 (2 hops, ~25 instructions, 32 B prepend) |
| R7 walk control | 1.2 | 3.1 | branch-free refill 373k x 1.5 + splits 80k x 8 / 373k segment-end misp x 3.65 + 80k splits x 22 |
| R8 lane drain at block ends | 0 | 0.3 | at most the longest one-level walk (603 jumps) a block at single-lane L2 latency |
| R9 band emission (seal content) | 3.34 | 10.07 | 828k x 3.0 + 107k LONG x 8 / seal 10.766 - bottom-list chase 816k x 1.33 + 0.4 |
| R10 k-order index | 0.4 | 1.2 | 404k walked bands x 1 + 289k entries x (1 + 0.5 misp x 3.65) |
| R11 ret_start (master only) | 0 | 0.1 | 256 sums in R1's pass; consumed from #3940 on its head |
| **total** | **17.9** | **39.4** | |

- **Ceiling 45.2 - 17.9 = 27.3 ms x1** (35.4 against the stale 53.25).
- **Realistic 42.0 - 39.4 = +2.6 ms x1** (corrected range -0.6 to +5.8; +13.9 against the stale 53.25). Below the
  10.58 bar.
- Where it lands: walk-equivalent R3 + R5 + R5b + R6 + R7 + R8 = 18.4 against eliminate 21.4 mid (+3.0);
  arena-equivalent R1 + R2 + R4 + R11 = 9.7 against 9.819 (+0.1); seal-equivalent R9 + R10 = 11.3 against 10.766
  (-0.5). The static compression is worth about 3 ms; the setup sweeps and the band emission are not reduced.
- One-level FCLW (no R5b; 3.107M iterations): realistic 42.7, saving -0.7. The kid forest is what makes it positive.
- Held-out, per strip: shipped 13.0 + 4.527 steps x 8.0 + 1.694 bands x 13.0 = 71.2 ns; FCLW2 69.3 ns (setup 15.2,
  R3 5.4, R5 3.5, R5b 4.2, walk 8.7, control 7.6, drain 0.4, emission 20.6, index 2.8, first hops 0.9): **+1.9 ns a
  strip, +2.7%** (+1.4 ms x1-equivalent). More bands and segments a strip make held-out worse.
- #3940 head (3e28f5db): FCLW2 reads Strips and `image_order` (unchanged artefacts), draws nothing from Pass 1 or the
  run records, and consumes `ret_start` there instead of producing it (no second producer). If that head's
  construction change (INV1 cites about -44% of construction for program-retained-ranks; not verified here) lowers
  the arena to about 5.5, the realistic saving there is about -1.6 ms.

**Bookkeeping** (state that keeps the result exact, charged on the whole set): ForestState for all 755k strips (R3
4.1), kid records and local rank for all 524k kids (R5 2.3), KidForest for all 296k domain kids (R5b 3.1), per-entry
output index (R10 1.2): **10.7 ms realistic, 3.9 floor**. Every domain root kid is landed at least once on x1
(8,616 of 8,616), so no unused subset is credited. Split continuations copy the accumulated suffix (0.74 B a strip).

**Uncertainty** about +-6 ms on the realistic saving (iteration 2.7-5 ns; emission 8-10.8; compositions 3-6 ns; the
corrected eliminate range). **Plausibility** of clearing the bar natively: 0.06.

**Prior records.** L282/#4010 (nested composition 1.97x, binding MISP): FCLW2 builds no nodes and no hosts and has
one rare data-dependent split (5.8% of iterations), but its compositions and lanes still branch at segment ends.
L4 (step floor r2_E = 1,831,217): FCLW2's typed operations total about 3.02M x1 (755k + 524k + 296k + 1.447M), not
fewer than the shipped steps; the claim is shape (independent, fixed-shape, L2-resident), not count. L192/L224
(CHAIN): selects inside one walker do not lengthen a chain shared by others. L16 (join cost): no intermediate word is
joined. L246 (arena-free <= 2.2): consistent, FCLW2's arena-equivalent saves about 0.1. L13: satisfied.

**Novelty** (new representation + new operation). The fact: strip-image containment in domains is a static forest,
and kid containment in the root-local space is a second static forest; compressing both once (one composition a strip
and a kid) leaves 0.542x x1 / 0.507x held-out dependent iterations against shipped steps and 0.45x the bytes written,
each iteration a rank-located composed jump on the first-return map to the root images in a 66-88 KiB working set.
The 34 known operations do not include a static first-return compression with a rank-located walk.

**Next action.** The remaining uncertainty is per-operation time, so a build-free step cannot change the verdict.
The cheapest step that would raise or kill it is a native prototype of R3-R8 over the captures' Strips (exactness
against `rlc_fclw2.py`), screened by callgrind Ir and Bcm per strip against `induced_out_scratch_flat` on b1, b51,
b379 (b1 shipped: 706 Ir and 4.4 Bcm a strip; this model assumes about 0.35x Ir and 0.66x Bcm). Kill if an iteration
costs over 5.5 ns or R3 + R5 + R5b exceed 9.5 ms x1-equivalent. It clears the bar only if R1-R10 total <= 31.4 ms
x1 (41.6 ns a strip). Kept for composition: its saving is additive with front and output bodies.

### C3 `bsp-nested-composition` (#4010's operations in level-synchronous rounds; recombination): STOP (dominated)

- Executes #4010's nodes, compositions, cuts and entry hops in BSP rounds (an action's round = one more than the
  latest round of what it needs), so actions inside a round are independent and selects do not lengthen a chain.
- Counts (`rlc_bsp.py`): x1 rounds a block [154, 89, 81, 72, 245, 27, 83, 182] (933 over 8, ~117 mean), 51,077
  actions; 590 of 933 rounds hold < 16 actions (3.5% of actions). Held-out rounds [70, 69, 187, 88, 72, 74, 132, 85].
  **87% of compositions wait on an unsolved host** (26,651 of 30,650 x1; 84.3% held-out): 0.917M wait registrations
  x1, or 10.84 polls a composition if re-polled; p90 wait 32 rounds, max 243.
- The data-dependent shapes stay: kid search position >= 2 in 36.8%, cut fan-out >= 3 in 41.5% (L282's MISP).
- PRICED (x1 ms): setup 3.8 + compositions 1.054M x 6.5 (6.9) + flat joins 1.054M x 7 + 59 MB x 0.095 (13.0) +
  waits 0.917M x 4 (3.7) + cuts/kids/parts/straddler finds 3.1 + hops 0.542M x 4.6 (2.5) + emission 10.1 + rounds
  117 x 233 x 50 ns (1.4) = **44.5, saving -2.5** (mid; +8.7 stale). Floor about 10.6, ceiling 34.6.
- Dominated by C2: no hosts, no waits, no rounds, no node build, 0.54x steps. A dependency-free walk on the container
  forest alone (`rlc_forestwalk.py`, 4.48 jumps a strip, 2.1x #4010's operations) and a full-range precompute of root
  kids (`rlc_rootkids.py`, 153,071 jumps against 98,352 walked) are worse; the static kid forest (C2) is the
  memoisation that pays.

## 4. Conclusion

For this target the map's conclusion holds and is now priced at corrected elimination prices. The seed body is
killed by its own pre-registered test (5.29x compositions; 73.7% of strips in one cycle class; discovery 1.66x
steps). The best exact body from the pick, FCLW2, is a new representation: static first-return compression of LF
through the strip container forest and a kid forest, walked by independent lanes. It halves the dependent
iterations against shipped steps (0.542x x1, 0.507x held-out) and writes 0.45x the bytes. But the static setup
(cells, locates and compositions, about 19.1 ms realistic, 9.7 of it arena-like), the walk (8.9) and the seal's
band and dictionary work (11.3) leave **+2.6 ms x1 realistic** (ceiling 27.3) against arena + corrected eliminate +
seal. What the map's conclusion missed here is small. The construction walk can be compressed exactly by about 3 ms
without new visits or bands. The arena-like sweeps (about 9.7 ms) and band emission (about 10-11 ms) are untouched,
and the corrected eliminate (18.2-24.6) shrinks this root's real budget to about 28-35 ms. No body from this pick
clears the 10.58 bar alone.

## 5. Witness and reproduction

All scripts in `synth/C/scripts/`, Python 3 + numpy, on the 16 captures per `../../captures/MANIFEST.json`
(decoder pin `10ffe9de12b6`, shipped source `/home/user/scratch/pic/base/src`); run from that directory.

| command | run time | writes | key output |
|---|---:|---|---|
| `python3 rlc_census.py` | 3.4 s | out/rlc_census.json | bands 27,235 = production (8/8 x1); flat cells 162,067 / compositions 30,650 = 5.29 (dev 5.18); SCC 16,186 of 21,957 strips |
| `python3 rlc_bsp.py` | 0.9 s | out/rlc_bsp.json | rounds x1 [154, 89, 81, 72, 245, 27, 83, 182]; actions 51,077; compositions 30,650, hops 15,770 |
| `python3 rlc_forestwalk.py` | 1.6 s | - | forest-only walk 98,337 jumps x1 (4.479 a strip), dev 107,173 |
| `python3 rlc_fclw.py` | 6.1 s | out/rlc_fclw.json | one-level FCLW exact 16/16; jumps 98,352 x1, 107,177 dev; word bytes 357,527 x1 |
| `python3 rlc_fclw_lanes.py` | 1.4 s | - | not-done 0.178 a strip x1; split copy bytes 0.741 a strip |
| `python3 rlc_rootkids.py` | 1.6 s | - | landings 10.31 a landed kid; full-range precompute 153,071 jumps x1 |
| `python3 rlc_fclw_local.py` | 5.1 s | out/rlc_fclw_local.json | RootLocal exact 16/16; kids 0.694 / 0.827 a strip; working set 65.7 / 88.1 KiB; shipped replay steps 84,488 x1, 110,758 dev |
| `python3 rlc_fclw2.py` | 5.7 s | out/rlc_fclw2.json | FCLW2 exact 16/16; locates 45,807 x1 (0.542 of steps), 56,147 dev (0.507); jumps 48,343 / 60,104; segments 12,259 / 20,735; splits 2,638 / 5,017; W* > 32 B in 0.52% / 0.20% of jumps; kid depth max 22 |

Search effort (separate from charged CPU): about 27 s of script time in total; no native build, no wall time for
any body.
