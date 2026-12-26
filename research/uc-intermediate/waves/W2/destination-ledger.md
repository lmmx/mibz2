# W2 / destination-ledger: what 10 GB/s needs, stage by stage, and when the campaign may call itself closed

Angle: destination feasibility ledger and closure criterion. Build the per-stage floor ledger, the best-case ceiling of
every family as a share of the gap, the combinations that could reach the destination, the conditions that would
have to hold, and a closure criterion with the largest unexamined region. Price the separator-parse inversion (SPI)
composition target under W1's numbers and flag the W2 kernels that measure it.

Role: inventor. Evidence E0 (exact capture counts) and arithmetic on frozen MODEL prices; no kernel was built here and
no timing was taken. **HELD was never read**: every script asserts x1 ord < 117. Scripts and outputs are in
`waves/W2/destination-ledger/` (paths below are relative to it). Units are x1 ms (MODEL s0) unless stated.

## 0. Result

1. **The destination is a lane problem with a fixed floor beside it.** Of 0.5.38's ~303 ms x1, 90.1 ms (first touch
   70.2, CRC + RLE1 + stores 19.94) is byte-proportional output work outside every lane, and the output path as a
   whole already runs at the measured ten-worker sequential-DRAM-write price (121.6 vs 129.9). The destination
   leaves **104.1 ms (single conversion) / 82.8 ms (composed)** for magic, Huffman, the front, the whole lane and
   "other", against 212.9 today (stage-sum basis 109.5 / 88.2 against 218.3).
2. **Lane budget.** With every non-lane family at a disjoint paper ceiling (27.8 ms), the lane (construction plus
   consumption, today 137.1 ms, 9.06 ns a maximal run) may cost at most **56.1 / 41.3 / 34.8 / 17.1 ms** at the four
   corners (gap 108.8 or 130.1, composition c = 1 or 0.88): **3.71 / 2.73 / 2.30 / 1.13 ns a run, all in**. With the
   overlapping paper ceilings (47.9) it is 76.2 / 61.4 / 54.9 / 37.2; with the prior campaign's realistic non-lane
   savings (~4) it is 32.3 / 17.5 / 11.0 / -6.7. (Section 2, `out/ledger.txt` D.)
3. **Only one frame class has a ceiling that fits any corner: the copy-phrase lane (F2).** At a free acquisition its
   ceiling is **92.2 ms (MODEL s3 rule-4 basis) to 108.9 (s1 spelling basis)**, 71-100% of the gap, the largest in
   the atlas, which W1 did not count. Every other frame fails every corner even when free: SPI(',') with a free
   constructor and the checked consumer leaves 84.5 ms of lane (fits nothing); the Open frame with every lane stage at
   its modelled kernel floor leaves 82.7 (fits nothing). (Section 4.)
4. **F2's destination window is below or at its proved floor.** On the frozen rule-4 basis with disjoint non-lane
   ceilings, F2 reaches only corner A, and only if **length + source + resume acquisition costs <= 11.1 ms = 1.91 ns
   a phrase** (z = 5.82 M). R10 proves >= 1.643 resume probes a phrase = **2.19 ns** in its generous model (length
   and source given free). So that corner is closed by a proved bound plus the frozen price of a probe. It opens only
   with hard-floor or overlapping non-lane ceilings (2.54 / 5.37 ns a phrase at corner A, 2.82 at B), or on the s1
   spelling basis (4.78 at A). Once one L2 source probe is charged, only the overlapping-ceiling corner A survives. The only measured source discovery is 276 ns a copy. (Section 4.3.)
5. **New E0 invariants (TRAIN, exact).**
   - **Anchored parse.** If every copy source must start at one of the decoder's own earlier phrase starts (the only
     (row, time) pairs a row-sparse decoder holds), greedy needs only **1.154 z** phrases (3,367,101 vs 2,916,970;
     per block 1.130-1.179). Source discovery reduces to a rank-space predecessor query over held anchors. The copy
     length stays unknown: it is an LCP value the decoder does not hold.
   - **Identifier core.** Literal streaks of >= 33 visits in Open's tour carry **43.76% of Open's visits** (11.63 M
     x1) and are where **53.73% of greedy LZ77 phrases start** (3.19 M x1, 95.0% of them <= 16 B, 3.64 core bytes a
     phrase). Both decoder classes pay one random acquisition per 1-4 bytes there.
   - **Run-head macro scheme.** Cutting the text at run-head times gives r segments whose source is the rank
     predecessor's time. That is **2.617 z** phrases, and **49.96%** of the sources point forward. No single-pass
     decoder can use it, so the toehold scheme is not a cheaper copy parse.
   - **Unit ladder.** n/z median 40.1, z/r 0.382 (0.356-0.405), m/z 4.47, steps/r 0.170, SPI(',') pieces/r 0.100.
6. **SPI composition target.** Under W1's numbers the bar needs a constructor (cells + trie + dictionary) of **<= 51.6
   ms = 1.81 ns a forward cell**, or <= 1.50 on W2's checked consumer. The destination needs a negative constructor at
   every corner except corner A with overlapping non-lane ceilings, which leaves 0.5 ms (0.02 ns a cell, W1). The
   only exception is the owner's reused-output lever, which brings the destination target down to the bar target
   (1.77 / 1.46 ns a cell at corner A). The W2 kernels measure it: the cell kernel at 13.37 ns a cell (idealised
   floor 3.85) and the forest at 9.52 ns an event plus 5.06 a run (zero-mispredict floor 85.7 ms all in). Both are
   inventor-only, with the integrated SPI checker pending. On every reading **SPI is closed as a destination route**
   and, at measured prices, as a bar body.
7. **Closure criterion** (section 7). A family is convincingly closed when a proved or exact-census minimum event
   count, times the cheapest measured exact-kernel price at the right residency, leaves its free-ceiling net under
   the bar, or under its destination requirement with every other family at ceiling. The count must be reproduced on
   HELD by an independent checker, and the scope and reopen condition must be stated. By that test the campaign has
   closed SPI, the Open frame, the induction and grammar families, per-byte traversal and the co-travel families. The
   copy-phrase lane is open only in the narrow, unmeasured window of item 4.
8. **Largest unexamined region.** Copy-phrase decoders whose phrase lengths come from structure rather than walking
   (length acquisition). Every examined design acquires the length by stepping rows (offset recurrence 196.6 M x1
   source steps, the anchor-plus-tail walk 15.1 probes, BWT discovery 276 ns). R10 assumes length and source free.
   No wave has examined a length mechanism, and the anchored parse makes source the cheap part. Second: the four
   owner levers, which move the destination arithmetic more than any in-scope family (section 9).
9. **Bodies: none.** This angle prices no new body. Its frozen forecasts are predictions about HELD counts and about
   the destination verdicts of W2 checks (section 11).

## 1. Inputs and the exact assumptions of the rows touched

Read: `README.md`; `model/MODEL.md` s0-s7 and Corrections; `model/CLOSURES.md`; `waves/W1/RANKING.md` and
`waves/W1/interval-maps.md` (+ `interval-maps/out/spi-x1-train-*.jsonl`, `pricing.txt`); `map/open-route.md` s0;
`model/inputs/` (pic-DECISION, pic-vocab_prices, twm-LEDGER, CAL verdict, lessons, stops); `census/out/base-x1-all.tsv`;
`research/cost-map/results/block-costs.tsv` and `i9-floors.json` (repo master); prior inversion-discovery (ref `ph`,
b82bd6b68d2f): MANIFEST, principal/notes.md P1-P12, rounds R1 visit-lower-bound, R4 construction-lower-bound and
feasibility-envelope, R6 RANKING, R10 resume-acquisition-bound, map/literature.md, census-text `ct.py` and
`results/lz_corpus.*.tsv`; prior paid climb (ref `kd`) route-STOP verify-accounting; the W2 files present at writing
(spi-consumer, spi-cell-kernel, spi-forest-kernel, retained-set-frontier, literal-construction-share,
distinct-residency, cables-multi-offset, overlay-traffic-stack; all inventor-only except spi-consumer, itself an
adversarial check of W1's consumer).

| row / STOP (source) | exact assumption | what this ledger does with it |
|---|---|---|
| route 10 GB/s on 10t_direct (MODEL s6; pic-DECISION s5; kd verify-accounting) | 0.5.35 frame; every examined family stacked at its ceiling gives 103.3-117.8 (77.9-90.5 excluding #3940, now shipped); c = 0.88 measured on par_fused only; the traffic cap is 8.23 GB/s until a cut of >= 0.73 B/B; reopen (a) a visit body >= 75-97 net, (b) a direct c >= 1.05-1.15 with that traffic cut, (c) reused output (owner), (d) page size or SMT first-touch helpers (owner) | re-derived on 0.5.38 with W1/W2 families added; (a)-(d) restated as named prices in section 5; the copy-phrase family is added at its free ceiling (not in the 0.5.35 stack) |
| R4 construction lower bound (`ph` rounds/R4) | model M (right-end elimination as Open does it): >= d_2 = 1,831,217 compositions (Open does 1.4575x); <= 4.47 ms at floors | used as the Open-frame constructor floor (19.18 ms at modelled prices, 28.94 at measured) |
| R4 feasibility envelope | par_fused frame, first touch 41.34 (stale; in situ 70.2): F1 (Open events at floors) IMPOSSIBLE on direct; F2 CONDITIONAL at A <= 0.90 ns a run; F3 grammars contained in F2; F4 per-byte IMPOSSIBLE | redone on 0.5.38 with in-situ first touch: F1 still impossible at every corner (82.7 > 76.2); F2's condition restated per phrase (section 4.3) |
| R1 visit lower bound | A1: inline-only tours V >= n/16 = 0.493 m (Lean); A2: V - D + Lambda >= z_A; C1/C2: copy decoders >= z_A acquisitions; D1: n bytes + CRC | consumer floors (section 3) |
| R10 resume acquisition (RS-mem) | resume procedure gets n, p, C[], the decoded prefix, **the phrase (s, t, l) with its exact length**, and the rows at phrase starts, all free; proves >= 1.643 probes a resume (2.19 ns at 1.33); affordable 3.4-8.3 probes at the bar; constructive forms >= 15.1 probes | the 2.19 ns is a floor on resume only; length and source are extra (section 4.3) |
| P11.2 LZ77 consumer (principal notes; MODEL Correction) | K = 22.6-24.5 VM cycles a record, 42.0-47.3 ms x1 at z = 5,824,154, including mibz2-style RLE1 + CRC (~0.068-0.076 ns/B); VM evidence, so it may only reject | F2 consumer = K minus today's RLE1 + CRC (16.38): delta 25.6-30.9 |
| copy list from BWT (MODEL s5) | 276 ns a copy discovery floor vs 33 needed | measured acquisition for F2 |
| P9.3 / P11.1 / P10.2 (principal notes) | AVX2 gather 2.70-2.85 ns a lookup, gather-free K-T16 1.99-2.08, serial walk ~6 ns a step + 15-20 a band start (VM) | interval-walk and lookup prices are kept at or above K-T16 (section 3) |
| SPI rows (CLOSURES W1; W2 spi-*) | cell-processing constructors >= max(r, N_frag) events (I2); forward 1.838 r = 28.58 M x1 cells; W1 consumer 31.50, free ceiling +61.4; W2 checked consumer 23.57, ceiling +52.62 [41.10, 74.14] on rule-4 spelling | SPI composition target (section 6) |
| W1 X subset of R / composition variant; W2 RSF | >= 0.942 fragments a thin run; RSF frontier c*_allin 1.867 ns at best | closes SPI-family hybrids for the destination (section 4) |
| W1 LZ77 resume by offset recurrence | 196.6 M x1 in-line source steps; premise 20.3-65.0 ms > 14.1 | measured length/resume path for F2 (closed) |
| literal contraction / alphabet-DAG / W1 pair bodies | 1.5-1.9 net; fused finality certificate 0.08-0.19 ns per m-row; post-pass >= 1.6 ns a candidate | the Open frame's visit cut needed at the destination (section 4.2) is inside this closed family |
| output residency (evict, NT stores) | credits unpriced, cache model failed out of sample | output path held at its measured price |
| traffic rule (MODEL s4) | credit only if new WS + 0.88 MiB <= 2 MiB; fault coupling +65-158 cycles a fault per GB/s, UNKNOWN transfer, never counted | traffic and coupling ledger (section 8) |

## 2. Destination arithmetic

`python3 ledger.py` section A.

- Gap: 41.89 ms wall = **108.8 ms x1** at 0.385 (single stage) to **130.1** at 0.322 (composed). A stack of two or more
  bodies also takes MODEL s3.3's c = 0.88, so the priced saving needed is 108.8 to 147.8. The four corners used
  throughout are: **A** 108.8 (c = 1); **B** 108.8/0.88 = 123.6; **C** 130.1 (c = 1); **D** 130.1/0.88 = 147.8. A
  is the most generous reading of MODEL, D the frozen reading for a composed stack.
- 0.5.38 stage table (MODEL s1; the rows sum to 308.4 at their midpoints, 5.4 over the stated ~303 total; both bases
  are carried): lane pool **137.12 [130.92, 143.32]** = queue 10 + arena 9.8 + eliminate 21.4 + seal 10.8 + wiring
  20.42 + tape 4 + chase 29.2 + spelling per-event 31.5. Non-lane 171.3 = magic 3.6 + Huffman 38.55 + front non-queue
  32 + first touch 70.2 + CRC/RLE1/stores 19.94 + other 7.
- **T_dest** = 303 - gap = 194.2 (A) / 172.9 (C); stage-sum basis 199.6 / 178.3. Minus the byte-proportional output
  work (90.14), **104.1 / 82.8** remain for magic + Huffman + front + lane + other, which cost **212.9** today (51-61%
  cut needed of everything that is not output).
- Lane residual budget R = pool - (need - non-lane saving), in ms and ns a maximal run (r = 15,141,602):

| non-lane saving assumed | A | B | C | D |
|---|---:|---:|---:|---:|
| realistic, 4.0 (prior STOP realistic: FJ1 0.7, MTF 1.88, Huffman 0-2.9, others 0) | 32.3 (2.13) | 17.5 (1.15) | 11.0 (0.73) | -6.7 |
| disjoint ceilings, 27.8 (front 7.8 at hard floors, Huffman 9.0, magic 3.6, CRC 4.9, scheduling 2.5) | 56.1 (3.71) | 41.3 (2.73) | 34.8 (2.30) | 17.1 (1.13) |
| hard floors, 31.5 (every non-lane, non-output stage at its section-3 modelled floor) | 59.8 (3.95) | 45.0 (2.97) | 38.5 (2.54) | 20.8 (1.37) |
| generous, 47.9 (overlapping paper ceilings: Huffman 9.0 + magic 3.6 + MTF 8.53 + FJ1 11.1 + format 8.28 + scheduling 2.5 + CRC 4.9) | 76.2 (5.03) | 61.4 (4.05) | 54.9 (3.63) | 37.2 (2.46) |

Today's lane is 9.06 ns a run (5.16 ns a visit). The front's MTF and Pass 1 cost 1.88 + 1.87 ns a run today and
0.91 + 0.81 at their hard issue floors. So at corners B-D the whole lane must cost about as much as one more
front-style pass over the runs. Every exact lane examined in either campaign makes at least one data-dependent
L2-or-worse access per run or per cell, at 1.33-4.45 ns each before any other work. Examples: SPI 1.03-1.76
L2-missing reads a run (W2 cell kernel), K-T16 lookups, F2 probes.

## 3. Ledger part 1: per-stage floors

`ledger.py` section B; counts all-233 x1. Classes: **proved** (a theorem on a stated model), **measured** (E1/E3 kernel
or i9 run), **modelled** (llvm-mca / projector issue floors from `i9-floors.json`, par_fused 0.5.35 basis, not achieved by
any built kernel), **VM** (E2, may only reject).

| stage | today | floor | class | basis |
|---|---:|---:|---|---|
| magic scan | 3.6 | 0 | modelled | DRAM-bound; fusable in principle; paper ceiling 3.60 |
| scan + Huffman | 37.9-39.2 | 17.86 (plausible 23.16) | modelled | hard chain 3.49 cyc/sym (4.525 plausible) x 24.98 M syms |
| front non-queue (MTF/RLE2 + Pass 1, after #3940) | 28-36 | 28.16 (plausible 39.87) | modelled | MTF p5 4.45 cyc/run + Pass 1 thin 3.97 cyc/run x 16.33 M runs. **The front already sits at the sum of its separate hard floors**; FJ1's 11.1 checked ceiling was measured in the 0.5.35 frame, before #3940 took 24.4-27.1 of the same stage |
| queue pushes | 8-12 | 0 under a copy lane; unmeasured otherwise | - | not separately measured (MODEL s1) |
| constructor, Open frame | 42.0 | 19.18 modelled / 28.94 measured | proved count x price | R4: d_2 1,831,217 x 5.327 (6.8 measured) + strips 755,021 x 7.785 (11.54) + maximal bands 598,260 x 5.921 (13.0) |
| constructor, any cell-processing frame | - | 13.02 | proved count (I2, W2 N1) x measured | >= r events x 0.86 ns (thin run in a vector pass, the cheapest measured per-run operation); measured random-event kernels: 9.52 ns an event (forest) -> 272, 13.37 a cell -> 382 |
| consumer, inline-only tours | 85.12 | 25.64 | proved count x model price | R1 A1 V >= n/16 = 13.11 M x 1.956 ns (removed-visit value with wiring kept) |
| consumer, Open frame | 85.12 | 55.55 | modelled | wiring 0.215 + chase 0.933 + spelling 4.05 cyc a row + tape 3 |
| consumer, copy decoders | - | 42.0-47.3 (delta 25.6-30.9) | VM | P11.2 K, includes RLE1 + CRC |
| resume, copy decoders | - | 12.73 | proved count x model price | R10 >= 1.643 probes x z x 1.33 ns |
| first touch | 70.2 | 70.2 | measured (E3) | 218,452 faults (x4) x 5,308 cycles; owner levers only |
| CRC | 12.75 | 9.40 | modelled | p5 settle-crc 14 cyc / 64 B |
| RLE1 + stores | 7.19 | 7.19 | measured | byte-proportional |
| output path (first touch + spelling + CRC + RLE1 + stores) | 121.6 | 129.9 equivalent | measured (E3) | 209.7 MB x 0.6196 ns/B: the path is already at the ten-worker sequential DRAM write price (MODEL s3.4) |

Interval-walk and lookup prices: no entry above prices a random lookup below K-T16's measured 1.99-2.08 ns (VM). The
lane floors use the MODEL's 1.10 (chase hop, derived, not measured), 1.33 (L2 gather with MLP) and 4.45 (L3,
MLP-inclusive), and the modelled par_fused chase floor 0.933 ns a row. These are interval-free hops over wired links,
not interval walks. Changing the operation from a walk to a wired hop is what allows them.

Sum of floors for the shipped algorithm. Every lane and front stage at its modelled floor, plus the fixed output work:
magic 0 + 17.86 + 28.16 + 8 (queue) + 19.18 + 55.55 + 70.2 + 9.40 + 7.19 + 7 = **222.5 ms x1**, against T_dest 194.2
/ 172.9. **The shipped algorithm at every modelled floor misses the destination by 28-50 ms x1.** This is R4's F1
IMPOSSIBILITY, restated on 0.5.38 with in-situ first touch.

## 4. Ledger part 2: family ceilings and combinations

### 4.1 Every family's best-case ceiling as a share of the gap

Free ceiling = removed cost with the constructor and consumer delta free, or the family ceiling its file states. Share
is of 108.8-130.1. Destination relevance needs >= 25% (MODEL s0).

| family (source; status) | ceiling | share | relevant |
|---|---:|---|---|
| **F2 copy-phrase lane, free acquisition, s1 spelling basis** (this file; P11.2 K) | 108.9 | 83.7-100.1% | yes |
| F2, free acquisition, MODEL rule-4 basis (spelling keeps its 16.70 byte remainder) | 92.2 | 70.9-84.7% | yes |
| F2 at R10's proved resume floor, rule-4 | 79.4 | 61.0-73.0% | yes |
| SPI(',') consumer, free constructor (W1, unchecked) | 61.4 | 47.2-56.4% | yes |
| SPI(',') consumer, free constructor (W2 spi-consumer, checked; rule-4) | 52.62 [41.10, 74.14] | 40.4-48.4% | yes |
| Open frame, every lane stage at modelled floor (this file) | 54.4 | 41.8-50.0% | yes |
| remove every literal visit (W1 bound, not an intermediate) | 47.3 | 36.4-43.5% | yes |
| visit-removal oracle (prior, free; 38.1 net) | 42.9 | 33.0-39.4% | yes |
| co-travel cables (W1 family; W2 multi-offset best 5.72, STOP) | 30.7 | 23.6-28.2% | at A only |
| band-edge doubling (W1, checked STOP) | 26.07 | 20.0-24.0% | no |
| band splice cap 256 (W1) | 22.8 | 17.5-21.0% | no |
| QC-B tape over arena (W1) / A-qc chase | 18.8 / 18.3 | 14.1-17.3% | no |
| walk-parity sweep (W1, checked) | 17.25 | 13.3-15.9% | no |
| literal B2 (W1, checked) / b3-nat | 14.0 / 12.19 | 9.4-12.9% | no |
| phase-partitioned chase (W1) | 11.4 | 8.8-10.5% | no |
| literal-construction share (W2 CEIL) / alternation templates (W1) | 6.71 / 6.66 | 5.1-6.2% | no |
| retained-set width oracle (W1) | 2.22 | 1.7-2.0% | no |
| front joint (FJ1, 0.5.35 frame) / at hard floors | 11.1 / 3.84 | 3.0-10.2% | no |
| Huffman paper / at hard chain floor | 9.0 / 20.69 | 6.9-19.0% | no |
| format invariants / magic / CRC / scheduling | 8.28 / 3.6 / 4.9 / 2.5 | 1.9-7.6% | no |
| first touch: 16-64 KiB folios (owner, priced 27.9-47.9) | 37.9 | 29.1-34.8% | yes (owner) |
| first touch: SMT helpers (owner, priced 42.0-53.5) | 47.75 | 36.7-43.9% | yes (owner) |
| reused output (owner) | 70.2 | 54.0-64.5% | yes (owner) |

Families listed earlier in MODEL s6 with STOPs and no ceiling of their own (induction grammars, per-byte traversal,
link decoders, cross-block reuse) contribute 0. Lane families are **alternatives, not addends**: one inversion frame
is chosen, and everything after it in the table is a sub-element of one frame.

### 4.2 Lane frames against the corner budgets

`ledger.py` section E: residual lane cost (construction plus consumption), with the corners it fits. Letters: corner
A-D; suffix r/d/h/g = realistic, disjoint, hard-floor or generous non-lane saving.

| frame | residual lane, central [lo, hi] | fits |
|---|---:|---|
| Open today | 137.1 [130.9, 143.3] | none |
| Open frame, every lane stage at modelled floor | 82.7 | **none** (generous A needs 76.2) |
| Open-frame constructor floor + R1 minimum visits (n/16) at floor consumer price | 54.6 | Ad, Ah, Ag, Bg, Cg |
| SPI(','), free constructor, checked consumer | 84.5 [63.0, 96.0] | **none** |
| SPI(','), free constructor, W1 consumer | 75.7 | Ag only |
| SPI(','), forest zero-mispredict floor 85.7 all in, checked consumer | 136.0 | none |
| F2 greedy, free acquisition (s1 basis) | 28.3 [25.6, 30.9] | A, B, C at d/h/g; D at g; A at r |
| F2 + R10 resume floor (s1) | 41.0 | Ad, Bd, Ah, Bh, Ag, Bg, Cg |
| F2 anchored parse + R10 + one L2 source probe, free length (s1) | 58.8 | Ag, Bg, Ah |
| F2 greedy, free acquisition, **rule-4** | 45.0 | Ad, Ah, Ag, Bg, Cg |
| F2 + R10, rule-4 | 57.7 | Ag, Bg, Ah |
| F2 anchored + R10 + one probe, free length, rule-4 | 75.5 | Ag only |
| F2 with measured source discovery (276 ns a copy) | 1,633 | none |

Open-like frames (`ledger.py` E2): with the constructor at its R4 floor (19.18 + queue 8) and visits at the floor
consumer price 2.091 ns, the corners allow **V <= 0.521 m (Ad), 0.587 m (Ah), 0.883 m (Ag), 0.254 m (Bd), 0.616 m
(Bg)**. The R1 inline floor is 0.493 m. Literal visits are 0.820 m of Open's tour, and the identifier core alone
(section 10.2) is 0.438 m. Even the generous corner A needs the Open frame at every modelled floor at once, plus a
12% visit cut at zero construction cost. That cut lies inside the closed literal-contraction family.

### 4.3 The copy-phrase lane's per-phrase window

`ledger.py` section F: the most that length + source + resume acquisition may cost, at central K (44.65 ms; delta
28.27):

| non-lane | A | B | C | D |
|---|---|---|---|---|
| disjoint, s1 / rule-4 | 4.78 / **1.91** ns | 2.23 / -0.63 | 1.13 / - | - |
| hard floors, s1 / rule-4 | 5.41 / 2.54 | 2.86 / 0.00 | 1.76 / - | - |
| generous, s1 / rule-4 | 8.23 / 5.37 | 5.69 / 2.82 | 4.58 / 1.71 | 1.53 / - |
| realistic, s1 / rule-4 | 0.69 / - | - | - | - |

The anchored parse (1.154 z) lowers each entry by about 1.2-2.1 ns, because it carries more records. Floors, in a
model that gives length and source free:
- R10 resume: 2.19 ns.
- With one L2 source probe: 3.52.
- With two (a held-anchor bit vector, then a time table): 4.85.

The only measured source discovery is 276 ns. **On the frozen rule-4 basis, every corner except Ah, Ag and Bg is closed
by R10 alone.** Ah and Bg leave 0.35 and 0.63 ns above R10 for source and length together. That is less than one L2
source probe, so they close once that probe is charged. Only Ag (5.37) leaves room: 1.85 ns for length after R10 and
one probe. On the s1 basis, Ad (4.78), Ah (5.41), Ag (8.23), Bg (5.69) and Cg (4.58) leave 1.1-4.7 ns after R10 and
one probe. At the bar alone, F2 has 82.3 ms (rule-4) = 14.1 ns a phrase; that is the formally open R10 window
(MODEL s6 F2 row).

### 4.4 Combinations (with c and traffic)

`ledger.py` section H enumerates frame x non-lane x owner lever. Corners B and D apply c = 0.88 to the whole sum. In
scope (no owner lever):
- **No combination reaches corner D.** The one exception is F2 at a free acquisition on the s1 basis with every
  overlapping non-lane ceiling.
- On rule-4, F2 free + disjoint/hard non-lane reaches A only (119.9 / 123.6 vs 108.8). F2 at R10 + hard floors
  reaches A (110.9). F2 + generous reaches A-C (free) or A-B (R10).
- SPI (free, checked) and the Open frame at floors reach no corner with any non-lane assumption: 100.5 and 102.3 at
  best, against 108.8.
- The best measured or inventor-priced lane body of either wave, 5.72 at its tau = 0 corner, reaches nothing.

With the owner's reused output (70.2), every lane frame of 4.2 reaches at least A-B and most reach A-D. Even no lane
change, with generous non-lane, reaches A (118.1). Page-size or SMT levers (37.9 / 47.75) reach all four corners only
with an F2-class lane, or with SMT helpers plus overlapping non-lane ceilings. With SPI free or the Open frame at
floors they reach A-B (disjoint) or A-C (hard or generous), and with no lane change nothing. The prior STOP's reopen (d) said neither lever reopens 10 GB/s alone. This ledger agrees.

Traffic is a separate condition, <= 3.39 B/B (2.88 at 85% of peak). Section 8 covers it. In outline: the layout-only
W2 stack reaches 3.354 or 3.147 with QueueTape (unchecked), so traffic is not the binding constraint for Open-frame
combinations. The SPI layouts exceed 2 MiB a worker. F2's working set is unmeasured.

## 5. Ledger part 3: what would have to be true

Each condition is a named price or count, with its status. **Untested** means no wave has measured it at i9 geometry.

| # | condition (for an in-scope destination) | needed | best evidence | status |
|---|---|---|---|---|
| T1 | an F2-class lane: phrase length, source and resume acquired | <= 1.91-5.37 ns a phrase (rule-4, corner A, disjoint to generous); <= 4.78-8.23 (s1) | proved resume floor 2.19 (R10, length/source free); measured discovery 276; offset recurrence 196.6 M steps; anchor-plus-tail walk >= 15.1 probes | **untested below 15 probes**; no length mechanism examined |
| T2 | the copy consumer at i9 | K <= 42.0-47.3 ms (7.2-8.1 ns a record) and its byte part hidden under the DRAM write | P11.2 VM K; MODEL rule 4 keeps 16.70 of spelling | VM-measured only (may reject, cannot admit) |
| T3 | every non-lane family at its paper ceiling simultaneously | 27.8-47.9 ms | realistic 2.6-5.5; FJ1 realistic 0.7; Huffman 0-2.9; magic/CRC/scheduling 0 | **refuted as realistic**; paper ceilings unbuilt |
| T4 | composition on 10t_direct | c >= 1.0 for corner A/C; prior reopen (b) 1.05-1.15 | 0.88 robust pairwise; 0.712 median for stacks of 4-9 | measured contrary on par_fused; **untested on direct** |
| T5 | the visit value | 2.17 ns a removed visit (1.956 with wiring kept) | PMU readback ~14.8 ms of visit work, not 31.5: pool may be 114-127 | modelled; the lane pool's spelling share is disputed |
| T6 | chase hop price | 1.10 ns | derived from par_fused 0.98 x 1.12, not measured on direct | modelled |
| T7 | traffic <= 3.39 (2.88) B/B, with credit under the frozen rule | -0.73 to -1.24 B/B | W2 overlay stack 3.354 / 3.147 (QueueTape, O4); QC-B 3.294 | priced by replay, **untested on hardware** |
| T8 | fault-traffic coupling at the destination | <= 0 extra first-touch time, or B <= 2.55-2.73 B/B | +65-158 cycles a fault per GB/s (micro) | UNKNOWN transfer; +4.7-14.9 ms x1 at 3.39 B/B if it transfers (section 8) |
| T9 | the Open frame instead of F2 | every lane stage at its modelled floor, plus V <= 0.52-0.88 m at zero construction | measured stage prices 1.3-2.2x the floors; literal-contraction family closed | untested at floors; visit cut closed |
| T10 | SPI instead of F2 | constructor <= 0 (any corner except Ag W1 0.5 ms) | measured 13.37 ns a cell; floor 3.85; forest 85.7 all-in floor | **closed** (W2, inventor-only, check pending) |

Untested items that could move the verdict, in order of leverage: T1 (length acquisition), T4 (c on direct), T5
(visit value), T8 (coupling). T1 is the only in-scope one with a destination-sized lever.

## 6. SPI composition target under W1's numbers, and the W2 kernels measuring it

`ledger.py` section G. The SPI(',') lane removes 127.12 (W1) or 110.42 (W2 checked, rule-4) of the lane pool and costs
a consumer of 31.50 (W1) / 23.57 (checked) plus fixed constructor terms of 34.2 (index 8.6 + sort 5.44 + piece seal
20.19). The free-constructor ceiling is 61.4 (W1) / 52.62 (checked).

- **Bar target.** Cells + trie + dictionary <= 61.4 - 9.80 = **51.6 ms = 1.81 ns a forward cell** (28.58 M x1), W1.
  On the checked consumer it is 42.8 = **1.50 ns a cell**. All in, including the fixed terms, the budget is 85.8
  (W1) or 77.05 (checked).
- **Destination target.** The lane saving needed is 60.9 (Ag) to 143.8 (Dr). The constructor room is **0.5 ms (0.02
  ns a cell) at Ag under W1** and negative at every other corner and assumption. On the checked consumer it is
  negative everywhere. With the owner's reused output it is 50.6 ms = 1.77 ns a cell (Ad, W1) / 41.8 = 1.46
  (checked): the destination target collapses to the bar target. At Dd with reused output it is 0.41 / 0.10 ns a
  cell.
- **W2 kernels measuring it** (inventor-only; the integrated SPI checker `spi--check` was pending when this was
  written):
  - spi-cell-kernel, K-iii: **13.37 ns a cell** (615.8 ms); idealised floor 3.85 [2.51, 7.63]; issue floor ~40
    instructions a cell; 1.03-1.76 L2-missing reads a run against Open's 0.59.
  - spi-forest-kernel: merge 5.06 ns a run plus dfs 9.52 ns an event, giving **355.0 ms**. Its zero-mispredict
    floor is **85.7 ms all in**, which equals W1's whole 85.8 budget and exceeds the checked 77.05.
  - retained-set-frontier: no set reaches c* >= 2.0 ns; the optimum is 1.867.
  - spi-consumer: the composition variant (Psi_X induced from Open's Psi_R) is a STOP.

  Against the all-in bar budget of 77.05 ms (checked), the measured constructors are 4.6x (forest, 355.0) and 8.0x
  (cell kernel, 615.8). The idealised floors are 1.1x (forest, 85.7) and 2.4x (cell floor, 181.7). The destination
  target is unreachable even at zero.

## 7. Ledger part 4a: closure criterion

A family F is **closed for this campaign** when all of the following hold.

1. **Count.** Its minimum event count E_F is either proved on a stated model (R1, R4, R10, I2/N1), or exact on the
   TRAIN captures and reproduced on HELD within the frozen tolerance by an independent checker. The count must cover
   the family's constructor first, and its consumer.
2. **Price.** Each event is priced at the cheapest **measured** exact-kernel price at the residency the family's own
   working set implies: an E1 Cachegrind run at i9 geometry, or an E3 i9 measurement. An issue-port or llvm-mca
   floor counts as an upper bound on the family's value, never as its price. The price never goes below K-T16 for an
   interval walk or select, below 1.33 ns for a random L2 gather, or below the MODEL s2 rows for anything else,
   unless the operation is changed and the change is stated.
3. **Verdict.** With that count and price, either
   - the family's net is below 9.80 (bar closure); or
   - its lane saving is below what section 2 requires at corner A, with every other family at its **overlapping**
     paper ceiling (destination closure, the most generous reading).
   Both are stated as central and [lo, hi].
4. **Scope and reopen.** The file states the regime (x1, distinct), the classes examined, and a reopen condition naming
   an operation outside the model, or a measured price, that would change the verdict.

A closure is **convincing** when 1-4 hold and the free-ceiling net is also below the bar or destination line. Then
no price or count improvement inside the family can matter. A closure that rests on a modelled price, a VM timing or
an unchecked count is **provisional**.

**The campaign is closed** when every frame class has a convincing or provisional closure and the section 4.4
combination matrix, recomputed with the closed families at their measured floors, has no in-scope row reaching corner
A. The frame classes are:
- Open-type retained rows;
- separator words (SPI);
- interval pieces / move structures;
- copy phrases (F2);
- grammars (contained in F2, R4 F3);
- per-byte traversal.

What remains is then owner-only, and the right output is a `needs_louis` record. This file does not write shared state.

Status by that criterion (this ledger's reading):

| frame class | closure | type | what keeps it from convincing |
|---|---|---|---|
| per-byte traversal | n hops x >= 1.3 ns | convincing (MODEL s6) | - |
| Open-type rows | constructor at R4 floor + consumer at modelled floors misses every corner (82.7 > 76.2); visit cut needed is in the closed literal family | provisional | floors modelled; T4/T5 |
| separator words (SPI) | free ceiling misses every destination corner; measured constructors 4.6-8.0x the all-in bar budget, idealised floors 1.1-2.4x | convincing as destination, provisional as bar (check pending) | spi--check, HELD |
| interval pieces / move (P8, P10, K-T16) | native 1.35-1.8x Open; 1.99-2.08 ns a lookup | convincing at the bar (prior) | - |
| grammars / induction | F2-contained; per-band construction | convincing (prior) | - |
| **copy phrases (F2)** | free ceiling fits A-C; R10 closes rule-4 corners except Ah, Ag, Bg (and one source probe closes Ah, Bg); nothing measured under 15 probes a resume | **open** in the window of section 4.3 | T1 length acquisition unexamined |

## 8. Traffic and the fault-traffic coupling

- The destination needs <= 3.39 B/B at 100% of the 33.9 GB/s peak, or 2.88 at 85%. 0.5.35 measured 4.121 at 75%. The
  floor is 1.407.
- In the Open frame, layout alone gets close. A2 + O1-O3 reaches 3.609. With QueueTape it reaches 3.354, which puts
  the cap at 83.0 ms wall against the destination's 83.88. With O4 as well it reaches 3.147. All of these are W2
  inventor-only, priced by replay under the frozen rule.
- SPI's working set (2.2-2.5 MiB, W1) violates the credit condition.
- F2's working set is unmeasured. A rough lane estimate is 0.75-1.0 MiB a block: run table ~510 KiB, phrase records
  ~230-345 KiB, anchor bit vector ~110 KiB. That would fit the frozen rule's 1,147 KiB, and the removed Open
  structures' cliff misses would then be credited in full. Untested.
- **Coupling (UNKNOWN transfer, never counted toward the bar).** At the destination the DRAM rate is 10 GB/s x B. At
  3.39 B/B that is 33.9 GB/s, +6.4 to +8.45 GB/s over today's 25.45-27.5. At +65-158 cycles a fault per GB/s, over
  54,613 x1 faults, that is **+4.7 to +14.9 ms x1 of first-touch time**. At 2.88 B/B it is +0.9 to +5.9. A
  coupling-neutral destination needs B <= 2.55-2.73 B/B (`ledger.py` section I). **A traffic body that only meets
  the cap may give back part of the CPU the destination needs.** This is a destination risk no earlier ledger
  stated.

## 9. Owner levers (recommendation for a `needs_louis` record; not written here)

- Reused output removes 70.2 ms x1. With it, every lane frame of 4.2 reaches at least A-B and most reach A-D,
  including SPI with a free constructor and the Open frame at floors.
- 16-64 KiB output folios (priced 27.9-47.9) or SMT first-touch helpers (42.0-53.5) need a lane change too. Without
  one they reach no corner. With SPI free or the Open frame at floors they reach A-C at best, and they reach all four
  corners with an F2-class lane.
- In-scope work alone reaches corner A only through T1, and corner D through nothing.

The owner decision is whether the destination's "fresh contiguous output" contract may change (output reuse, page
size, SMT helpers). It is the largest single term in the ledger. A principal may want to record it.

## 10. New invariants (E0, TRAIN x1 ord < 117, exact)

### 10.1 Unit ladder (`units.py` -> `out/units-train.tsv`, `.txt`, `.json`)

The script joins census, block-costs (stream index mapped to ord through the manifest), the prior LZ census (TRAIN rows
only, `prior/lz_corpus_train.tsv`, sha256 ec760ae4...) and W1's SPI jsonl, asserting n, r and m agree on every block.

| TRAIN | total | per block | per m / per r |
|---|---:|---:|---:|
| n | 105,298,817 | 899,990 | 8.074 / 13.795 |
| r | 7,632,909 | 65,239 | 0.585 / 1 |
| m | 13,042,101 | 111,471 | 1 / 1.709 |
| steps | 1,299,259 | 11,105 | 0.0996 / 0.170 |
| sealed bands | 398,488 | 3,406 | 0.0306 / 0.0522 |
| z (greedy LZ77) | 2,916,970 | 24,931 | 0.2237 / 0.3822 |
| SPI(',') V / pieces | 3,551,230 / 762,352 | 30,352 / 6,516 | 0.272 / 0.100 r |

Per block: z/r is 0.356 / 0.384 / 0.405 (min / median / max); m/z 3.37-5.63; n/z 18.3-48.0. The x1 scale (m ratio) is
2.03706.

### 10.2 Identifier core (`streaks.py` -> `out/streaks-train.jsonl`)

Literal streaks are maximal runs of 1-byte return words in Open's tour, where R = LIMIT 16 + p. Visits in streaks of
length 1 / 2-4 / 5-16 / 17-32 / 33-64 / > 64 number 310,465 / 1,047,756 / 2,564,512 / 1,062,584 / 5,691,150 / 16,136.

- **Streaks >= 33** (random identifiers): 5,707,286 visits = **0.4376 m** (11.63 M x1; per block 0.339-0.613).
  Greedy LZ77 phrases starting there: 1,567,369 = **0.5373 z** (3.19 M x1; per block 0.454-0.647). 95.0% of those
  phrases are <= 16 B, and there are 3.64 core bytes a phrase.
- **Streaks >= 17**: 0.5191 m and 0.5883 z.

So the core costs a stepping decoder one visit a byte (P6's identifier floor), and a copy decoder one acquisition per
3.6 bytes. At floors, stepping the core is 11.63 M x 2.09 = 24.3 ms. Copying it is 3.19 M x (7.65 K + >= 3.52
acquisition) = 35.6 ms. The core favours stepping, the rest favours copying (2.69-2.75 M x1 non-core phrases of ~61 B).

### 10.3 Anchored parse (`anchored.py` -> `out/anchored-train.jsonl`)

This is the greedy parse whose sources must start at the parse's own earlier phrase starts. The longest anchored match
is at the rank-nearest anchor on either side (range-min of LCP), so the greedy step is exact.

- z_anchor = 3,367,101 against z = 2,916,970: ratio **1.1543**, per block 1.1303 / 1.1536 / 1.1787.
- Literals 10,274 (the same); phrases >= 64 B: 295,587 against 291,563.

Consequence: a row-sparse copy decoder never needs a source row it did not itself resume at. The price is 15% more
records, and the source step becomes a predecessor query over ~28,800 held ranks a block. The query is the cheap
part. The length l = LCP(x, anchor) is not held, and R10 assumed it free.

### 10.4 Run-head macro scheme (`runhead_scheme.py` -> `out/runhead-train.jsonl`)

The text is cut at the times of run-head rows. Within a cut, Phi and PLCP shift by one per byte (the toehold lemma).

- Segments: 7,632,792 = r - 117 = **2.617 z**.
- 99.87% of segments are fully covered by their PLCP. The rest are the 10,274 fresh letters.
- **49.96% of sources point forward** (per block 0.473-0.536), carrying 39.2% of the bytes.

So the scheme in which source and length are both functions of text position needs r phrases and dependency
ordering. It is not a cheaper single-pass parse than LZ77, and its r SA/PLCP samples are not free.

### 10.5 Resume and source rows of the greedy parse (`lz_repro.py` -> `out/lz_repro-train.jsonl`)

- The prior census reproduces exactly: z matches on 117/117 blocks.
- Resume rows (next phrase starts): 57.21% sit in width-1 L runs; 85.13% are Open-retained (per block 0.788-0.916).
- The source text position is itself an earlier phrase start for **37.29%** of copies (per block 0.328-0.405). The
  greedy parse mostly copies from positions a row-sparse decoder never held, which the anchored parse (10.3) repairs
  for +15% phrases.

### 10.6 The per-run law

The corner budgets in section 2 are 1.1-5.0 ns a maximal run for construction plus consumption together. Every exact
lane built or priced by either campaign spends at least one data-dependent L2-or-worse access per run or cell:
- Open: 0.59 L2-missing events a run (MODEL s6), plus 1.75 visits a run;
- SPI: 1.03-1.76 L2-missing reads a run;
- forest: 0.43 L2 misses an event at 1.838 events a run;
- F2: at least 0.38 resumes a run at >= 1.643 probes each.

The destination (corners B-D, any non-lane assumption short of generous) needs a lane at or under **one such access
per run, all in**. That is about the price of the front's own MTF + Pass 1 pass (1.72 ns at their hard floors).

## 11. FROZEN forecasts

Frozen 2026-12-26 on TRAIN, before any HELD block was read. A checker may read HELD (x1 ord >= 117) after reproducing
the TRAIN numbers.

- **H1 (counts, x1 HELD pooled; per-block range in brackets).**
  - z/r 0.382 +- 0.012 [0.34, 0.42].
  - z_anchor / z 1.154 +- 0.02 [1.11, 1.20].
  - Identifier-core visit share (streaks >= 33) 0.44 +- 0.05; phrase share 0.54 +- 0.05.
  - Run-head scheme forward share 0.500 +- 0.015 [0.46, 0.55]; segments / z 2.62 +- 0.10.
  - Resume rows Open-retained 0.85 +- 0.03; source at an earlier phrase start 0.373 +- 0.025.
- **H2 (destination verdicts, frozen).**
  - (a) No in-scope combination reaches corner D. The one exception is F2 with a free acquisition, s1 spelling and
    overlapping non-lane ceilings.
  - (b) SPI(',') with a free constructor reaches no corner on the checked consumer.
  - (c) The Open frame at every modelled floor reaches no corner without a >= 12% visit cut at zero construction.
  - (d) On rule-4 with disjoint non-lane ceilings, F2 needs <= 1.91 ns a phrase for length + source + resume. That is
    below R10's 2.19.
  - Any later recomputation with changed inputs must state which input moved.
- **H3 (predictions for W2 checks).**
  - (a) `spi--check` will not reproduce an SPI(',') constructor at <= 77.05 ms all in (<= 1.50 ns a cell plus the 34.2
    fixed terms). Its checked central net will be below 0.
  - (b) No W2 body will be checked at a central net >= 9.80.
  - (c) If W2's ranker recomputes the copy-phrase free ceiling with rule-4 spelling, it lands in 83-101 ms x1
    (central 92.2).
- **H4 (traffic).** If any traffic body reaches <= 3.39 B/B on hardware at unchanged wall time, first-touch kernel time
  per fault will rise relative to 0.5.38 (direction only; magnitude UNKNOWN transfer, modelled +4.7 to +14.9 ms x1 at
  the destination rate).

Kill conditions for this file's claims:
- H1 outside its ranges on HELD;
- a measured F2 acquisition (length + source + resume) under 5.37 ns a phrase, which reopens Ag, or under 1.91, which
  reopens Ad on rule-4;
- a measured c >= 1.0 on direct, which moves the B/D corners onto A/C.

## 12. Counterevidence and caveats

- The stage table over-sums by 5.4 ms. Both bases are carried. The worst effect on any corner budget is 5.4 ms (0.36
  ns a run).
- The modelled floors (`i9-floors.json`) are par_fused 0.5.35 issue floors, not direct 0.5.38. Chase on direct is 1.12x
  par_fused (MODEL s1). Applying that factor would add 2.97 ms to the Open-frame floor residual, making its miss larger.
- K (P11.2) is VM evidence and may only reject. If the i9 consumer is cheaper than K, F2's window widens one for one.
  At K's lower end (42.0) the rule-4 Ad window is 2.36 ns a phrase.
- The FJ1 front ceiling (11.1) predates #3940. The disjoint assumption uses 7.8 (today's 36 at the hi end, minus the
  hard floors 28.16), and the generous assumption keeps both FJ1 and MTF. If a joint front beats the separate hard
  floors, the disjoint budget grows by at most ~3.3 ms.
- The lane pool's spelling share is disputed (PMU visit work ~14.8 vs 31.5; T5). That is why rule-4 is the central
  basis for F2. The s1 basis is shown as the optimistic bound.
- The anchored parse is a count. The decoder for it was not built, and the probe prices given for it (1.33 ns) are
  the MODEL's L2 MLP gather. A dependent chain within one block would be ~2.9 ns per L2 hit unless lanes interleave
  across blocks or phrases.
- The identifier-core classification uses Open's own tour (R = LIMIT 16 + p, ANALYSIS ORACLE sa), so it describes
  Open's frame. It is not a decoder-available partition.

## 13. Next questions

1. **Length acquisition for anchored copies (T1).** Given held anchors (row, time) at phrase starts and the decoded
   prefix, what is the cheapest exact way to learn l = LCP(x, anchor) for the anchored parse? Ideas: irreducible-LCP
   facts at run heads; bounded co-travel; a cell-probe lower bound in R10's style but with l not given. The
   destination needs length + resume <= ~3.4-4.0 ns a phrase (Ag), and the bar about 10 ns.
2. **c on 10t_direct (T4).** The prior decisive test (worker-kernel-stack arms singly and stacked on fresh 10t_direct)
   decides whether corners B and D are the frozen reading or a conservative one.
3. **Fault coupling transfer (T8).** Does first-touch time per fault rise with the DRAM rate in the real call? If yes,
   the destination traffic target is ~2.6-2.7 B/B, not 3.39.
4. **F2 working set.** A census of run table + anchored records + anchor bit vector per block against the 1,147 KiB
   credit line, on x1 and distinct DEV.
5. **Step-core / copy-rest hybrid.** Step the identifier core (11.63 M visits) and copy the 2.69 M non-core phrases.
   This needs a constructor whose work follows the stepped region only. No such constructor is known. Open's builds
   for all runs.
6. **Owner decision.** Should a `needs_louis` record ask whether the fresh-contiguous-output contract may change
   (reuse, folios, SMT helpers)? Without it the in-scope destination rests on T1 alone.

## 14. Files and witness commands

All under `waves/W2/destination-ledger/`, from that directory. Each command runs in under 1 minute with at most 2
processes:
- `python3 units.py` -> `out/units-train.{tsv,txt,json}` (10.1)
- `python3 lz_repro.py $(seq 0 116)` -> `out/lz_repro-train.jsonl` (10.5; prior z reproduced 117/117)
- `python3 streaks.py $(seq 0 116)` -> `out/streaks-train.jsonl` (10.2)
- `python3 anchored.py $(seq 0 116)` -> `out/anchored-train.jsonl` (10.3)
- `python3 runhead_scheme.py $(seq 0 116)` -> `out/runhead-train.jsonl` (10.4)
- `python3 ledger.py > out/ledger.txt` (sections 2-9; arithmetic only, `out/ledger.json`)
- `prior/lz_corpus_train.tsv`: TRAIN rows of `git -C <prior> show ph:research/inversion-discovery/map/census-text/results/lz_corpus.{0..3}.tsv`,
  with an ord column added from the manifest.
