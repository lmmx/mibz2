# C/b seed-words-chainfold-nodebuild, candidate 1 check: `chainfold-nodebuild` (1a-bf)

Independent adversarial check of candidate 1 (section 4.1, variant 1a-bf) of
[b-seed-words-chainfold-nodebuild.md](b-seed-words-chainfold-nodebuild.md), climb C/b of
`explore--paid-inversion-climb`, 2026-12-24.

- **Build-free.** Python 3 and numpy only, on the 16 shared captures. Nothing was compiled and no capture was rebuilt.
- **Pins.** Decoder origin/master `10ffe9de12b6` (shipped source in `/home/user/scratch/pic/base/src`). The #3940 head is
  `3e28f5db`. Captures are as listed in `../../captures/MANIFEST.json`.
- **Independent code.** My scripts do not import the inventor's `chainfold_place.py`, `price_chainfold.py` or
  `fold_possible.py`.
- **Evidence classes** are kept separate: PROVED, CHECKED (exhaustive or capture replay), PRICED and UNKNOWN.
- **Search effort** (section 7) is reported apart from charged decoder CPU. No body in this file has a wall time.

## Verdict: STOP (exact; below the bar at corrected prices in both regimes)

| x1 ms (bar 10.58) | inventor realistic / ceiling | mine realistic / ceiling | mine, dev (held-out-like) |
|---|---:|---:|---:|
| 1a-bf as specified | 5.74 / 12.64 | **1.74 / 8.62** | **0.55 / 6.07** |
| the same, with the new table traffic at the ten-thread saturated DRAM price | n/a | -2.43 | -4.62 |
| free fold (every bookkeeping cost zero) | 8.62 / 14.06 | 7.56 / 11.85 | 5.68 / 8.88 |
| 1a-bf with an L1-resident directory instead of the u16 table (UNKNOWN own cost) | n/a | at most 3.05 / 9.39 | at most 1.98 / 6.92 |

- **Reproduced: yes for counts and arithmetic. No for the prices.**
  - My own replay reproduces every count exactly. On x1: init nodes 53,584 -> 35,987, steps 84,488 -> 69,602,
    puts 50,676 -> 40,662, bands 27,235 -> 22,291, literal bands 13,939 -> 8,995. On dev: absorbed 23.54%, nodes
    -24.66%, steps -12.14%, bands -12.02%.
  - My stock replay matches production on all 12 counters for 8/8 x1 blocks.
  - The inventor's formulas, re-typed and run on my counts, give 5.69 / 12.63 (dev 4.02 / 9.07). The 0.05 gap
    comes from my gshare proxy.
- **Exactness: CHECKED, not refuted.** No counterexample was found. Coverage:
  - 16/16 captures, row by row: (k, d, word) against an independent first-return reference.
  - 199,528 exhaustive raw-L cases and 146,724 exhaustive valid-BWT cases. These include periodic and multi-cycle
    blocks, every p, LIMIT 0-3, and tile collisions.
  - RLE1: the aa hit sequence is equal in both arms, and no aa row escapes an aa band.
  - Band partition: non-literal bands are identical, and each fold literal band is a union of consecutive stock
    literal bands.
- **Why STOP.**
  1. The charged ceiling is below the bar on x1 (8.62) and on dev (6.07). It reaches 10.27 / 10.83 only at the stale
     eliminate price (32.666 ms, 0.5.33-era).
  2. The free-fold realistic bound is below the bar in both regimes (7.56 / 5.68). This repeats #3914's "even free
     acquisition misses the gate". No bookkeeping improvement can lift a body of this shape over the bar on x1 and
     held-out together.
  3. The realistic saving collapses from 5.74 to 1.74 x1 (0.55 dev) once the charges the inventor missed are added:
     - the build mispredicts of a code shape the selects actually allow: +1.41 ms;
     - the u16 StripTileDir's DRAM line traffic: about 213k dirtied lines a regime, +0.081 B/B net, against E2;
     - the arena credit for absorbed strips whose list appends still execute as selects: -0.61;
     - the corrected eliminate price;
     - RLE1, first touch and invariant I.

     Where the memory system saturates, as it must at 10 GB/s by E2, the realistic saving turns negative.
  4. The same exact-chain fold is already held for composition by the other climb's c9 (`bands-ppl-cf`, RANK.md
     "Below the bar"). This body's own addition is the identification, and that addition is what adds the traffic.

**Plausibility 0.005, uncertainty 0.3.**

## 1. Reproduction

### 1.1 Counts (my replay, `chainfold_nodebuild_check.py captures`)

| quantity | x1 stock | x1 fold | dev stock | dev fold |
|---|---:|---:|---:|---:|
| strips; exact links (tile probe hits, missed) | 21,957 | 7,033 (7,033, 0) | 24,469 | 5,760 (5,760, 0) |
| init nodes | 53,584 | 35,987 | 65,321 | 49,210 |
| domain / image gaps | 16,638 / 14,989 | 11,437 / 9,626 | 21,759 / 19,093 | 16,609 / 13,892 |
| steps (eq / gt / lt) | 84,488 (26,766 / 35,669 / 22,053) | 69,602 (14,146 / 33,187 / 22,269) | 110,758 | 97,310 |
| puts (bytes) | 50,676 (948,218) | 40,662 (920,855) | 59,636 (905,840) | 50,940 (864,329) |
| final nodes | 26,818 | 21,841 | 40,841 | 35,841 |
| bands (literal / short / long) | 27,235 (13,939 / 9,609 / 3,687) | 22,291 (8,995 / 9,609 / 3,687) | 41,440 (18,085) | 36,460 (13,105) |
| chains >= 2; chain bytes; longest | | 3,119; 10,152; 41 | | 2,874; 8,634; 41 |
| BM8 elimination mispredicts, bimodal / gshare (my proxies) | 74,637 / 57,653 | 64,382 / 51,470 | 101,674 / 71,993 | 88,068 / 65,370 |
| widest node | 29,665 | 29,665 | 27,612 | 27,612 |
| aa bands | 1,308 | 1,091 | 1,625 | 1,404 |

- **Production check.** My stock replay of the classic build and the generic elimination matches block-costs.tsv
  on 8/8 x1 blocks, for every one of the 12 counters (init, final, steps, self_close, bot_wins, top_wins, equal,
  puts, put_bytes, bands, short, long).
- **All-block x1.** Taken from the M1 census (`research/composition-probes/open-strip-chain-precollapse/raw/census_strip_chain.txt`):
  - 272,487 / 755,021 strips absorbed;
  - removed: 669,031 nodes, 545,245 steps, 362,561 puts;
  - chains of length >= 2: **113,746**, from the census histogram. The inventor scaled the captures to 120,843.
- **Removed steps carry fewer mispredicts than an average step.**
  - On the x1 captures, a removed step carries 0.689 bimodal / 0.415 gshare mispredicts, against 0.883 / 0.682 for
    an average step: 0.78x / 0.61x. The inventor had 0.68-0.78x.
  - The bimodal rate per step (0.883) agrees with the BM8 callgrind rate (0.867-0.892), so bimodal is the realistic
    proxy.

### 1.2 Arithmetic

`price_chainfold_check.py` re-types the inventor's formulas (price_chainfold.py:33-116) and evaluates them on my
counts. The headline reproduces:

| term | x1 realistic / ceiling | dev realistic / ceiling |
|---|---:|---:|
| arena, eliminate, seal, wire | 2.35/2.76, 4.26/6.67, 1.24/2.44, 0.70/2.18 | 1.65/1.93, 3.31/4.82, 0.96/1.89, 0.54/1.68 |
| gross; cost | 8.56 / 14.06; 2.87 / 1.42 | 6.46 / 10.32; 2.44 / 1.25 |
| **net** | **5.69 / 12.63** (inventor 5.74 / 12.64) | **4.02 / 9.07** (inventor 4.06 / 9.08) |

The inventor's mispredict line also reproduces on my predictors. Head walk 6,341, plus survivor-only gap sites
8,163, minus the stock gap sites 11,429, gives +3,075, which is +0.140 a strip and 0.43 ms.

## 2. Exactness (CHECKED)

### 2.1 Captures (16/16)

- **Strips and thin rows.** Strips recomputed from L and p (w > 16, the run holding p cut at p) equal the captured
  strips, and the thin mask equals the captured one.
- **Per-row values.** Every J row's (d, word) was compared with an independent first-return reference. Words were
  hashed with two 64-bit polynomials plus their lengths. Stock and fold are both exact, and stock and fold are
  identical row by row.
- **Band partition.** Non-literal bands are identical, in order: same k range, dst and word. Every fold literal band
  is the union of consecutive stock literal bands with the same letter and contiguous k and dst. The merges equal
  the removed literal bands exactly: 4,944 x1 and 4,980 dev. No short or long band changes.
- **ret_start** equals the reference on every block. The domain pass still visits every strip in original
  coordinates, so the shipped loop (out_scratch_flat.rs:559-604) is unchanged.
- **widest** is unchanged on every capture, and nodes stay within `3ns + 3`.
- **StripTileDir.** I used one u16 table for all 16 blocks in sequence, never cleared and seeded with garbage.
  Probe hits equal the exact links on every block, with 0 missed and 0 false.
  - Validation is complete. A probe that passes `c < ns && from_c == to_y && w_c == w_y` is by definition an exact
    link, and predecessors are unique because `to` is injective. A stale entry can therefore only cause a miss.
  - Collisions occur only next to p, where cut pieces can be under 17 rows. They also only cause a miss.
- **No closed cycles** were found on any capture, so the guard never fires.

### 2.2 RLE1 (`edited_length`, interval_rle.rs:387-516; wire `wire_fwd_edges_aa`, open.rs:2141-2171)

- **Argument.**
  - A merged literal band's y sequence is the concatenation of its parts (checked above). For every letter, the
    in-range y sequence over aa bands, in band order, is therefore unchanged. That makes the hits of the J(a,3)
    intersection and the 4096-hit cap partition-invariant.
  - The fast negative certificate (:462) can only fire less often in the fold. Its results are the same either way.
  - `raw_mass` (seal) is a per-row sum, so it is unchanged. Suffix and interior bands come only from non-literal
    bands, which are identical.
  - The one new path is a letter whose merged literal band straddles [lo1, hi1) while stock had no aa band.
    - Stock's `s0 == s1` there implies that no thin a-row lies in [lo1, hi1) (checked: 0 violations, both arms).
    - The fold now runs J(a,2) and J(a,3), sets `j2_bounds[a]`, and finds no hit.
    - The suffix pass (:520-552) intersects suffix bands with that `j2_bounds[a]` ⊆ [lo1, hi1). It also finds no
      hit, since such hits would need a thin a-row inside [lo1, hi1).
  - So the result is exact, at a small cost (section 4).
- **Checked.**
  - 16/16 captures: equal hit sequences and 0 violations. Straddling letters: 13 on x1 and 4 on dev, over 8 blocks
    each.
  - Every case of the exhaustive suites below.

### 2.3 Exhaustive and adversarial suites (0 failures)

| suite | cases | fold-active | guard (stock rebuild) | failures |
|---|---:|---:|---:|---:|
| raw L: every L in {0,1}^n for n <= 10 and {0,1,2}^n for n <= 6, every p, LIMIT 0-3, tile shift floor(log2(LIMIT+1)) and +2 (forced collisions), random stale tables; plus 2,400 periodic u^k blocks (LIMIT 16/3/1, true and random p), 600 random run-structured L, constant and two-symbol blocks | 199,528 | 18,981 absorbed strips | 61,866 | **0** |
| valid BWT: every text in {0,1}^n for n <= 12 and {0,1,2}^n for n <= 7 (212 periodic texts, whose LF has several cycles), the true primary and, for n <= 9, every p; LIMIT 0-3 | 146,724 | 32,046 cases, 60,048 absorbed | 665 | **0** |

- **What every case compares.**
  - Stock and fold, each against the first-return reference, row by row.
  - RLE1 aa hit sequences, and aa coverage of every thin aa row.
  - The band-partition law.
  - Error parity. No arm raised.
- **The cycle guard.** It is `hops != hits`, and it is complete.
  - succ is injective, so the link graph is a disjoint union of paths and cycles.
  - Walks start only at heads, which are non-absorbed strips, so they reach exactly the path strips.
  - The guard therefore fires if and only if a closed cycle exists.
- **The primary row** is always thin: take_thick (open.rs:420-437) cuts strips at p.
- **Block edges.** Strips at row 0, images at row 0 and strips ending at n all occur in the suites.
- **The LIMIT cut.** Cut pieces can be narrow, which is why the small suites run the shift that collides.
- **Lean (PROVED).** `lf_const_run_translate` is at research/lean-bwt/LeanBwt/BWT.lean:140, as cited. It shows that
  LF translates a constant run uniformly.

### 2.4 Soundness obligations (not exactness failures)

- **Invariant I.** Absorbed slots are never written, which breaks the debug `narrow_sound` check: every link half
  must name a node. Either zero the slots (charged below), or re-prove B5 for the unchanged unsafe BM8 kernel.
- **The table must be initialised once.** Reading uninitialised memory is undefined behaviour in Rust.
- **Bounds.** A stale `c >= ns` must be bounds-clamped before `strips[c]` is loaded.
- **The tail + 1 slot.** `node()` zeroes links, so the domain pass must write only width and word into a slot whose
  side-1 links the image pass already wrote.

## 3. Prior STOPs this repeats

- **M1, `open-strip-chain-precollapse`** (frontier/deltas/2026-12-17-open-strip-chain-precollapse.md).
  - Its binding costs were the +85.3 VM ms discovery pass and a node build that stayed flat because "dead strips
    still branch".
  - The tile directory does remove the merge branch. Identification costs 1.06 ms of compute, but it adds 0.93 ms
    (1T) to 9.17 ms (10t) of new line traffic.
  - The selects remove the skip branch, but the emission branches become near 50/50: domain 52% taken against 76%
    in stock, image 44% against 68%.
    - That is +6,653 bimodal mispredicts on the x1 captures, before the walk.
    - The "dead strips still branch" cost comes back as +1.84 ms.
  - The binding costs are reduced, not removed.
- **#3914 `tile-chain-zip`** (map/live.md:341, :487): "even free acquisition misses the frozen 3% gate".
  - Here the free fold is 7.56 x1 / 5.68 dev realistic, even with seal and wire credit.
  - This is repeated, and the binding cost is not removed.
- **`open-prebuild-node-skip`** (frontier/deltas/2026-12-17): discovery dearer than the cheap steps it removes.
  - 85% of the removed steps are `equal` steps.
  - They carry 0.78x (bimodal) of an average step's mispredicts.
- **L282 (stops-c.md:374-386), binding MISP.** Data-dependent branches in construction. The select shape still adds
  +0.59 bimodal mispredicts a strip.
- **E2 (pool b1; vocab/prices.md memory-traffic section).** 10 GB/s needs at least 0.73 B/B removed. This body adds
  +0.081 B/B net on x1 and +0.094 on dev:
  - the table: +0.141 / +0.152;
  - less 91k / 80k fewer arena lines first written, and the tape bytes saved.
- **Other climb, c9 `bands-ppl-cf`.** It carries the same exact-chain fold, with merge-walk identification and
  pre-paired literals. It is kept below the bar for composition. This candidate is not in this climb's pool, so it
  is not a `duplicate_of`.

## 4. Charges (PRICED; `price_chainfold_check.py`)

x1 over 233 Open blocks. Dev uses the 8 dev captures scaled by bytes (x 29.125), as the inventor did.

### 4.1 Savings

| saving | x1 realistic / ceiling | dev |
|---|---:|---:|
| arena: removed gap emissions x 4.12 x (1 - 0.146); absorbed strips credited only their creation-loop share (20 Ir x 0.0634 ns), because under selects their two list appends still execute | **1.74** / 2.76 | 1.27 / 1.93 |
| eliminate: mean of M1's 0.76x (3.48) and the component model (4.26); ceiling at the top of the corrected 18.2-24.6 range (5.03), not the stale 32.666 (6.67) | **3.87** / **5.03** | 2.90 / 3.81 |
| seal: removed literal bands x 6.6 ns (ceiling the 13.0 stage average; 9.3 elim_seal_band would give 1.75) | 1.24 / 2.44 | 0.96 / 1.89 |
| wire: removed literal bands x 3.75 ns (dead-ends.tsv:251); ceiling wire_band 8.65 (1.63), not M1's pre-branchless VM ratio (2.18) | 0.70 / **1.63** | 0.54 / 1.25 |
| **gross (free-fold bound)** | **7.56 / 11.85** | **5.68 / 8.88** |

### 4.2 Costs

| cost | x1 realistic / floor | dev |
|---|---:|---:|
| tile fill as a bandwidth-bound store loop: max(0.40 ns a strip, line traffic) + probe-only reads (**NEW**, 4.3) | **1.39** / 0.93 | 1.49 / 0.99 |
| probe + validate in the image pass, 1.0 ns a strip | 0.76 / 0.38 | 0.71 / 0.36 |
| select skips, 0.40 ns a strip | 0.30 / 0.15 | 0.29 / 0.14 |
| net build mispredicts of the consistent select shape (**corrected**, 4.4) | **1.84** / 1.37 | 1.60 / 1.08 |
| head-walk hops x 1.5 ns (floor 1.024) | 0.41 / 0.28 | 0.25 / 0.17 |
| chain words, 113,746 tape appends x 5.55 ns (census count) | 0.63 / 0.07 | 0.46 / 0.05 |
| cycle guard: no cyclic block in either regime | 0 / 0 | 0 / 0 |
| **NEW** table first touch in a fresh call (10 workers x 28 pages x 4 KiB x 0.197 ns/B) | 0.23 / 0 | 0.23 / 0 |
| **NEW** zeroing the absorbed slots for invariant I (0.3 ns a slot) | 0.08 / 0 | 0.05 / 0 |
| **NEW** RLE1 straddling letters: J(a,2) + J(a,3) searches, 12,242 steps x 15 ns | 0.18 / 0.06 | 0.04 / 0.01 |
| **cost** | **5.81 / 3.23** | **5.13 / 2.81** |
| **net** | **1.74 realistic / 8.62 ceiling** | **0.55 / 6.07** |

Sensitivities on x1:

| arm | x1 net |
|---|---:|
| gshare mispredict arm | 1.07 |
| table and arena lines at the 10t saturated price | -2.43 (dev -4.62) |
| ceiling with the stale eliminate | 10.27 |
| ceiling with all of the inventor's ceiling prices | 10.83 |

### 4.3 StripTileDir line traffic (new)

- **Size.** The table is n/16 u16 entries: 112.5 KB for a 900k block, 1,758 lines. The i9 is an i9-10900K
  (map/prices.md:14) with a 256 KiB L2 (map/harness.md:52).
- **Per block on the x1 captures:**
  - the fill dirties 839 lines, in L order, monotone;
  - the probes read 840 lines, in image order, monotone;
  - the union is 984 lines (dev 981 / 976 / 1,152);
  - 8.2% of probes on x1 (20.3% on dev) land on a stale entry with c < ns and pay a random validation load.
- **The table is cold at every block.** The per-worker scratch is evicted by the output stream and fetched again
  every block (MEASURED, vocab/prices.md: induced 2.709 B/B). Each dirtied line therefore costs an RFO plus a
  writeback.
- **All-block x1:** 213,208 dirtied lines plus 36,837 probe-only lines. That is the mean of strip and block scaling.
  - At 1T DRAM prices (0.0596 / 0.0475 ns/B) this is 0.93 ms.
  - At ten-thread saturated prices (0.6196 / 0.3035) it is 9.17 ms.
- **Why the realistic price is 1.5x the 1T price.**
  - The fill is a tight store loop: about 4 strips a line at 6 Ir, so about 1.5 ns of compute against a 3.8 ns 1T
    line RFO. It is therefore bandwidth-bound, and charged as max(compute, traffic).
  - The call runs at 75.1% of the 33.9 GB/s ceiling. About 11 GB/s are left for the worker in the fill, so it runs
    about 1.5x slower than at 1T.
  - By contrast, the arena's dense emission hides its own RFOs behind about 260 Ir a line. That is why removed arena
    lines are not credited again in the realistic arm.
  - The saturated arm credits them (91,107 fewer arena lines, 3.61 ms at 10t).
- **B/B.** +0.141 for the table, minus the fewer arena lines and tape bytes, gives **+0.081 B/B net on x1**
  (+0.094 on dev). This moves against E2.

### 4.4 Build mispredicts: the inventor's 1a-bf line is not a realisable code shape

- **What the inventor charged.** Head walk plus survivor-only gap sites, with the skips free. But a select skip runs
  the loop body for every strip. Gap emission (a node and two appends) must then be guarded by
  `live && carry > 0` on every strip, or done branch-free on every strip.
- **Shapes I simulated** (my gshare 2^14 with 14-bit history, and per-site bimodal; ratios only, x1 captures,
  21,957 strips):

  | shape | bimodal | gshare | branches |
  |---|---:|---:|---:|
  | stock (domain gap 4,887, image gap 6,542, fb loops 856) | 12,285 | 15,929 | 78,192 |
  | **bf_v1**: 1a-bf as specified, ret_start branch-free per strip, emission branch per strip, survivor-gated walk | **25,271 (+12,986)** | 33,640 (+17,711) | 117,826 |
  | of which walk 3,425 + hop 2,903; emission 9,365 + 8,717 against stock 11,429 (+6,653); fb +5 | | | |
  | bf_v2: ret_start keeps the original-gap branch | 30,153 | 36,826 | 129,139 |
  | branchy 1a | 33,821 | 42,411 | 151,954 |

- **The charge.** bf_v1 costs **+0.591 bimodal mispredicts a strip**, not +0.140. With x 1.127 for the all-block
  absorption rate and 3.65 ns, that is **1.84 ms**; gshare gives 2.50.
- **The floor is 1.37 ms**: walk and hop at bimodal, which sits at the entropy bound of 6,238, plus half the emission
  delta.
- **A fully predicated emission does not escape this.** It saves about 2.6 ms of mispredicts against bf_v1
  (-5,096 bimodal against stock). But it does the node work at every strip: it forfeits the 1.40 ms gap-emission
  credit and adds about 1.5 ms at the positions stock skips. Net it is about 0.3 ms worse than bf_v1 (estimate).
- **Independent agreement.** The sibling check of candidate 2 (`b-seed-words-chainfold-nodebuild--2--check.md`
  section 4.1.4) independently measured the same +0.591 bimodal.

### 4.5 Other corrections

- **Eliminate ceiling: 5.03, not 6.67.** The stage figure 32.666 is 0.5.33-era kernel A. Corrected, it is 18.2-24.6
  (vocab/prices.md, synth/INV1/induction.md:18-24).
- **Wire ceiling: 1.63, not 2.18.** The literal-band population was measured on the shipped kernel at 3.5-4.0 ns a
  removed band (L251).
  - On the direct route's scalar `wire_fwd_edges_aa` the per-band overhead may be higher. 8.65 ns (wire_band) bounds
    it, which is +0.9 ms of upside at most.
- **Arena: -0.61.** Under selects, an absorbed strip's domain and image appends execute as dead stores. The credit
  at 4.12 x 0.854 ns a node assumes they disappear.
- **Chain words: 113,746 (census), not 120,843.** -0.04 ms.

## 5. On #3940 head `3e28f5db`

- **The builder.** On #3940 the arena is built by `rank_nodes_from_edges` (`git show
  3e28f5db:src/open/endpoint/out_scratch_flat/retained.rs`, from line 59). It is one L-order domain pass: it emits
  gap and strip nodes by emission id, writes the bucketed image pairs and feeds `Starts`, and an image-gap pass
  follows it.
- **What the fold needs there.** Absorbed strips must not be emitted, so identification has to run before that pass:
  a fill pass, then a probe pass in L order. On this head the probes are random in the table, not monotone.
  - The 37k probe-only lines lose prefetch.
  - The fill traffic is the same as on master.
  - The probe becomes its own pass over all strips.
- **No second ret_start producer.** `Starts` still sees every strip, provided the domain pass still visits all of
  them.
- **Estimate (derived, not replayed).** The inventor's #3940 figure (about 5.0) less the same corrections:
  - mispredicts +1.41;
  - table traffic +0.93 to +1.39;
  - unprefetched probe-only lines +0.7 to +1.0;
  - RLE1, first touch and invariant I +0.5.

  That gives a net of about 0.5-1.5 ms x1, below master's 1.74, with the same verdict.

## 6. Novelty, duplicate, plausibility, uncertainty

- **Recombination: true.** The parts are M1's exact-chain collapse, #3914's tile directory, and a pass reorder with
  selects.
  - `StripTileDir` is a new artefact type, which the inventor registered in types.md. I define none.
  - The fact claimed to make it cheaper, "one sequential u16 store and one validated probe, no merge branch", holds
    for instructions.
  - It fails for memory: the table dirties 48% of its 1,758 lines every block.
- **duplicate_of: none.** b1 is the E2 traffic bound and b2 is rope-deferred word joins; neither is this mechanism.
  The fold itself is c9's in the other climb.
- **Plausibility 0.005** that a body of this shape saves at least 10.58 ms on x1 and held-out together:
  - the dev ceiling is below the bar even as a free fold (8.88);
  - the x1 ceiling clears it only at stale prices.
- **Uncertainty 0.3.**
  - The x1 realistic spans -2.4 (saturated memory) to about +3 (L1 directory, ceiling seal and wire prices).
  - The ceilings move by about +-0.7.
  - No combination changes the verdict.

## 7. Witness

```
cd /home/user/mibz2/research/explorations/paid-inversion-climb/synth/C/scripts
python3 chainfold_nodebuild_check.py captures   # 16 captures, 13 s; writes out/cnb_check.captures.{txt,json}
python3 chainfold_nodebuild_check.py small      # raw-L exhaustive + periodic, 182 s; out/cnb_check.small.{txt,json}
python3 chainfold_nodebuild_check.py bwt        # valid-BWT exhaustive, 155 s; out/cnb_check.bwt.{txt,json}
python3 price_chainfold_check.py                # pricing, < 1 s; out/cnb_check.price.{txt,json}
```

Inputs: the captures per `../../captures/MANIFEST.json` through `captures/load.py`; `research/cost-map/results/block-costs.tsv`;
the M1 census `research/composition-probes/open-strip-chain-precollapse/raw/census_strip_chain.txt`; shipped source
pin `10ffe9de12b6`. Key output lines:

```
x1-b1 ns=3448 links=1312 tile_ok=True miss=0 ... prod=True exact=True/True rows_id=True guard=False init 7786->4681 steps 11215->8685 ... aa_eq=True viol=0 nonlit_id=True lit_union=True
TOTAL x1 ... links=7033 tile_missed=0 lines_fill=6714 lines_probe=6722 lines_table=14064 lines_union=7874 ... removed_lit=4944 lit_merges=4944 ... prod_match=8 ... stock_steps=84488 ... fold_steps=69602 ...
TOTAL dev ... links=5760 tile_missed=0 lines_fill=7846 lines_union=9217 ... removed_lit=4980 lit_merges=4980 ...
SMALL cases=199528 fails=0 with_links=85343 guard=61866 absorbed=18981 ... collisions_shift=97796
BWT cases=146724 fails=0 fold_active=32046 absorbed=60048 guard=665 periodic_texts=212 primary_cases=45856
== x1: INVENTOR (re-typed, this replay): ... gross 8.56/14.06 cost 2.87/1.42 NET 5.69 realistic / 12.63 ceiling
  NET realistic 1.74  ceiling 8.62  (bar 10.58); table and arena lines at 10t saturated: -2.43; gshare mispredict arm: 1.07; without the table (L1 directory): 3.05 / 9.39
  table: dirty 213,208 lines, probe-only 36,837, 1T 0.93 ms, 10t 9.17 ms, +0.141 B/B; ... net +0.081 B/B
== dev: INVENTOR ... NET 4.02 realistic / 9.07 ceiling
  NET realistic 0.55  ceiling 6.07  (bar 10.58); table and arena lines at 10t saturated: -4.62
```

- **Search effort** (not decoder CPU): about 6 minutes of Python across the four commands.
- **Proxies.** The predictors are deterministic proxies, used only as ratios (gshare indices use crc32). The
  callgrind ratios in captures/callgrind.md were not used as times.

## 8. Next action

- **None for this body as a standalone candidate.** Both ceilings are below the bar, so it is not refined further.
- **If the exact-chain fold is reused in a composition** (it is c9's in the other climb), the single most valuable
  refinement is to replace the u16 n/16 table with an L1-resident directory:
  - an n/16-bit start bitmap plus a u16 rank every 512 bits, about 7.3 KiB, cleared each block;
  - a one-entry correction for the possible collision next to p.
- **Then price that directory's own clear, rank and popcount probe.** This removes the +0.081 B/B and the 0.93-1.39
  ms of line traffic, at best 3.05 / 9.39 x1, and is still sub-bar alone.
- **Charge the emission branches with the select shape's +0.59 a strip.**
- **The measurement that would kill or raise the fold's composed value:** a BM8 kernel replay on folded arenas,
  using the elimination kernel bench (bench/kernel_bench `elim.dump`, map/harness.md:95). Its removed-step ratio
  decides 3.48 against 4.26 ms. This is for the native lane, not this build-free check.
