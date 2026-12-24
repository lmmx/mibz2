# R2 cut-orbit-bands: Strips->Bands without Rauzy induction (bands and words from backward orbits of cut points)

Status: FINAL (2026-12-24). **Verdict: CONDITIONAL.** It is exact: proved, and checked on all 233 blocks. The charged
body costs 33.86 ms x1 pf against a budget of 39.79, but only if allowances A1-A3 hold, and each of them alone is
decisive. It does not beat Open's floor-priced construction (25.01 ms).

Raw files are in `rounds/R2/cut-orbit-bands/`: `cob.py` (exactness against Open's replay plus oracle words),
`cob_cost.py` (vectorised cost census), `agg233.py`, `price.py`, `block1.jsonl`, `sample8.jsonl`, `all233.?.jsonl`,
`all233-totals.{txt,json}` and `price.txt`.

## Question

Open builds the band structure G: 827,858 sealed bands plus their words. It does this with an arena, right-end
Rauzy elimination and a seal: 8.82 + 29.35 + 9.67 = 47.84 ms x1 pf. The hole is Strips->Bands, with a bar budget of
39.79 ms pf and 42.67 direct (prices.md s2; holes-output.txt:196). Open's own floors are strips 7.79, steps 5.33
and bands 5.92 ns, which come to 25.01 ms.

The question is whether the induced (first-return) map onto R can be read off the discontinuities directly,
without any induction order. Under that premise:
- the band boundaries in R are the landing points of backward orbits of strip cut points;
- each band's word comes from shared thick paths.

**Changed premise relative to tested work.**
- rauzy-census (DE:4/7) varied the elimination order on the same arena.
- #282 (DE:282) composed nested strips before an elimination; it was still an arena plus elimination body.
- R1 sadic-grammar ran Rauzy on pi_R self-coordinates.

Here there is no arena node, no elimination step and no node composition. The Kakutani-Rokhlin tower over R is
unfolded backward from the image gaps. The only precomputed structure is one overlay of strip images with
components.

## Mechanism (exact)

**Notation.**
- Rows are [0,n). psi[j] is the L-row of F-row j, LF = psi^-1, and F[y] = L[psi y]. On every L-run, LF is a
  translation.
- R is the set of rows of maximal L-runs of width <= 16, plus p. A thick run containing p is split at p.
- **Components** are the row-order partition into maximal R-blocks (Open's domain gaps) and strips (thick runs split
  at p).
- **J** = LF(R) = {y : psi y in R} is the exit set. The I-rank is the rank in J in F order.
- **Roots** are maximal blocks of J inside one F bucket, that is, image gaps split at bucket boundaries.

**Backward tower.** A piece is a tuple (F-interval [f,f+w), I-start, depth d, word suffix). Roots are the depth-0
pieces; each root's I-start is the prefix count of J. To process a piece, intersect [f,f+w) with the components in
row order:
- **Overlap [os,oe) with an R-block C: emit a band** with
  - dst = D(C) + os - start(C),
  - I-start = I + os - f,
  - width oe - os,
  - the word suffix, of length d + 1.
- **Overlap with a strip S: a floor.** Its child piece is
  - f' = lfbase(S) + (os - start(S)), one add per crossing,
  - the same width and I-start I + os - f,
  - depth d + 1,
  - with byte(S) prepended to the word.

Bands are the leaves and floors are the internal overlaps. Every LF application is a per-strip LF base plus an
offset.

**How a piece finds its component(s).**
- **Nested strip.** LF(S) lies inside one strip S'; this holds for 628,078 of 755,021 strips, 83.2%, as in #282.
  - The child lies wholly in S', so no search is needed. 61.4% of all pieces are of this kind.
  - Nested strips form a forest of chains. The forest is acyclic for primitive T, because every backward orbit reaches
    p in R.
  - **Chain compression** precomputes, for each nested strip: the chain end N (the first non-nested strip), the
    total offset delta, the chain length (<= 42) and the chain string (<= 42 B; 2,155,078 B x1).
  - A piece that enters a chain jumps to N in one event and pushes the chain string onto its word stack.
- **Non-nested strip.** Its image overlaps span(S) components. The search uses a per-strip sorted cut list.
  - In total there are 352,916 cut entries x1, about 1.5K per block, which is L1 size.
  - The search is 16-ary with a SIMD compare per level (4,385,279 steps x1; a binary search would take
    10,849,882).
- **Roots** take their first component from the same overlay.

**Precomputation.**
1. A stable radix pass by byte puts the strip images in F order.
2. One overlay merge of (strip images and roots, in F order) with (components, in row order) produces 1,843,064
   overlay pieces x1.
3. From that overlay come: spans, nested parents, cut lists, roots' first components and roots' I-starts.

**Order and emission.**
- A depth-first walk starts from the roots in F order and visits children in row order. It emits bands in increasing
  I-start, which is Open's seal order: a piece's I-range is contiguous and its overlaps partition it in order.
- The word stack is written right-to-left by depth, so a band's word is one contiguous slice. Codes follow Open
  exactly:
  - literal (d = 0): code = root byte;
  - inline16 (d = 1..15): one copy of at most 16 B;
  - LONG (d >= 16): hash, 1024-entry probe, copy on miss.
- Eight lanes take contiguous root ranges. Concatenating the lane outputs keeps I order, and the downstream wiring
  `links[dst+i] = code | Q_a[I+i]` is unchanged.

**The task's literal premise: cut traces.**
- A **break source** is an F-boundary b where neither of these holds:
  - **merge**: both rows are in J and in the same bucket;
  - **cont**: neither row is in J, and psi of both lies in one L-run.
- **Trace:** while rows b-1 and b lie in one strip, set b <- LF(b); this is one crossing. Then stop:
  - **landed**, if both rows are in one R-block (a band boundary);
  - **dead**, otherwise.
- x1 counts: 1,272,724 break sources, of which 543,431 are reachable; 283,246 traces landed and 260,185 died. There
  are 8,494,385 crossings, equal to floors - strips on every block.
- Traces yield the band boundaries but not the I-starts or words. Those need the tower anyway, or a forward spelling
  like P8 at 11,244,755 steps. The depth-first tower yields boundaries, I-starts and words together in 9,767,342
  piece events, so it is the realization priced below.

**Sort/merge per level (breadth-first) is rejected at the cost bound.**
- Depth has a median of 691 levels per block and a maximum of 8,692, with about 61 pieces per level. Radix bucket
  overhead (2 passes x 256 per level) therefore exceeds the items.
- Even per item, 9.77M x 2 passes x 2.9 ns = 56.7 ms, which is over 39.79 on its own.

## Exactness

**Law 1 (rigidity and words).** For x in R, let k >= 1 be minimal with psi^k x in R, and let y = psi^(k-1) x in J.
Then:
- x = LF^(k-1) y;
- the rows LF^i y for i < k-1 are thick (minimality);
- because F[LF z] = L[z], W(x) = F[x]...F[psi^(k-1) x] = L[LF^(k-2) y] ... L[y] F[y]. These are the bytes of the
  strips crossed, followed by the terminating byte F[y] = L[Psi_R x].

The tower realizes this. The root holds y. Each strip crossed contributes LF, which is a translation, and prepends
its byte. The piece that meets an R-block at depth k-1 holds x. By induction on depth, all rows of one piece share
the same root, the same strips and a single translation. So each band is a set of R-rows with a constant word and
a constant D->I translation, that is, a piece of Psi_R. LF is a bijection and J is tiled by the roots, so:
- every R-row is in exactly one band (sum of band widths = m);
- every thick row is in exactly one floor (sum of floor widths = n - m).

**Law 2 (band characterisation; cut-orbit form).** Call (u-1,u) a pair.
1. **The three cases.** Take a pair inside one component. Its F-boundary u is exactly one of:
   - merge: both exit into the same root;
   - cont: psi(u-1) and psi(u) are consecutive occurrences of one byte in one run, hence adjacent rows of one strip.
     The run split at p is not an exception: psi(u) = p would put u in J;
   - a break source: the two rows are separated.
2. **The forward pair orbit.** It takes cont steps through strip-interior pairs and ends either at a merge (never
   separated) or at a break source (separated).
3. **Reversal.** Reversing the orbit is exactly the trace (LF through strip interiors), which stops at the first pair
   that is not inside one strip. That pair is either inside an R-block (landed) or straddles two components (dead: no
   strip-interior predecessor).
4. **Bijection.** An R-block pair's forward orbit never passes through another R-block pair, because a cont step
   lands inside a strip. Hence separated R-block pairs correspond one-to-one to landed traces, and separated
   strip-interior pairs to crossings.

Therefore **a sealed band is a maximal interval of an R-block not separated by a landed backward orbit of a cut.**
Equivalently, bands = R-blocks + landed traces and floors = strips + crossings. This is the first-return law for an
IET: the discontinuities of the map induced on R are R's own boundaries plus the backward orbits of the
discontinuities, taken until they first enter R.

**Verified.**
- On all 233 blocks:
  - band tiling, translation and return length against the sa/tour oracle;
  - bands = R-blocks + landed traces, crossings = floors - strips, and sum of floor widths = n - m, per block;
  - band count, plus short and long counts, equal to block-costs.tsv per block.
- On 9 blocks (1, 47, 120, 85, 41, 359, 305, 399, 387):
  - every band word checked byte-for-byte against T;
  - the D-break set identical to a replay of Open's right-end elimination and seal;
  - the cut-trace bands identical to the tower's;
  - forward floors equal to backward overlaps.

**Counterexample to the stronger reading.** The bands are Open's partition, not the coarsest constant
(translation, word) partition. On block 1, 1,054 boundaries are coalescable (elim.py's count). On the 8-block sample,
7,070 of 27,872 band boundaries are. These are pairs that separate and later re-join, or D-adjacent rows across
R-blocks. Wiring accepts any refinement (SameFuncView: only m, flip.eval and wordAt matter;
`listBandMaps_mergeCoherentBands`). The cuts in the law must therefore be the break sources, not "true"
discontinuities.

**Primary row.**
- p is in R as a singleton R-block between the two strips of its run.
- LF(p) is in J, so LF(p) and LF(p)+1 are break sources.
- The mark is D(p), as in Open.
- Checked on the 7 blocks whose p lies inside a thick run: 54, 63, 101, 216, 231, 303 and 415.

**Periodic blocks.**
- Apply the R1 Q1 contract first: g = gcd of maximal run widths; if g > 1, reduce. None of the 233 blocks is
  periodic.
- After reduction T is primitive, since if gcd = 1 then T is primitive. LF is then a single n-cycle through p in R,
  so every root's orbit reaches R and the depth is < n - m.
- Guard: abort to the existing fallback if the running sum of floor widths would exceed n - m. This guard is exact
  for valid input.

**RLE1 and CRC.** The body writes Bands only: pre-RLE1 words of T and codes identical in kind to Open's. RLE1 seams
and CRC are settled downstream, unchanged.

**Malformed input.**
- origPtr >= n is rejected upstream, as now.
- A tower that overflows or does not terminate falls back.
- LONG bytes before dedup are at most 70,495 per block (maximum over 233), under the 512 KiB tape limit.
- Per-block tables fit u16 indices: at most 9,162 components, depth at most 8,692.

## Counts

All 233 blocks, vectorised, 26.7 s in 4 chunks: `cob_cost.py k/4`. Exactness ran on 9 blocks with `cob.py`. The
oracles sa and tour are used only for checking.

| quantity (x1) | value | note |
|---|---:|---|
| strips / R-blocks / components / roots | 755,021 / 544,612 / 1,299,633 / 517,936 | components at most 9,162 per block |
| **pieces (tower nodes) = roots + floors** | **9,767,342** | 3.660 x Open steps 2,668,970 |
| **floors** | **9,249,406** | 3.466 x steps (per-block min 1.994, median 3.49, max 7.745); 0.823 x P8 steps |
| bands (literal / short / long) | 827,858 (458,991 / 262,001 / 106,866) | equal to Open per block and per class |
| nested pieces (no lookup) | 5,993,289 (61.4%) | |
| non-root searches | 3,256,117 | mean span 31.1; span <= 2: 1,181,333; > 16: 1,114,871; max 707 |
| 16-ary / binary search steps | 4,385,279 / 10,849,882 | over 352,916 image cut entries (about 1.5K per block) |
| chain entries (jumps) | 2,266,087 | 2.64 nested floors skipped per jump; chain length <= 42 |
| **compressed events** (roots + searches + jumps) | **6,040,140** | 2.263 x Open steps |
| multi-overlap pieces / overlaps | 204,021 / 513,943 | 309,922 extra children |
| overlay merge pieces | 1,843,064 | 1,107,937 strip-image + 735,127 root overlaps |
| break sources / reachable / landed / dead | 1,272,724 / 543,431 / 283,246 / 260,185 | crossings 8,494,385 (5,365,211 in nested strips) |
| band word bytes; sum(w_B - 1) | 12,072,613; **11,244,755 = 0.423 m** | equal to P8's step count, exact x1 |
| long bytes / distinct long bytes / distinct words | 10,244,526 / 6,850,618 / 206,078 (7,517,185 B) | Open tape put_bytes 32,908,218 |
| depth | median 691, max 8,692 per block | floors at depth >= 16 / 64 / 256: 7.09M / 4.55M / 1.30M |

**Sharing.** The tower shares only 17.7% of per-band spelling steps (9.25M vs 11.24M), because two paths share only
when they have the same root and strip ancestry. A content-level suffix trie would share about 50% (8-block sample:
184,834 nodes vs 368,904 band floors), but it needs the words first.

**Block 1.** strips 3,448, components 5,689, roots 2,157, floors 39,222 vs 11,215 steps, bands 3,204 (equal to
Open), maximum depth 894.

**For the principal.** P8's six blocks reproduce sum(w_B - 1) to within 7 steps: for example 35,865 vs 35,858 on
block 47. The pooled x1 figure of 14.7M (0.553 m) overstates the exact 11,244,755 (0.423 m). At P8's own prices,
P8 becomes 23.7-26.9 ms, not 27.7-31.9.

## Charged budget (x1 pf; 10T prices; prices.md s4 rows unless noted; `price.py` -> `price.txt`)

**Tier B, charged: every operation at the cheapest justified primitive.**

| op | count x1 | ns | ms | price row |
|---|---:|---:|---:|---|
| strips bucketed by byte (F order of images) | 755,021 | 4.1 | 3.10 | radix_pass_8b i9p:5111-5118 |
| component records, row order, D-starts | 1,299,633 | 0.52 | 0.68 | word_copy_le16 i9p:4975 [A5] |
| overlay merge (images + roots vs components) | 1,843,064 | 2.9 | 5.34 | radix_pass_4b i9p:5111-5118 [A2] |
| nested-chain compression (memo hop + string) | 628,078 | 3.91 + 1.02 | 3.10 | rand_hop_l2_128k i9p:4912; word_copy_le64_avx2 i9p:4996-5004 |
| **setup** | | | **12.21** | |
| compressed events (8 interleaved lanes) | 6,040,140 | 1.33 | 8.03 | rand_hop_mlp_open_l2 i9p:4961 [A1] |
| chain-string pushes | 2,266,087 | 0.52 | 1.18 | word_copy_le16 i9p:4975 |
| 16-ary SIMD image-search steps | 4,385,279 | 0.67 | 2.94 | rand_hop_mlp_open_l1 i9p:4954 [A3] |
| extra split children (stack) | 309,922 | 0.67 | 0.21 | rand_hop_mlp_open_l1 i9p:4954 |
| mispredicts: band ends 827,858 + splits 204,021 + span > 16 1,114,871 | 2,146,750 | 3.65 | 7.84 | branch_miss i9p:5146 [A4] |
| **walk** | | | **20.19** | |
| band records (I order) / inline16 words | 827,858 / 262,001 | 0.52 | 0.57 | word_copy_le16 i9p:4975 |
| LONG: hash bytes / probe / compare+copy bytes | 10.24M B / 106,866 / 10.24M B | 0.0624 / 0.67 / 0.017 | 0.88 | crc_pclmul s5, 1T only [A6]; i9p:4954; i9p:4989 |
| **bands** | | | **1.45** | |
| **Tier B total** | | | **33.86** | vs 39.79 pf: margin 5.93 (0.74 bar); vs 42.67 direct: 8.81 |

**Sensitivities.** Each of these alone breaks the budget or nearly does:
- binary search instead of 16-ary: 38.19;
- merge at interval_isect 7.4 (i9p:5089, VM-derived): 42.15;
- walk tables in L3 (rand_hop_mlp_open_l3 4.45): 52.70;
- one mispredict per event (7,072,019): 51.84.

Inside the budget, the walk allowance is 26.13 ms, which is **4.33 ns per compressed event = 2.67 ns per piece**,
all-in.

**Tier A, P8's convention** (one hop per step, table at the strip floor, finish at the seal floor), for a
like-for-like comparison with P8:
- tower: 9,767,342 x 1.33 + 755,021 x 7.79 + 827,858 x 5.92 = **23.77 ms** (24.78 at the chase-stage 1.433, i9f:56-58);
- P8 with the exact x1 steps 11,244,755: 25.74 (26.90).

**Tier C, conservative:**

| part | basis | ms |
|---|---|---:|
| setup | arena stage price, plus merge at interval_isect, plus chains | 8.82 + 13.64 + 3.10 |
| walk | events single-lane dependent at rand_hop_l2_128k 3.91 | 23.62 |
| | chain pushes | 1.18 |
| | binary steps at rand_hop_l1_32k 1.024 (i9p:4905) | 11.11 |
| | one mispredict per event + band + split | 25.81 |
| bands | seal stage price | 9.67 |
| **Tier C total** | | **96.94** |

**Conditional allowances** (labelled):
- **A1:** eight depth-first lanes over contiguous root ranges reach the MLP L2 price per event. This needs the walk
  tables in the i9's 256 KiB L2: about 16 B x at most 9,162 components, plus chain records, cut lists and word
  stacks, an estimated 110-170 KB.
- **A2:** a branchless overlay merge costs one 4-bit radix pass per output piece.
- **A3:** 16-ary SIMD search levels on L1-resident cut lists cost one L1 MLP gather each.
- **A4:** nested and non-nested floors are made uniform (non-nested strips get a trivial chain), so only three
  data-dependent exits mispredict, once each. This is a model, not a measurement. #282 lost on exactly this (2.57x
  mispredictions).
- **A5:** a sequential record write is one <= 16 B copy.
- **A6:** LONG hashing uses the 1T catalogue per-byte price (there is no 10T row).

**Comparison with Open.**
- At its stale stage prices Open costs 47.84, so Tier B would save 13.98 ms x1, 5.93 beyond the bar.
- At Open's floors (5.88 + 14.23 + 4.90 = 25.01 ms), Open's elimination beats Tier B by 8.85 ms. The tower only
  reaches parity under the P8 convention (23.77).
- Structurally, the tower runs 3.47x as many floors as Rauzy steps (2.26x as many events after compression), because
  it does not compose nodes. Elimination's composition is exactly the shared-floor saving that the tower re-walks.
- What the tower has that P8 lacks is deterministic backward nesting. It makes 61.4% of pieces lookup-free and allows
  chain jumps. Forward steps (P8) must look up their F-piece at every step.

## Verdict

**CONDITIONAL.**
- **Exactness** is proved and checked on 233/233 blocks; the bands equal Open's bands.
- **Decisive counts** at x1: pieces 9,767,342; compressed events 6,040,140; 16-ary search steps 4,385,279; overlay
  merge 1,843,064.
- **Tier B** costs 33.86 ms, against Strips->Bands 39.79 pf, but only under A1-A4, and A1, A2 and A3 are each
  individually decisive.
- It does not beat Open's floors (25.01).
- Against P8 under the same convention it is 2.0 ms cheaper (23.77 vs 25.74).

**Single most informative next step.** A native A/B in harness/src/bin/lane.rs:
- Compare the tower walk (8 lanes, nested-chain jumps, 16-ary image search, branch-free emit) with P8's `fsim`.
- Use the 12 map blocks, timing the overlay merge and the walk separately with mispredict counters.
- Keep the tower only if both of these hold:
  - the walk is <= 26.1 ms x1 (4.33 ns per compressed event);
  - the merge is <= 2.9 ns per overlay piece.
- Prefer it to `fsim` only if its measured walk beats `fsim`'s measured ns x 11,244,755 steps.

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands
python3 cob.py 1 > block1.jsonl                                # exactness vs Open replay + words (0.7 s)
python3 cob.py 47 120 85 41 359 305 399 387 > sample8.jsonl    # 8 blocks, 6.2 s
for k in 0 1 2 3; do python3 cob_cost.py $k/4 > all233.$k.jsonl; done   # 233 blocks, ~27 s
python3 agg233.py > all233-totals.txt                          # also writes all233-totals.json
python3 price.py > price.txt                                   # tiers A/B/C
```
