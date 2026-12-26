# W1 inventor: return-word quotients

Angle `return-word-quotients`, wave W1, UC intermediate campaign. Build-free: every count here is E0 (exact
counts on `tools/blocks.py` captures). Every price comes from the frozen `model/MODEL.md` s2 primitives or from a
cited prior measurement. I ran no timings. The forecasts in s4 are **FROZEN**. They were written before any HELD
split was read, and this inventor never read a HELD split (x1 ord >= 117; distinct ord % 50 == 25). Only TRAIN
(x1 ord < 117) and distinct DEV (ord % 50 == 0) were loaded.

Scripts, raw per-block outputs and aggregates are in `waves/W1/return-word-quotients/` (the "dir" below). s8
lists every witness command.

## 0. Verdict first

- **Quotient walks STOP.** The question was whether a quotient of the return-word code sequence lets the decoder
  produce the code tape with fewer than m dependent events, or with a cheaper constructor. On TRAIN:
  - The band quotient fixes the successor *band* for 9.62% of visits and the successor *row* for 3.23%. Visits
    in coherent bands come in runs of 1.145, so a band-state walk changes state almost every visit.
  - Word-context determinism reaches 66.7% at order 4, but only 29.3% of visits are reusable repeats. Those
    predict codes, not rows; resuming the row walk after a prediction is the closed F2 resume-rank problem.
  - Derived sequences (return words to the most frequent words) are 70.3-99.8% distinct, so there is no level-2
    repetition, and S-adic level 2 and iterated Open stay closed on new evidence.
  - Squaring the successor map coarsens nothing: P2/P1 = 1.149, which is the closure-decay law reproduced
    independently from captures.

  Body B1 (tower-quotient walk) prices at -16.3 ms x1 and B2 (band-edge doubling at construction) at -31.8 ms
  x1. B2 also overflows code space on 13/117 TRAIN and 59/60 DEV blocks. B2f (fanout-1 pairs) prices at -1.3 ms
  x1 and is the closed fanout-1 welding row.
- **One new exact operation survives as a sub-bar composition element: B3, byte-ordered greedy literal pairs fused
  into wiring.**
  - Wiring visits byte buckets in *decreasing* byte value. A literal row u (byte a) whose successor v lies in a
    higher bucket and still carries a plain literal code is rewritten to `pair(a,c) << bits | next(v)`.
  - Because retained ranks are F-sorted, "v already final" is **one compare** (`v > end of bucket a`). There is
    no partition, no bitset, no bit gather, no fitting and no minting.
  - The greedy rule makes the patched set independent (P ∩ next(P) = ∅). The J-walk therefore removes exactly
    |P| visits: **26.83% of TRAIN visits** (per block [24.19%, 29.76%]) and **23.92% on distinct DEV**. The prior
    static A/B partition removed 19.79% / 17.75%.
  - Pairs per block are at most 935 distinct, and a 4,096-code arithmetic pair region fits on every block (worst
    0.62 of `stop` with a 2x base-dictionary margin).
  - Priced constructor first: **net +4.37 ms x1 central, [-8.44, +10.94]** (1.68 ms wall). Sub-bar.
  - Its free ceiling is 12.19 ms x1, about 9.4-11.2% of the destination gap, so B3 is **not a destination
    body**. It lands inside the closed atlas row "literal contraction / pairs / streaks, 1.5-1.9 ms net". The row
    stays closed; B3 is the best exact form of it found so far.

## 1. Inputs read

`README.md` (rules 1-9), `model/MODEL.md` (all of s0-s7 and Corrections), `map/open-route.md` (s0 pricing facts,
s2.5-2.7 wiring, capture, `edited_length`, record/chase, structure table, refusals), `census/base.py`,
`census/bands.py`, `tools/blocks.py`, `model/inputs/pic-DECISION.md`, `model/inputs/pic-map_stops-{a,b,c}.md`
(excerpts), and the prior inversion-discovery campaign (ref `ph`): `MANIFEST.md`, R1 `sadic-grammar`, R1
`literal-streaks` (+ `price_out.txt`), R4 `word-dag`, R7 `pair-quotient-induction`.

I also read:

- `frontier/dead-ends.tsv`, rows 20, 104, 135, 157, 160, 250, 284, 288 and 292;
- `research/composition-probes/packed-pair-walk-l3/RESULTS.md`;
- `docs/journal/2026-12-22-psi-closure-decay.md`, s2, s3, s6 and s7, which is the binding prior for B3;
- frontier evidence searches for return words, derived sequences and jump links.

I used the x1 visit total of 26.57 M from MODEL s1.

## 2. Closure rows and prior STOPs this angle touches (exact assumptions)

| row / STOP | exact binding assumption | touched by | escaped? |
|---|---|---|---|
| induction grammars / S-adic level 2 / RLSLP (MODEL s6; R1 `sadic-grammar`) | pi_R has 0.514 m pieces in self-coordinates. Each removed visit costs >= 0.559 Rauzy steps + 0.559 opens + 0.559 rule reads (LB 3.37 ns) against a 1.433 ns hop saving. The SLP is nearly a tree (repeats 4.3% of m). | derived sequences (s3.4) | No. New evidence *strengthens* the STOP: derived return words are 70-99.8% distinct (s3.4). |
| iterated Open (#104) | Open² has 1.42-1.89x unique words and 1.63-3.10x spelling, and loses even at zero second-level construction. | derived sequences, P2 | No (P2/P1 = 1.149, s3.2) |
| chain fold | per-strip guard mispredicts; free fold 9.06-9.79 | not opened (construction-side; outside quotient walks) | - |
| literal contraction / pairs / streaks (MODEL s6; R1 `literal-streaks`; psi-closure-decay s3, s6) | R1 towers -5.0, H chains -9.5, skipwire K=2 +3.4..+4.9 (bar 8.05). psi-closure-decay s6: a *static* A/B byte partition (190/66 bytes, frozen on blocks 0-116) cuts 19.79%. It costs a wiring increment of 0.242 ns/row (0.088 B-first order and bitset, 0.057 L1 bit-gather classification, 0.097 masked gather and patch) against a post-wiring saving of 0.382 ns/row (chase 1.39 ns x cut, spelling -4.9% of the clock for 19.8% fewer codes). Net 1.5 ms wall. Reopen named: an increment of <= 0.20 ns/row, or a code-scaling spell loop. | B3 | **Partly.** The total byte order raises the cut to 26.83%, and the natural order deletes the 0.088 + 0.057 order/bitset/classification cost the prior named as "the only visible target". In exchange it gathers `edges[v]` for 0.372 m candidates instead of 0.198 m eligible rows. The net improves by ~2 ms x1 over the re-priced A/B control (+2.36, s4.1), but stays inside the closed range. |
| packed-pair-walk-l3 (dead-ends) | Q1 pair-code ceiling 0.81x of the walk. A separate doubling pass costs at least the gather floor of 0.76-1.2 ns/row. "A doubled map must come from construction." | B2, B3 | B3 is fused into wiring (no separate pass); B2 dies on construction (s4.3) |
| psi-closure-decay closure law | Ψ_m² has 16.5 M pieces against Ψ_m's 14.35 M; descent rate grows about 4x per doubling | B2 (band-edge doubling) | No: reproduced (P2/P1 = 1.149) |
| merge unsplit runs / fanout-1 welding | unique words 7.65x, dictionary L2 spill | B2f | No (s4.4) |
| F2 copy parse / resume ranks ("resume ranks are bought by walking") | consumer K 42-47 cycles a record; source discovery 276 ns/copy | word-order-k prediction (s3.1) | No: prediction yields codes, not rows |
| twin copies (#4010), sibling-span tags | per-visit bookkeeping 3.21x the chase; the chase is issue-bound at ~12 instructions a visit | B1 (per-hop band state); lane-local twins (s3.4) | No |
| R4 word-dag | content sharing is a label quotient with no interval form; FT tower about 1 bar at best | word quotient (s3.1) | No |
| R7 pair-quotient-induction | an exact pair quotient yields an identical elimination trace (Lean) | B2/B3 act after elimination, on links, not on induction | not applicable (no induction claim) |
| link entropy / residency; Links -> Output via link decoders | m probes x cheapest 10T probe 17.80 > 15.27 room | B3 reduces probes to 0.732 m but keeps the same probe | B3 does not claim this row's room |

## 3. Invariants derived from captures (E0, x1 TRAIN, 117 blocks; DEV where marked)

TRAIN totals: n 105,298,817; m 13,042,101 (Open retained rows: thin L-runs <= 16 + primary); literal visits
10,692,603 (0.8199); LONG visits 835,689; content-distinct words 98,179; maximal bands 283,568. A sanity check on
block 0 matches the census: 817 words and 2,150 maximal bands.

### 3.1 Quotient determinism of the code sequence (dir `agg_q2.txt`)

The sequence is the band or content-word id of each visit in text order.

- `det` = visits whose context has exactly one successor.
- `rdet` = Σ over deterministic contexts of (count - 1), the repeats a predictor could reuse.
- H = plug-in conditional entropy.

Word ids are content-exact (two 64-bit polynomial hashes plus length). That is the coarsest spelling-preserving
quotient, so its determinism is an upper bound for Open's finer codes.

| quotient | edges | det (share of visits) [per-block range] | rdet | H bits/visit |
|---|---:|---:|---:|---:|
| band, order 1 | 1,640,014 (0.1257 m) | 0.0962 [0.0647, 0.1318] | 0.0851 | 3.372 |
| band, order 2 | 4,590,722 (0.3520 m) | 0.2649 | 0.1906 | 1.946 |
| word, order 1 | 554,217 (0.0425 m) | 0.0522 | 0.0477 | 4.177 |
| word, order 2 | 2,206,416 | 0.1295 | 0.1036 | 3.062 |
| word, order 3 | 5,976,338 | 0.2769 | 0.1853 | 1.596 |
| word, order 4 | 7,722,293 (0.5921 m) | 0.6670 | 0.2934 | 0.463 |
| word, order 8 | 9,326,077 | 0.9571 (overfit: 0.697 m distinct contexts) | 0.2721 | 0.056 |

On literal visits only, band order 1 determines 1.84%, word order 1 0.03% and word order 2 4.97%. Literal-heavy
blocks have nearly no successor determinism at low order.

DEV (distinct, 60 blocks, `agg_q2_dev.txt`) agrees: band order 1 det 0.1130, word order 4 det 0.5938 / rdet
0.2212.

### 3.2 Pieces and closure decay (dir `agg_q2.txt`)

P1 = pieces of next in R-rank space, labelled by word: 7,241,421 = **0.5552 m**. P2 = pieces of next², labelled
by (word, next word): 8,321,446 = **0.6380 m**. P2/P1 = **1.149**. This reproduces psi-closure-decay's
Ψ_m²/Ψ_m = 16.5/14.35 = 1.150 from an independent implementation: squaring the successor map does not coarsen it
in any coordinate this angle can use.

### 3.3 Towers and fanout (dir `agg_q2.txt`, `agg_q3.txt`, `agg_q5.txt`)

- Fanout-1 visits (the band has one successor band): 1,254,648 = 0.0962. Fanout-1 bands: 145,033 = 51.15% of
  bands (small bands).
- Coherent visits (the whole band maps to one translated R-rank interval inside one band, so the successor *row*
  is row + per-band delta): 421,064 = **0.0323** [0.0115, 0.0564]. There are 367,654 maximal runs of coherent
  visits in text order: **1.145 visits per run**.

### 3.4 Derived sequences, k-grams, twins (dir `agg_q2.txt`)

- Durand-style derived sequences (return words, as code strings, to a fixed word):

  | target word | returns | distinct | distinct/returns | mean length |
  |---|---:|---:|---:|---:|
  | most frequent | 702,490 | 501,911 | 0.7145 | 18.5 codes |
  | 2nd | 653,143 | 459,170 | 0.7030 | 20.0 |
  | 3rd | 628,391 | 448,294 | 0.7134 | 20.8 |
  | most frequent LONG word | 69,834 | 69,725 | **0.9984** | 206.8 |

  DEV: 0.6766, 0.6970, 0.7117 and 0.9721. Level-2 words are mostly unique, so a level-2 dictionary would hold
  roughly 0.7 entries per occurrence.
- Distinct 8-grams of the code sequence: 0.6971 m. Distinct 32-grams: 0.8492 m.
- Lane-local twins (an R-neighbour with the same word visited 1..32 or 1..256 visits earlier): 2.04% and 12.45%
  of literal visits.

### 3.5 Construction-time doubling: join size and code space (dir `agg_q3.txt`, `agg_q3_dev.txt`)

These count the work of doubling links during construction.

- Distinct band edges (band, next band) are the pair codes band-pair doubling needs: 1,640,125 = 0.1258 m, 14,018
  a block. Of those, short16 edges (len(word) + len(next word) <= 16) are 0.1039 m and non-literal-literal short16
  edges 0.0263 m.
- Incidences, distinct (band(y), L[y]) over retained y: 1,553,501 = **0.1191 m** (13,278 a block). This is a new
  count. A construction that reads next(y) inside the target band's window in k-order opens 0.119 m windows, not
  P1 = 0.555 m gathers.
- J-walk cut with every eligible row doubled (anchors protected), as a share of visits:

  | variant | cut |
  |---|---:|
  | all rows | 0.4998 |
  | short16 | 0.4522 |
  | literal-literal, any orientation | 0.3839 |
  | fanout-1 bands | 0.0837 |

- Code space (`stop` = 32,767 at 17 bits, 16,383 at 18 bits; TRAIN has 93 blocks at 17 bits, 23 at 18 and 1 at
  16):
  - base + band edges exceeds `stop` on **15/117** blocks (max 1.88x);
  - base + short16 edges exceeds it on **13/117** (max 1.61x);
  - on DEV, both exceed it on **59/60** (max 2.36x / 2.07x).

### 3.6 NEW operation: byte-ordered greedy literal pairs (dir `agg_q4.txt`, `agg_q5.txt`, `agg_q6.txt`, `agg_q6_dev.txt`)

**Definition.** Fix a total order π on bytes and a byte class S (here S64 = the 64 most frequent literal bytes on
TRAIN, which cover 99.70% of literal visits). Wiring processes byte buckets in decreasing π. A literal row u of
byte a ∈ S is *patched* iff all of the following hold:

- its successor v = next(u) is a literal row of byte c ∈ S with π(a) < π(c), so v's bucket is already final;
- v is not one of the 96 anchors;
- v is still **plain**: its final code is the literal byte, so v itself was not patched.

The patched link is `edges[u] = (p0 + 64·cls[a] + cls[c]) << bits | (edges[v] & mask)`, with codes p0..p0+4095
reserved after the sealed dictionary.

**Lemma (greedy = parity).**

1. Patched u implies v unpatched, so P ∩ next(P) = ∅.
2. Every patched row is therefore visited by the J-walk: its predecessor could only skip it by being patched with
   it, which would need u plain.
3. The walk visits exactly m - |P| rows. Anchors are never skipped.
4. Along a maximal text run of k consecutive eligible edges (π strictly increasing, so k <= 255), the greedy rule
   applied from the high-π end takes ceil(k/2) edges, the same as walk parity from the low end.

The script asserts `jw == m - patched` on all 177 blocks.

**Counts.** "cand" means a gather in the compare form; "cut" = |P| / m.

| order π | cand (gathers) | eligible | **cut** | per-block | distinct pairs/blk (mean, max) |
|---|---:|---:|---:|---|---|
| fitted on TRAIN (`pi.json`, needs an availability bitset) | 0.3967 m | 0.3599 m | 0.2737 | [0.2502, 0.3005] | 574, 878 |
| **natural byte value (one compare)** | **0.3722 m** | 0.3511 m | **0.2683** | [0.2419, 0.2976] | 612, 935 |
| reverse byte value (one compare) | 0.4055 m | 0.3361 m | 0.2634 | [0.2390, 0.2939] | 511, 734 |
| prior static A/B partition (psi-closure-decay s6) | 0.198 m eligible | | 0.1979 | | 4,096 reserved |
| DEV, natural | 0.3479 m | 0.3109 m | 0.2392 | [0.2002, 0.2629] | 847, 954 |
| DEV, prior A/B | | | 0.1775 | | |

Code space with the 4,096 pair codes plus 96 anchor aliases (s4.1): **0 blocks over `stop`** on TRAIN and DEV,
even with the base dictionary doubled (worst 0.618 / 0.720 of `stop`). Capping the pairs at S64 loses 0.43% of
eligible pairs (0.9957 kept).

Why the natural order is nearly free to classify: retained ranks are sorted by first byte, so "v's bucket was
wired before bucket a" is exactly `v > last rank of bucket a`, one vector compare per 8 lanes against a broadcast.
The fitted order buys only 0.0054 m more cut and would need the bitset the prior paid 0.088 + 0.057 ns/row for.

### 3.7 RLE1 exposure (dir `agg_q7.txt`)

- Same-byte literal pairs (`aa`, both in S64), which the strict order excludes: 501,400 = 0.0384 of visits. AaBand
  rows are never patched.
- Dead (skipped) rows whose text starts with two equal bytes: 241,450 = 0.0185 of visits. These are rows where an
  RLE1 binary search can start (s4.1, exactness).

## 4. Forecasts (FROZEN 2026-12-26, before any HELD split was read; HELD never read by this inventor)

Prices, from MODEL s2: chase hop 1.10 ns, short-code spell 0.61 ns, realistic removed visit 2.17 ns, L3 gather
4.45 ns, mispredict 3.65 ns, put_inline 5.55 ns. One ns per row is 26.57 ms x1. The wall conversion is 0.385.
`price.py` reproduces every number; its output is `price_out.txt`.

### 4.1 B3 — byte-ordered greedy literal pair links, fused into wiring (`b3-nat`)

1. **Signature.**
   - Input: sealed bands, queues, dictionary (unchanged).
   - Intermediate: links with **pair codes** on the set P (`edges[u] = pair(a,c) << bits | next²(u)`), a
     **4,096-entry arithmetic pair-slot region** in the block dictionary (codes p0 = lens.len() after seal,
     .. p0+4095), and <= 96 **anchor literal-alias codes**.
   - Output: the unchanged 12-lane chase walks the patched links (m - |P| hops), writes m - |P| tape codes, and
     the unchanged emit spells them.
   - New types: none. A pair code is an ordinary short code with a 2-byte slot.
   - Replaces: |P| chase hops and |P| per-code spelling events. It touches wiring (fused patch), capture checks
     (`taken + pairs == m`, mass) and dictionary layout. Arena, eliminate and seal are untouched.
2. **Constructor price (first), ns per m-row, central [lo, hi].**
   - Bucket loop reversal, high byte first (the queues are still read forward inside a bucket), plus `rle_meta`
     ordering: 0.010 [0, 0.030].
   - Availability classification: one compare per 8 lanes, `v > end_a` and `v < m`: 0.005 [0.003, 0.010].
   - Masked gather of `edges[v]` for candidates (0.3722 m), then `c = e >> bits`, `c < 256`, `cls[c]` gather from
     a 256-entry L1 table, arithmetic pair code, and blend. Priced at the prior measured 0.49 ns per gathered lane
     (0.097 / 0.1979, psi-closure-decay s6, i9-anchored replica), -20% / +30%: 0.182 [0.145, 0.238].
   - L2 misses of those gathers, which the VM could not price: 14.6% of gathered lines leave a 256 KiB L2 (prior
     replay). 0.3722 x 0.146 x 4.45 ns / MLP, MLP 4 [8, 1]: 0.060 [0.030, 0.242].
   - Popcount of patched lanes, for the mass check and a cross-check of taken: 0.003 [0.002, 0.005].
   - Anchor aliases: one compare per band against the next anchor in the bucket, 3,553 bands a block: 0.016
     [0.005, 0.030].
   - Per-block pair-slot region fill (4,096 x 17 B from a static template, before `edited_length`): 0.010
     [0.004, 0.020].
   - **Total 0.287 [0.189, 0.575] ns/m-row = 7.62 [5.03, 15.28] ms x1.** With the 1.3x bookkeeping margin:
     9.91.
   - **Assumption A1.** S64 literal bands (mean span ~47 rows) are filled by an AVX2 sub-kernel inside the
     shipped scalar `wire_fwd_edges_aa`, and that plain fill is no slower than the scalar one (any gain
     uncredited). If A1 fails, the scalar form (+12-16 uops per S64 literal row, 0.817 m) costs 19.16 [15.25,
     27.56] ms x1, and the **net is -7.17 [-20.72, +0.72]: stop**.
3. **Consumer price.**
   - The chase kernel is unchanged; the walk takes m - |P| hops.
   - Emit is unchanged per code, and pair codes go through the same 16 B slot copy.
   - Tape: 26.8% fewer codes (upside).
   - Pair slots sit outside L1 for part of the codes (+68 KiB dictionary).
   - The exact taken check: per lane per quantum, compare the <= 32 codes before the stop with the pair range
     and popcount. That is ~4 instructions per 32 hops, 0.2 ms x1.
   - `spell-literal-prefix` (non-default) must stay off: pair codes are >= 256 (prior +11.4% regression with it
     on).
   - Delta +0.2 [-0.5, +1.0] ms x1.
4. **Removed and net.**
   - |P| = 0.2683 x 26.57 M = 7.13 M visits at 1.71 ns (MODEL chase hop + short-code spell) [1.10: spelling
     DRAM-bound at ten workers, MODEL rule 4; 2.17: MODEL realistic].
   - **Removed 12.19 [7.84, 15.47] ms x1.**
   - **Net +4.37 [-8.44, +10.94] ms x1 = 1.68 ms wall.** With the 1.3x margin: +2.08.
   - DEV regime, priced separately: +0.098 [-0.44, +0.32] ns/m-row against TRAIN's +0.172. DEV has 25% L2
     leaves (prior replay) and a 23.92% cut.
   - Control, re-priced with the same per-visit and consumer prices: the prior A/B form nets +2.36 [-1.65,
     +5.48] ms x1.
   - Free ceiling 12.19 ms x1 = 11.2% (single) / 9.4% (composed) of the 108.8-130.1 gap, under 25%, so **not a
     destination body**. **Verdict: sub-bar** (composition element; at c = 0.88, ~3.8).
5. **Traffic.**
   - Per-block working set: +68 KiB pair slots, +1.6 KiB aliases, and about -73 KiB of used page tape (26.8% of
     271 KiB). Net about -5 KiB, so no structure is removed.
   - WS + 0.88 MiB stays above 2 MiB, so **no credited cliff misses**.
   - Uncredited upside: up to -0.14 B/B (tape write and read of 7.13 M codes x 4 B / 209.7 MB) if the tape lines
     were DRAM-resident. **traffic_bb_delta ≈ 0 credited.**
6. **Exactness argument.**
   - (I1) Each link is stored once by the fused band fill; the patch is a blend in the same store.
   - (I2) A link read as `edges[v]` is final: v lies in a higher bucket, already fully wired, and is never
     written again by wiring. The only later writer, an `edited_length` edit, never targets a dead v (see
     below), and a dead v's code is the only one embedded in a pair.
   - (I3) A row is patched only if `edges[v]` holds a literal code < 256, so v is plain. Hence P ∩ next(P) = ∅.
   - (I4) Anchor rows carry alias codes >= 256, so they are never v; the root is anchor 0.
   - The J-walk then emits, in text order, word(x) for unpatched visited x and word(u)·word(v) for u ∈ P. That
     concatenation equals Open's. This is two-step literal elimination with independence from (I3) instead of
     a static partition. **Proof obligation:** state `twoStepLitElim_valid` for an independent set P (the
     shipped Lean has it for `bipartite1Elim` with A ∩ B = ∅). A brute-force check over small alphabets is
     cheap and should precede it.
   - `edited_length`:
     - The links remain (word, continuation) pairs, so `cmp2/cmp3_single_hop` and `locate_at` read correct text
       through J-links.
     - A dead start row is literal and keeps its plain link, so a walk from it rejoins the J-walk after one hop.
       The count byte of a quartet then lands inside a pair word as hit (u, 1), not on the dead row (v, 0).
     - Guard B's checks apply unchanged to a hit (u, 1) in a pair word (a, c): letter a, count byte c.
     - AaBand rows are never patched (strict order).
     - Edits push new dictionary entries exactly as for any row.
   - **Unknowns (source audit):** whether `raw_mass` is summed from links (it needs -|P|) or from bands
     (unaffected), and whether any reader assumes "code < 256 ⇔ literal row". Pair and alias codes violate that.
7. **Malformed-input plan.**
   - Open's refusals are unchanged (`m < 96`, `m > 2^bits`, `n > 900,000`, tape/page caps, `edited_length` caps
     and guards, the code cap).
   - A new guard after seal: if `lens.len() + 4,096 + 96 > stop`, wire plain for this block. 0/177 blocks
     observed; cost 0.
   - The chase refuses unless `taken + pairs == m`, where `pairs` is the number of pair codes the lanes emitted
     (popcount per quantum, consumer price), and the followers form a single cycle.
   - This is *exactly* Open's check for any next, permutation or not. From an anchor, the J-walk follows the same
     path as the plain walk, two steps at a time on pair links. Anchors are never skipped (alias codes), so it
     stops at the same anchor, and each segment's hops + pairs equal the plain walk's hop count. The followers
     are identical.
   - If next is a permutation, |P| from wiring gives the same number: an unanchored cycle of length L holds at
     most floor(L/2) < L patched rows.
   - On any refusal the route clears bands, spelling and `rle_meta` as now, plus the pair region, and falls back
     to the records route at its shipped price.
   - Memory: gathers are masked by `v > end_a && v < m`; `cls` is indexed only by a masked `c < 256`; pair codes
     are < p0 + 4,096 <= `stop` by the guard. B5 review is required for the AVX2 gather kernel.
8. **Closure rows.** See s2, row "literal contraction / pairs / streaks". B3 escapes the prior's binding
   order/bitset/classification cost (0.145 ns/row) and raises the cut 19.79% -> 26.83%. It pays 0.372 m gathers
   instead, and its net remains inside the row's closed 1.5-1.9 ms wall. The row is **not** reopened beyond
   "composition element".
9. **Witness.** `./run_q4.sh && ./run_q5.sh && ./run_q6.sh && ./run_q7.sh && python3 price.py` in the dir, in
   that order (q6 reads `pi.json` and `s64.json`).

### 4.2 B1 — tower-quotient walk (band-state chase with arithmetic resume on coherent bands) (`b1-tower`)

1. **Signature.** The chase carries a per-lane band state. Inside a coherent band, the next row is row +
   delta_band (an add) instead of a link load. Replaces part of the chase's dependent loads.
2. **Constructor.**
   - A `band_of` table (m x u16 = 228 KB, written at construction): 0.10 [0.05, 0.15] ns/row.
   - Coherent-run entry and exit branches: 367,654 x 2.037 runs x1 x 3.65 ns x [1, 2]. A run is 1.145 visits,
     so these are mispredicts.
   - Total 8.12 [4.06, 9.45] ms x1.
3. **Consumer.** Per hop, +3-5 instructions (band lookup, test, select) on an issue-bound ~12-instruction hop
   (sibling-span-tags STOP): 0.33 [0.20, 0.45] ns/visit = +8.77 [5.31, 11.96] ms x1.
4. **Removed.** Coherent visits 0.0323 x 26.57 M = 0.86 M. Each still emits a code, so at most a hop's latency is
   saved, and the chase is MLP- and issue-bound: 0.57 [0.28, 0.94] ms x1. **Net -16.33 [-21.13, -8.43]: stop.**
5. **Traffic.** +228 KB `band_of` per block, worse than the cliff.
6. **Exactness.** Trivially exact if delta and the band extents are exact. **Malformed:** same as Open.
7. **Closure.** Twin/sibling bookkeeping (per-visit state >= the hop), link entropy/residency. Not escaped.
8. **Witness.** `./run_q2.sh && python3 agg_q2.py` (`coh_visits`); `./run_q5.sh` (`coh_runs`).

### 4.3 B2 — band-edge doubling at construction, short16 (`b2-band-edge`)

1. **Signature.** At wiring, each row whose (word, next word) fits 16 B gets `pair(band, next band) << bits |
   next²`. The second read is local to the target band's window in k-order. Replaces up to 45.2% of the hops and
   codes.
2. **Constructor.**
   - Mint one pair code per distinct band edge, 0.1039 m = 2.76 M x1, at 5.55-10 ns (put_inline plus two slot
     reads).
   - Open the 0.1191 m = 3.16 M x1 incidence windows at 4.0-7.6 ns (band_of lookup, window line, mispredict).
   - Compose per row at 0.15-0.25 ns.
   - Handle the in-place hazard (a middle row's plain link is overwritten), which needs a second link array or an
     A/B pass, at 0.2-0.5 ns/row.
   - **Total 52.34 [37.28, 71.58] ms x1.**
3. **Consumer.** As B3.
4. **Removed** 20.55 [13.22, 26.07]. **Net -31.80 [-58.37, -11.21]: stop.** Code space also overflows on 13/117
   TRAIN and 59/60 DEV blocks, which would need fallback to plain wiring and shrink the saving further.
5. **Traffic.** Pair dictionary +11.6 K slots a block (~190 KiB), past L1/L2 for spelling.
6. **Exactness.** J-walk exact (SkipWalk) given a two-array form. **Malformed:** code-space guard -> plain wiring.
7. **Closure.** packed-pair-walk-l3 ("a doubled map must come from construction") and the closure decay. This is
   the construction form, and it dies on per-band-edge minting plus incidence windows.
8. **Witness.** `./run_q3.sh && python3 agg_q3.py`; `./run_dev.sh` for DEV code space.

### 4.4 B2f — fanout-1 pair links (`b2f-fanout1`)

1. **Signature.** Rows of bands with a unique successor band get `pair(word, successor word) | next²`, greedy as
   in B3 (a pair-code range test).
2. **Constructor.**
   - 145,033 fanout-1 bands (295 K x1) minted at 5.55-10 ns.
   - Gather and patch on 0.0962 m rows at 0.45-0.9 ns.
   - Total 3.75 [2.79, 5.26].
3. **Consumer.** The dictionary grows by ~1,240 slots a block (+21 KiB), so inline16 leaves L1 for part of the
   codes: +1.33 [0, 2.66].
4. **Removed.** 0.0837 cut: 3.80 [2.45, 4.83]. **Net -1.28 [-5.47, +2.04]: stop.** This is the closed
   fanout-1 welding row (dictionary spill), reproduced.
5. **Witness.** `./run_q3.sh` (`jw_fan1`), `./run_q5.sh` (`fan1_bands`).

## 5. Decisions

- Quotient-walk family (band, word, derived and tower quotients) **STOP**. No quotient determines successor rows
  for more than 3.23% of visits. Code predictions need resume ranks (F2, closed). Level-2 return words do not
  repeat. Squaring does not coarsen.
- Construction-time doubling of band edges **STOP**. The binding cost is per-band-edge minting (0.104-0.126 m)
  plus incidence windows (0.119 m) against a ceiling of 0.75-0.82 ns/row, and code-space overflow on almost all
  distinct blocks.
- **B3 recorded as a sub-bar composition element.** It is the best exact literal-pair form found: 26.83% cut, one
  compare to classify, arithmetic codes, all blocks fit. It is not checked-worthy on its own (central 4.37 <
  5.9). A checker who composes it must audit A1 (vector literal fill on the direct route) and the
  `raw_mass`/literal-code assumptions in `interval_rle.rs` first.

## 6. Counterevidence and what would change these verdicts

- B3 central uses 1.71 ns per removed visit. MODEL's realistic 2.17 gives +7.65 ms x1 (near-bar). The prior
  replica measured only 0.54 ns of spelling per removed code, and ten-worker spelling may be DRAM-bound (lo 1.10).
  A spelling loop whose per-code cost is not hidden under the write floor would move B3 toward near-bar; that is
  the prior's named reopen condition.
- The L2-miss term (0.060 central) is a model, not a measurement. At MLP 1 the net is negative.
- The fitted π adds only 0.0054 m of cut. A larger alphabet class (all 256 bytes, 32,640 pair codes) does not fit
  `stop` at 18 bits.
- Same-byte pairs (3.84% of visits) are the remaining literal cut. Taking them touches AaBands and RLE1 directly
  and was deliberately excluded.
- The block 0 census sanity check and the P2/P1 agreement with an independent prior implementation (1.149 vs 1.150)
  support the counting code. The `jw == m - |P|` assertion holds on 177/177 blocks.

## 7. Next questions

1. A source audit of `interval_rle.rs:387-710`: is `raw_mass` summed over links or bands, and does any reader
   test "code < 256" as "literal row"? That would decide B3's two unknowns at zero build cost.
2. Does the direct route's scalar `wire_fwd_edges_aa` admit an AVX2 literal-band fill without losing its RLE1
   metadata (assumption A1)? If it does, that fill is a wiring element in its own right.
3. A reject-only VM kernel for B3's fused patch (gathers for 0.372 m candidates). Falsifier: an increment above
   0.46 ns/m-row on the replica anchored as in psi-closure-decay kills B3 outright.
4. Is a pair-aware spell loop (pair codes in a 2-byte fast path, no 16 B slot copy) cheaper per byte? That is the
   only lever that lifts B3's per-visit saving from 1.71 toward 2.17+.
5. Can B3 compose with the A2 separate-page-tape element? Both shrink the tape, but neither is credited traffic
   alone.

## 8. Files and witness commands (all in `waves/W1/return-word-quotients/`)

| file | role |
|---|---|
| `q2.py`, `run_q2.sh`, `agg_q2.py` -> `q2_train.jsonl`, `agg_q2.txt` | quotient determinism, pieces, towers, derived sequences, k-grams, twins (s3.1-3.4). ~3-4 min |
| `q3.py`, `run_q3.sh`, `agg_q3.py` -> `q3_train.jsonl`, `agg_q3.txt` | band edges, incidences, code space, J-walk cuts (s3.5) |
| `run_dev.sh` -> `q2_dev.jsonl`, `q3_dev.jsonl`; `agg_q2_dev.txt`, `agg_q3_dev.txt` via `python3 agg_q2.py q2_dev.jsonl`, `python3 agg_q3.py q3_dev.jsonl` | distinct DEV (ord % 50 == 0) |
| `q4.py`, `run_q4.sh` -> `pi.json`, `q4_train.jsonl`, `agg_q4.txt` | fitted byte order π (TRAIN only) and its parity cut |
| `q5.py`, `run_q5.sh` -> `s64.json`, `q5_train.jsonl`, `agg_q5.txt` | S64 class (TRAIN only), coherent runs, fanout-1 bands |
| `q6.py`, `run_q6.sh`, `agg_q6.py` -> `q6_{train,dev}.jsonl`, `agg_q6.txt`, `agg_q6_dev.txt` | B3 exact greedy construction, three orders, code-space guard (s3.6) |
| `q7.py`, `run_q7.sh` -> `q7_train.jsonl`, `agg_q7.txt` | `aa` pairs and dead `aa`-start rows (s3.7) |
| `price.py` -> `price_out.txt` | every net in s4 |
| `par.sh` | 3-worker runner with per-worker output files (shared-offset writes interleave) |
| `train_ids.txt`, `dev_ids.txt` | 117 TRAIN ids (0..116), 60 DEV ids (0, 50, ..., 2950) |
| `q1.py` | early exploration, superseded by q2 (no number in this file comes from it) |

Full reproduction, from the dir: `./run_q2.sh && python3 agg_q2.py && ./run_q3.sh && python3 agg_q3.py &&
./run_dev.sh && ./run_q4.sh && ./run_q5.sh && ./run_q6.sh && ./run_q7.sh && python3 price.py`.
