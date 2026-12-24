# Theory lens: the structure of Open's inversion, missing operations, and their paid ceilings

Mapping worker, build-free. No compilation, no timing, no edits outside this file. One read-only numpy census
was run over the shared captures (`captures/load.py`, MANIFEST.json sha256 prefix `0f1778b2515f4eee`), 8 x1 and
8 dev blocks, script and raw output in Appendix A. Every other number is quoted from a file and line given
beside it. Units: x1 CPU ms on the `direct` route, 233 Open blocks of `corpora/wikidata.bz2`, unless marked.

## 0. Verdict

Open already contracts every exact structure whose discovery costs less than the visits it removes. Thick strips
are towers of width > 16, and Open removes 183.1 M thick rows with about 58 ms of strip machinery, 0.32 ns a
removed row (section 2.7). The 26.57 M rows it keeps split as follows:

- **56.1% (x1) / 46.6% (dev) are exact thin towers**, a new census fact (section 2.4). These are thin runs
  whose LF preimage is exactly one thin run. They could leave the retained set with no new pieces except one band
  per tower head.
- They average only **1.42 rows per tower level**. Contracting a level costs one dependent access, plus a band
  dispatch per segment and a detection test.
- At the campaign's corrected per-visit price (2.17 ns realistic, 2.6 optimistic), contracting all widths is
  break-even at best. Wide towers (w >= 2, 20.95% of m) reach at most **8.5 ms x1** (10.4 ms if a new band costs
  4 ns instead of `wire_band` 8.65). That is below the 10.58 ms bar.

The other structural candidates are also below the bar or not computable at corrected prices:

- second-level induction on the induced map;
- sparse or context retained sets, with direct or staged construction;
- band-level tours;
- narrow, L2-resident links;
- word CRCs;
- output-referenced words;
- in-block segments.

The only ceiling above 30 ms is the free LZ77 oracle (55-65 ms at corrected prices, 96.2 at model prices). Its
phrase-end ranks are free only at tower exits, so its constructible part is the tower supply above.

**The 10 GB/s gap does not live in visit structure.** Spelling at ten threads sits at the measured DRAM
write-bandwidth price: 209.7 MB x 0.6196 ns/B = 129.9 ms x1, against a spell + check of 127.8 (section 2.9). And a
free inverse still leaves only 132.024 x4 core-ms for a replacement (section 2.8).

## 1. Price frame (corrected)

| item | value | source |
|---|---:|---|
| whole call, bar | 352.7, 10.58 (3%) | README.md:12-14 |
| 10 GB/s requirement | 151.2 ms x1 cut | map/prices.md ("10 GB/s requirement") |
| floors (first touch 41.34 + CRC 12.75 + stores 3.56 + RLE1 3.63) | 61.28 | vocab/prices.md, corrections 2026-12-24 |
| shipped 12-lane chase, corrected | 29.2 (0.98 ns/hop i9 x 1.12) | vocab/prices.md corrections (stage table's 42.6 is stale) |
| all visit work (control flow + bytes), i9 PMU | 14.5-14.8 | vocab/prices.md; frontier/deltas/2026-12-22-long-visit-pmu-readback.md |
| byte-proportional fresh-output time, not removable by visit changes | ~58 (0.277 ns/B) | vocab/prices.md corrections |
| value of removing every visit, free | <= 60-70 | vocab/prices.md corrections |

**Per removed visit.** The optimistic price is 2.6 ns:

- chase at the stale stage price, 1.605;
- visit work, 0.557 (14.8 ms / 26,567,581);
- `wire_row`, 0.214;
- Program::record, about 0.22 (11-12 Ir a visit, captures/callgrind.md).

The realistic price is 2.17 ns, with the chase at the corrected 1.10. The only direct measurement agrees.
Psi-closure-decay's pull-form literal pair (dead-ends.tsv:249) measured "chase + spelling save only 0.382 ns/row"
for 19.79% fewer codes. That is 1.93 ns per removed code, or 2.14 with `wire_row`.

**Pricing error carried by the m thesis.** docs/site/stages/index.md:195 credits m with 427.5 x4 ms, which is
4.02 ns a removed row. That overstates every m cut by 1.55-1.85x. The difference is the byte-proportional term the
planner carries on rows (research/cost-map/plan.py:374, "about 117 ms [x4] of its CPU is neither 1-thread row
work nor first touch").

**Per-level currency** (vocab/prices.md, ns at ten threads):

| class | prices |
|---|---|
| dependent hops | `rand_hop_mlp_open_l1` 0.67, `_l2` 1.33, `_l3` 4.45 |
| thin-run and band work | `pass1_thin_run` 0.86; `wire_band` 8.65 (band dispatch, 42% BadSpec) |
| elimination steps | `elim_step_l2_v6` 4.5, `elim_step_l2_prod` 6.19, `elim_step_l3_v4d` 18.0 |
| arena and dictionary | `elim_construct_strip` 11.543; `put_inline_le16` 5.55; `put_byte` 0.095; `hash_intern_word` 75 |
| spelling | `word_copy_long_exit` 14.11; `word_copy_le64_avx2` 1.02 |
| DRAM traffic | `seq_write_dram_byte` 0.6196 (10t) / 0.0596 (1t) |

Counts are 233-block sums from research/cost-map/results/block-costs.tsv, re-summed for this report:

| count | value |
|---|---:|
| m | 26,567,581 |
| strips | 755,021 |
| steps | 2,668,970 (equal 986,872; top wins 1,049,954; bottom wins 632,144) |
| bands | 827,858 (long 106,866) |
| puts | 1,647,746 |
| put bytes | 32,908,218 |
| long_spells | 1,707,792 |
| maximal runs r | 15,141,602 (frontier/atlas/products/2026-11-30-return-band-sparse-limits.md:28) |

## 2. Structure (facts, then laws)

### 2.1 Open's map factors as Q o T, and Q fragments it

**Notation.** Write psi = LF^-1, the forward successor (captures/load.py: `walk[k+1] = psi[walk[k]]`). S is the
retained set (thin rows: L-runs of width <= 16, the run holding p cut at p). Psi_S is the first-return map onto S.

**The factorisation.** Open builds Psi_S = Q o T:

- T is the band interval exchange. Bands are intervals of retained ranks translated together with one word,
  3,553 a block. The seal produces it; `wire_fwd_edges` (src/open.rs:1858) fills `edges[dst..dst+span]` per
  band, from the byte-a reader.
- Q is the stable LF of the retained subcolumn L_S (the per-byte queues from Pass 1).

**Q fragments the map.** Its pieces are as short as L_S runs. In rank space Psi_S has B_0 = 14,438,638 labelled
pieces on the 233 blocks: 0.954 r, or 1.84 rows a piece (sparse-limits.md:32, `l_le_16` control). Twins (adjacent
ranks with one word and consecutive links) are 10.09 M of 26.57 M adjacent pairs; 16,478,652 break
(synth-operation-holes/results/links-twin-copies.txt).

**Consequence.** Any operation on pieces of Psi_S pays about once per 1.84 rows. That covers doubling, second-level
induction, band-level tours and copies along twins. Measured instances:

- piecewise pair composition: >= 1.95 ns/row against 0.75 (dead-ends.tsv:145);
- Open^2 m within 0.01-0.50% of Open^1(L2) (dead-ends.tsv:104);
- twin copies: 3.213x the chase (synth-operation-holes/README.md:110-121).

### 2.2 Derived-column view

Psi_S is LF of a word column U of length m, with r_U about B_0. For the tier rule this is the stable sort proved by
`Ordered.decoder_exists` (research/composition-probes/ordered-phrase-column/Ordered.lean). U's text, the retained
positions in text order, still has LZ77 complexity <= z, about 20.1-23.0 k phrases a 900 kB piece
(synth-operation-holes/results/links-copy-parse.txt). So r_U/z is about 3, and U has almost no thick runs left.

That is the whole gap between a BWT tour (one visit per U run) and an LZ decoder (one copy per phrase). No known
conversion from U to an LZ parse avoids the tour: the parse needs ISA at phrase ends.

### 2.3 Lean facts used

- Any S containing the primary row gives a valid tour: `subsetTour_bwt` (TwoStepSelection.lean:117).
- First returns and their words: `firstReturn`, `returnWord`, `firstReturn_subset_two` (FirstReturn.lean:116/126/180).
- LF is a translation on a constant L-run: `lf_const_run_translate` (BWT.lean:140). This makes a tower level an
  exact translation.
- Literal buckets are strictly monotone: `psi_m_strictMono_on_literal_bucket` (LiteralMonotone.lean).
- Tour length equals total width on one cycle: `tourLength_eq_totalWidth_of_singleCycle` (Cost.lean:791).

Contracting towers below is an instance of first return onto S' in S with p in S'. Its exactness needs no new
theorem, only the transitivity already used by `firstReturn_subset_two`.

### 2.4 New: the LF-preimage classes of the retained set

For every thin run j' = [u, u+w), let LF(j') = [v, v+w) (one interval, by `lf_const_run_translate`). Classify by
how it meets the maximal (L, thin) runs. Data from Appendix A; shares are of m.

| class | x1 (m = 1,122,942) | dev (m = 1,678,336) | meaning |
|---|---:|---:|---|
| exact: [v, v+w) is exactly one thin run | **56.11%** | **46.55%** | the preceding text position of every row of j' lies in one thin run of the same width |
| inside one run, not exact | 32.06% (thin 15.00%, strip 17.06%) | 40.76% | j' is reached from part of a wider thin run or from inside a strip |
| spans several runs | 11.83% | 12.69% | |
| exact image of a strip | 0 | 0 | impossible: widths differ |

The exact class by width, x1:

| width | share of m |
|---|---:|
| 1 | 35.16% |
| 2-3 | 4.96% |
| 4-7 | 5.09% |
| 8-16 | 10.91% |

Every predecessor row of an exact run has a literal word (`pred_nonlit 0`).

### 2.5 New: exact thin towers and what contracting them removes

**Towers.** Exact edges j -> j' (psi(j) = j' exactly) form disjoint paths. Each run has at most one exact
predecessor and one exact successor. A path is a tower: w strands translated together through k levels, the
BWT image of w copies of a string whose every interior position is a thin run of width exactly w. The head stays
retained. Removing levels 1..k from S makes the head's word the concatenation, with no new interval-exchange
pieces. The removable visits (Appendix A):

| threshold, word cap | removed (share of m) x1 | dev | levels walked / m | segments (new band heads) / m | rows removed per level |
|---|---:|---:|---:|---:|---:|
| all widths, <= 16 B words | 53.10% | 44.28% | 0.3938 | 0.1102 | 1.35 |
| all widths, no cap | 56.11% | 46.55% | 0.3938 | 0.0868 | 1.42 |
| w >= 2, <= 16 B | 20.15% | 17.87% | 0.04228 | 0.01675 | 4.77 |
| w >= 2, no cap | 20.95% | 18.49% | 0.04228 | 0.01535 | 4.96 |
| w >= 4, no cap | 16.00% | 10.08% | 0.02075 | 0.00646 | 7.71 |
| w >= 8, no cap | 10.91% | 4.09% | 0.01045 | 0.00291 | 10.44 |

**Caveats.** The no-cap rows create new LONG words: 31,909 and 8,293 new LONG visits on the 8 x1 blocks for all
widths and w >= 2. The 8 x1 capture blocks over-represent high-m blocks (mean m 140,368 against 114,024 for all
233), so fractions of m are the best available scaling, about ±10%.

**Literal reach.** 21,668,071 codes, 81.56% of visits, are literal (docs/site/stages/spelling.md:122), and towers explain most of them. Width-1 exact
towers alone are 35.2% of m: chains of singleton contexts (one stop there per output byte).

### 2.6 Law: tower exits are bands (Q-consecutive exits)

Take a tower's last level j_k. Its psi images are consecutive entries of one byte's queue, at F-positions u_k..u_k+w-1
of bucket F[u_k] (when the w rows share an F byte).

So the contracted head's destinations are a band in T's sense: source ranks of the head, one word, consecutive
queue positions. The shipped band fill (`wire_fwd_edges`) wires it with no new primitive. This is also the only
place where LZ-style copies get their end ranks for free. For a w-fold repeat that stays exact through its length,
the j-th strand's exit is Q(t0 + j). Every other phrase end needs ISA, which is the chase's output
(synth-operation-holes/README.md:96-98).

### 2.7 Law: the per-level currency

Discovering an exact structure costs at least one dependent access per level. Here a level is one strip, or one
tower level. The cheapest is 1.33 ns at 8-lane L2 MLP, 4.45 at L3. Contraction pays only when

```text
(rows removed per level) x 2.6 ns  >  c_level + c_segment x (segments per level) + c_detect x (tests per level)
```

**Thick strips** pass easily. Open's strip machinery is about 77 ns a strip:

| part | per strip | arithmetic |
|---|---:|---|
| `pass1_thick_strip` | 12.1 | |
| arena | 11.5 | |
| steps | 21.7 | 3.53 steps x 6.19 |
| puts | 12.1 | 2.18 x 5.55 |
| seal and band dispatch | 19.7 | 1.10 bands x (9.3 + 8.65) |

That is about 58 ms x1 for n - m = 183.1 M removed rows, 0.32 ns a row.

**Thin towers** do not pass. All widths: 1.33/1.42 + 8.65 x 0.0868/0.3938 x 1/1.42 + 0.3 x 1.054 is about
2.6 ns a removed row, which equals the saving. Wide towers cost about 1.07 ns a removed row against a saving of 2.17-2.6.

### 2.8 Bounds that frame everything (not new, restated with corrected prices)

- **Free inverse.** Deleting the entire inverse including LONG (855.414 x4 core-ms = 213.9 ms x1) leaves 132.024
  x4 core-ms for a replacement at 10 GB/s, or 15.024 if the 117 core-ms spelling residue stays
  (research/composition-probes/ordered-phrase-column/README.md:49-56 and the paragraph after).
- **10 GB/s needs composition.** It needs 77-86% of the 210.29 ms x1 non-floor inversion pool removed, 7.92 ns a
  retained row (vocab/prices.md corrections).

### 2.9 Observation: spelling sits at the DRAM write-bandwidth price

209.7 MB of fresh output x `seq_write_dram_byte` 0.6196 ns/B at ten threads (16.14 GB/s machine-wide) is 129.9 ms
x1. The measured spell + check is 127.8, and first touch (41.34) plus the byte term (~58) is 0.47 ns/B.

At x4, 838.8 MB at 16.14 GB/s is 52 ms of wall before the kernel's zeroing writes, against an 83.9 ms target. Visit
restructuring cannot move this term. Only the output's memory behaviour can: one write-back per line, no second
zeroing pass to DRAM. That lever is outside this lens; the provisioning family is STOPPED (dead-ends.tsv:176, 197, 198, 254, 255, 256,
260, 264, 266, 273, 274).

## 3. Candidates

Hole signatures use the pricer vocabulary (research/explorations/synth-operation-holes/holes.py OPS: RawRuns,
Syms, Runs, ThinQ, Strips, Arena, Induced, Bands, Links, Tour, Output).

**Common terms in the ceilings:**

- s_o = 2.6 ns optimistic and s_r = 2.17 ns realistic, saved per removed visit (section 1);
- scaling to x1 multiplies the census share of m by 26,567,581;
- detection tests 15.71 M thin runs (all widths) or 3.235 M (w >= 2) at 0.3 ns optimistic (fused into Pass 1's
  LF-base computation) and 1.0 realistic;
- realistic only: 4.5 ms to build a run-start bitmap (15.14 M runs x 0.3 ns).

### C1. Wide exact-tower contraction (w >= 2): selective second-level induction, bundle-exit copies

- **Hole.** `Runs + ThinQ -> ThinQ' + Bands'` before wiring: a smaller ThinQ and one extra band per segment. An
  equivalent post-wiring form is `Links -> Links'`.
- **Mechanism.**
  1. In Pass 1, for each thin run j' with w >= 2, compute its LF base v = C[b] + cnt_b (Pass 1 already does).
  2. Test a run-start bitmap window at v: exact iff bit v set, no bit in (v, v+w), bit v+w set, and the run at v
     is thin.
  3. Record succ(run at v) = j'.
  4. Walk each chain from its head. Concatenate the level bytes into the head's word: inline if <= 16 B, else a
     new LONG word used w times.
  5. Give no ranks to the levels.
  6. The head's band destination is the tail's Q-consecutive exit (section 2.6).
- **Counts (x1).** m falls 20.95% (5.567 M); levels walked 1.123 M; segments +0.408 M (+49% bands over 827,858); new
  LONG visits about 0.196 M.
- **Optimistic.** 5.567 M x 2.6 = 14.47; levels 1.123 M x 1.33 = 1.49; segments 0.408 M x 8.65 = 3.53; detection
  3.235 M x 0.3 = 0.97. **8.48 ms x1**, or 10.4 with a 4 ns segment.
- **Realistic.** 5.567 M x 2.17 = 12.08; levels at L3 (4.45) 5.00; segments 3.53; detection 3.24; bitmap 4.5.
  -4.2 ms.
- **Nearest records.** These all remove visits by link transformations and lost:
  - pull-form literal pair, 19.79% cut, net 1.5-1.9 ms wall, free 4.2 (dead-ends.tsv:249);
  - W3 two-step contraction, 1.94 ns/elim floor against a 1.12-1.68 budget (stages/wiring.md:139,148);
  - fenced-prefix-links, 27.06% visits, x4 1.074/1.063 (dead-ends.tsv:138);
  - implicit-first-link, 33.33% visits, wire 2.523x against 2.431 (dead-ends.tsv:137).

  C1 is new in two ways:
  - It uses exactness, so it creates no new IET pieces.
  - It amortises the level access over w rows: 4.96 rows a level against W3's 1.59-1.84 rows a run.

  The twin, sibling and revisit-copy routes (dead-ends.tsv:283, #4026, #4029) pay per visit at chase time; C1
  pays per level at construction.
- **Main risk.** The saving per removed visit. The fused detector sits in Pass 1, under the live #3940 front-ranks
  hold (map/live.md), so a post-Pass-1 rank-space detector would be needed. Band growth (+49%) shows in wiring
  mispredicts.
- **Verdict.** STOP at the cost bound: the upper bound is at or below the bar. Reopen only if the visit price is
  shown to include part of the byte term (open question 1).

### C2. All-width exact-tower chain contraction (L249's pairs generalised to chains)

- **Hole.** As C1.
- **Counts.** m falls 53.10% with a 16 B cap (14.108 M), levels 10.463 M, segments +2.929 M (3.5x today's bands).
  Without the cap: 56.11%, with 0.755 M new LONG visits.
- **Optimistic, capped.** 14.108 M x 2.6 = 36.68; levels 10.463 M x 1.33 = 13.92; segments 2.929 M x 8.65 = 25.34;
  detection 15.71 M x 0.3 = 4.71. **-7.3 ms**.
- **Optimistic, uncapped.** 38.76 - 13.92 - 19.95 - 4.71 = +0.2, then less 0.755 M x (14.11 - 0.52) = 10.3 for
  the LONG surcharge: **-10.1 ms**.
- **Free constructor.** 36.7 ms optimistic, 30.6 realistic. This is the largest m cut found: 2.7x the pull-form
  literal pair's.
- **Nearest records.**
  - LIMIT 1 -> 0, +13.03 M steps for 10.85 M codes, +361 ms C+E VM (stages/induction.md:203);
  - the phrase column, 39.39%/17.31% of rows, 8.77-10.08 ns/run against 5.054 (dead-ends.tsv:146);
  - L249, W3 (above).
- **Main risk.** 1.42 rows a level: a width-1 level costs the visit it removes. The 2.9 M new bands.
- **Verdict.** STOP. This closes "contract the literal majority" at any construction price above about 0.9 ns a
  removed row.

### C3. Exact strip-tower pre-contraction before the arena

- **Hole.** `Strips -> Arena'`, fewer nodes.
- **Mechanism.** 36.09% of strips (272,487) are exact LF images of a strip. Chains number 482,534 including
  singletons, the longest 41, with log2 histogram [368,788, 83,172, 24,271, 4,882, 1,316, 105]
  (synth-operation-holes/results/census-wikidata-233-open.txt). Pre-compose each chain into its head before the
  arena; the absorbed strips become no node and no equal step.
- **Counts.** Arena nodes -272,487; steps at most -272,487 of 2,668,970 (equal steps are 986,872, most arising
  mid-elimination).
- **Optimistic.** 272,487 x (11.543 arena + 6.19 step) = 4.83; detection 755,021 x 0.3 = 0.23; chain walk
  272,487 x 1.33 = 0.36. **4.2 ms**. Puts are unchanged, since the bytes still join a word.
- **Nearest records.**
  - nested strip composition, 1.97x/2.10x against 0.832 (dead-ends.tsv:282); C3 is its exact-only subset placed
    before the engine;
  - strip-without-arena-node, <= 0.9% (dead-ends.tsv:246);
  - Schur strip complement (dead-ends.tsv:247).
- **Verdict.** STOP: below the bar even free.

### C4. Sparse k-gram retained set (top_3gram) with direct induction at the L2 step price

- **Hole.** `Runs -> Bands_A + Links_A`, replacing Pass 1's thin and strip parts through wiring.
- **Mechanism.** S = [l3, r3) union {p}, one BWT interval, with B_0 = 1,489,881 pieces (sparse-limits.md:55).
  Induce directly from r + 6 records.
- **Counts.** Visits 26.57 M -> 5.70 M (-78.5%, sparse-limits.md:36). Steps 103,421.7 a block, which is 24.10 M
  x1 and 9.0x Open's 11,455. Rules 4,466,388 per 116 blocks, 8.97 M x1. Unique words 422,682 per 116. U_1 16.97% of
  n. All from frontier/atlas/constructors/2026-12-02-top3gram-v4-endpoint-induction.md:34,63.
- **Optimistic.**
  - credits: E saving at most 0.785 x the 60-70 ms visit pool, about 50; deleted construction 82.0 (arena 9.8,
    eliminate 32.7, seal 10.8, wire bands 7.2, Pass 1 thin 12.4 and thick 9.1);
  - charges: steps 24.10 M x 4.5 (the L2 V6 price, on what is really a 1.56 MiB L3 arena) = 108.4; rules at 2 ns
    17.9; dictionary 43.25 MB x 0.095 = 4.1; interning free; selector about 5;
  - **net -3.4 ms**.
- **Realistic.** At `elim_step_l3_v4d` 18.0 ns the steps alone cost 433.8 ms.
- **Nearest records.**
  - sparse-trigram-direct-induction card, status idea, PR #2965;
  - v4d C+E 2.07-2.12x ctrl4;
  - v5e open-contracted 1.618x: Stage B, the contracted chase plus word table, is 1,179 ms, 51.4% of C
    (frontier/atlas/constructors/2026-12-02-top3gram-v5-open-contracted.md section 4);
  - consumer E 0.18x (the dropped sparse-trigram-consumer card).
- **Verdict.** STOP at the cost bound. Steps cost about 8.5 rows of induction each against Open's 83 rows a step.

### C5. Staged sparse set: Open, then induce onto A without wiring S0

- **Hole.** `Bands + ThinQ -> Bands_A`.
- **Mechanism.** This is the `sparse-trigram-staged-induction` card. It needs interval refinement of Psi_{S0 union A},
  which has about B_0 = 0.954 r pieces (section 2.1).
- **Optimistic.** 14.44 M records x 4.5 = 65.0 ms of refinement, against an E saving of at most 50. **-15 ms**,
  before the Stage B lesson that materialising A's words re-spells the output.
- **Verdict.** STOP.

### C6. General second-level induction on Psi_S: eliminate bands or thin rows of the first-return map

- **Hole.** `Links -> Links_{S'}`.
- **Mechanism.** Endpoint elimination on Psi_S, with 14,438,638 records.
- **Optimistic.** At least 14.44 M x 4.5 = 65.0 ms against a saving that cannot exceed the whole visit pool (60-70).
  **At most about 0**.
- **Nearest records.** Open^2/Open^d, cross-strip coalescence <= 0.50% of m1, spelling 1.63-3.10x
  (dead-ends.tsv:104); pair composition (dead-ends.tsv:145).
- **Verdict.** STOP. The selective, exact form is C1 and C2.

### C7. LZ77 copies, ranks at phrase ends, words as references to earlier output

- **Hole.** `Links -> Output` (oracle).
- **Mechanism.** Copy z of about 4.93 M phrases (42.5 B) instead of 26.57 M visits.
- **Free oracle.** The visit pool (60-70) less 4.93 M phrase copies at >= 1.02 ns (5.0) gives **55-65 ms x1**. The
  96.2 ms of synth-operation-holes/README.md:94-96 credits the byte-proportional term that a copy still pays
  (vocab/prices.md correction 1).
- **Paid.** End ranks are free only at exact tower exits (section 2.6). That supply is C1 (20.95% of m) and C2;
  every other phrase end needs ISA.
- **Nearest records.** Twin copies 3.213x (dead-ends.tsv:283); sibling spans 3.38x (#4026); revisit-copy 37.7x
  (#4029); Phi routes (dead-ends.tsv:119, 134, 141, 142).
- **Verdict.** The oracle stays open as a hole needing a phrase-end rank producer under about 45-55 ms. No such
  mechanism is known in this lens.

### C8. Band-level tours: visit a band once, emit its w strands by copies

- **Hole.** `Bands -> Tour + Output`.
- **Mechanism.** The w strands of a band are visited at w different tour times. Their output offsets are prefix
  sums along the tour, and their destinations are Q-consecutive but scattered after Q (section 2.1).
- **Ceiling.** 0, because offsets are the tour itself.
- **Nearest records.** Anchor-first lanes (dead-ends.tsv:242); destination-first run-space tour (dead-ends.tsv:241).
- **Verdict.** STOP.

### C9. r-index, move structure, destination-first

- **Hole.** `Runs -> Tour` over run space.
- **Mechanism and price.** n steps; 183.1 M thick-row hops at 0.67 ns cost 122.7 ms against 69.2 deleted
  (dead-ends.tsv:241). Derived-column move structure FAIL (dead-ends.tsv:117).
- **Ceiling.** Negative. STOP.

### C10. Psi-forward against LF-backward tours

- **Ceiling.** 0. Open already tours forward with psi. LF-backward has the same piece count, since FL = LF^-1 shares
  the r pieces, and adds a reversal.

### C11. F-bucket or context-defined retained set

- **Ceiling.** Negative. `fbucket_top1` has 31.57 M visits, +18.8% over Open (sparse-limits.md:36), and needs
  r-scale induction as in C4.
- **Nearest records.** bwt-digram-return-map (dead-ends.tsv:24); F-bucket contracted constructors
  (dead-ends.tsv:28).
- **Verdict.** STOP.

### C12. Implied literal codes plus narrow links (L2-resident chase)

- **Hole.** `Bands + ThinQ -> Links` with fewer bytes per row.
- **Mechanism.** The F byte of rank d is a step function with at most 256 steps, so a literal code is implied by its
  rank. An 18-bit next rank plus a flag would remain.
- **Headroom.** The L1-priced chase is <= 17.5 ms (dead-ends.tsv:242), but 18 bits x 114,024 mean m = 256,554 B,
  98% of the i9's 262,144 B L2 for the mean block and twice it for the largest (231,600 rows). **Infeasible.**
- **Nearest records.** Narrow links KILL (dead-ends.tsv:186); wired-link encoding STOP (dead-ends.tsv:277).

### C13. Dictionary words emitted as references to earlier output

- **Ceiling.** At most the dictionary build: put bytes 32,908,218 x 0.095 = **3.1 ms**. Words are L1/L2-hot; output
  sources are L2/L3.
- **Verdict.** STOP.

### C14. Word CRCs fused into spelling

- **Ceiling.** CRC is 12.75 ms in all; LONG bytes are 81.29% of it, so at most **10.4 ms** if free. Per-visit
  combines (14.7 ns x 1.708 M = 25.1 ms) cost more than they save. A 3 ns carry-less combine still saves only
  10.4 - 5.1 = 5.3 ms.
- **Nearest records.** GF(2) jumps null (dead-ends.tsv:111); sparse Frobenius <= 1.4% (dead-ends.tsv:272);
  code-keyed summaries (dead-ends.tsv:124, 127).
- **Verdict.** STOP (Amdahl).

### C15. Parallel segments within a block

- **Ceiling.** <= 0.71 ms (dead-ends.tsv:139). STOP.

### C16. Fused chase and spell at known anchor output offsets

- **Ceiling.** 0: the offsets need the tour.

### C17. Fold a thin destination into a thick band's word

- **Mechanism.** 17.06% of m are thin runs reached from inside a strip. Folding one into the band's word costs a
  split and a new LONG word: 18.5 (`elim_seal_long_band`) + 13.8 (`put_cold_gt16`) = 32.3 ns a run. That pays only
  for w >= 13.
- **Ceiling.** <= 0.0960 x m rows in inside-one runs of width 8-16, at most about 2-3 ms. STOP.

## 4. Ranking

Optimistic, corrected prices:

| rank | candidate | optimistic x1 | realistic | distance from nearest STOP |
|---|---|---:|---:|---|
| 1 | C7 LZ copies (oracle only) | 55-65 | not constructible | open hole, all routes STOPped |
| 2 | C1 wide exact towers | 8.5 (10.4) | -4.2 | new census; sibling of L249, W3, L137, L138 |
| 3 | C3 strip towers | 4.2 | ~2 | exact subset of L282 |
| 4 | C14 word CRC | 5.3 | <0 | L111, L272 |
| 5 | C13 output-referenced words | 3.1 | <0 | |
| 6 | C17 thin-destination folding | 2-3 | <0 | |
| 7 | C15 in-block segments | 0.71 | | L139 |
| 8 | C2 all-width towers | -7.3 (36.7 free) | <0 | LIMIT 1->0, L146, L249 |
| 9 | C4 sparse k-gram direct | -3.4 | -400 | card idea #2965; v4d, v5e |
| 10 | C5 staged sparse | -15 | | card idea |
| 11 | C6 second-level induction | <= 0 | | L104, L145 |
| 12 | C12 narrow links | 0 (infeasible) | | L186, L277, L242 |
| 13 | C8, C9, C10, C11, C16 | <= 0 | | L241, L242, L117, L24, L28 |

At the planner's stale 4.02 ns a row, C1 would read 16.7 and C2 13.6. That is the reason the m thesis looked
promising; it does not survive the per-visit correction.

## 5. Vocabulary for the next round

1. Charge 2.17-2.6 ns a removed visit, not 4.02. Charge the byte-proportional term (~58 ms) to every Output writer.
2. Price structure by levels, not rows: one dependent access a level (1.33 ns L2 MLP, 4.45 L3), plus 8.65 ns a new
   band, plus detection. The rows a level remove is the decisive count; the census gives 1.42 for thin towers and
   about 242 for strips.
3. A candidate that removes thin visits must beat 2.6 ns a removed row, all-in. Every built route so far landed at
   1.9-4.5 ns a removed row (W3 1.94; `direct_bigram_contract_row` 4.46 a retained row; L249 1.22 wiring per removed
   code plus its own losses).
4. Tower exits are bands (section 2.6). A copy mechanism needs no new wiring primitive where towers exist, and has
   no end rank anywhere else.

## 6. Open questions

1. Does any part of the ~58 ms byte term, or plan.py's 117 x4 core-ms residue, scale with codes rather than bytes?
   If so, C1 rises toward 16.7 ms. A paired 10-thread run of L249's arm against stock, reading spelling CPU, would
   settle it.
2. What is the cheapest new band at wiring: `wire_band` 8.65 against about 4? At 4 ns C1 reaches the bar exactly.
3. How many of the 986,872 equal elimination steps are initial exact strip edges? That bounds C3.
4. Rerun the Appendix A census on all 233 x1 blocks to replace the 8-block share-of-m scaling.
5. Can tower detection run in rank space after Pass 1, without touching the #3940 front-ranks hold? It needs a
   thin-run-start bitmap over ranks (m bits, 14 KB a block) at no more than 0.3 ns a thin run.
6. Is 10 GB/s fresh-output decode write-bandwidth-feasible on the i9? 838.8 MB at 16.14 GB/s is 52 ms wall; with the
   kernel's zeroing also reaching DRAM it would be about 104 ms.

## 7. Not covered

- No tool was compiled and nothing was timed.
- The census is the only computation, on the 16 shared capture blocks, and makes no claim about the 3,532 held-out
  distinct blocks.
- Lean files were not opened. Declarations are cited from earlier mapping notes and the stage pages.
- map/stops-a/b/c.md were read in part, map/code.md, oracles.md and harness.md not at all.
- These were not re-derived: the sparse-trigram journal sections 2-10, the v3/v5 multisentinel and L2-hybrid
  receipts, and the #3940 body.
- Not costed:
  - the front (scan, Huffman, MTF);
  - first touch and provisioning;
  - scheduling;
  - fallback blocks;
  - RLE1 beyond its floor;
  - malformed-input behaviour of the candidates.
- Composition across holes (C1 with a cheaper band dispatch, or with front cuts) is named but not priced through
  plan.py's overlap rule.

## Appendix A. Census (read-only, over `captures/`)

Run as `python3 -I tube_census2.py x1|dev` and `python3 -I pred_census.py x1|dev` from the scratchpad. The core,
verbatim:

```python
L, psi, thin = B.L, B.psi.astype(int64), B.thin            # captures/load.py
lf = empty(n); lf[psi] = arange(n)                          # LF = psi^-1
st = boundaries at L change, thin change, and at p, p+1    # maximal (L, thin) runs, p isolated
starts, ends, w = run starts, ends, widths; rid = run id of each row
tr = thin[starts] & (starts != p)                           # thin runs, p's run kept
v = lf[starts]; pj = rid[v]                                 # LF(j') = [v, v+w)
exact = tr & thin[v] & (starts[pj] == v) & (w[pj] == w) & (pj != j')
succ[pj[exact]] = j'; heads = runs with succ >= 0 and not exact
for each head h with w[h] >= W0: walk succ, add each level's mean word length (cap 16 B or none),
    count removed rows (w[h] per absorbed level), levels walked, and segments (head + each cap cut)
```

Raw x1 output for the 8 blocks (m = 1,122,942; thin runs 664,076):

```text
W1c16   removed 596325 (0.5310)  levels 442248  segs 123800  new long visits 26279
W1nocap removed 630085 (0.5611)  levels 442248  segs  97474  new long visits 31909
W2c16   removed 226299 (0.2015)  levels  47474  segs  18813
W2nocap removed 235311 (0.2095)  levels  47474  segs  17235  new long visits 8293
W4nocap removed 179669 (0.1600)  levels  23295  segs   7259
W8nocap removed 122503 (0.1091)  levels  11736  segs   3268
```

Raw dev output for the 8 blocks (m = 1,678,336):

```text
W1c16 0.4428 | W1nocap 0.4655 | W2c16 0.1787 | W2nocap 0.1849 | W4nocap 0.1008 | W8nocap 0.0409
```

Per-block W2c16 removals on x1: b1 25,486 (first census pass); b51 29,684 (by difference); b106 30,697; b160
46,905; b216 18,086; b270 2,934 (93.1% literal, almost no wide towers); b325 36,237; b379 36,270. Predecessor classes, x1: exact 630,085; inside one 360,030 (thin predecessor
168,393); several 132,819. Dev: 781,295; 684,016; 213,017.
