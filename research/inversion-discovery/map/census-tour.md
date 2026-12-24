# Map part "census-tour": tour-side structural census of Open's first-return tour

Status: **FINAL** (2026-12-24). Build-free, analysis only (sa, lcp, T, isa are oracles; nothing here is a
charged mechanism). Scope: all 233 Open Wikidata blocks where vectorised ("C233"); a 12-block sample
spread over m/n for the Python-loop items ("S12": fit 47,120,194,85,5,41; held-out 359,367,305,321,399,387;
m/n 0.072-0.257, chosen at the 0/20/40/60/80/100% m/n quantiles of each half).

## 0. Pins and replay

- Captures: `research/inversion-discovery/data/wikidata/` via `tools/blocks.py` (work branch
  `claude/peaceful-hamilton-f8pwye`, added d71cf65ee9; `open_retained` :98, `tour` :105). Corpus SHA-256
  82f65ace...; master 9792490c. All 233 blocks are single cycles (LOG.md R0): no periodic block is exercised.
- Text = pre-RLE1 T (what the tour emits). RLE1 (12,026 runs) and CRC do not touch tour structure.
- Scripts in `map/census-tour/` (definitions in each docstring); raw outputs in `map/census-tour/out/`:

| script | items | scope | wall |
|---|---|---|---:|
| `census.py IDS [dst]` (`--nolz`) | classes, streaks, twins, maximal bands, P_k, aligned cylinders, co-travel, k-grams, LZ77 (word/band/piece/text) | `out/sample12.jsonl` | 37 s |
| `all233.py out/all233.jsonl`; `agg.py FILE` | the same without LZ77; aggregation | C233 | 85 s |
| `elim.py IDS` | exact replay of Open's elimination, sealed bands, Open-band itinerary LZ77 | C233 `out/elim_{fit,held}.jsonl` (ids in `out/{fit,held}.ids`) | 2 x ~2.5 min |
| `extra.py IDS` | Q/G decomposition, streak run widths, text-LZ77 boundaries, co-travel histograms, band revisits | `out/extra12.jsonl` | 60 s |
| `streaks.py IDS` | identifier content of streaks, P_1 vs thin runs | `out/streaks12.txt` | 10 s |
| `wordcheck.py IDS` | sealed-band word content = forward return word | `out/wordcheck.txt` (1, 47, 387) | 5 s |
| `qcoord.py` | pieces of psiR conjugated to queue coordinates (q-rank -> q-rank) | C233 `out/qcoord.txt` | 10 s (cached) |

`elim.py` reuses `research/explorations/bulk-operation-synthesis/dsl.py` (master): `split_pieces` :63,
`hist_from_pieces` :82, `strips_and_dom_gaps_from_pieces` :133, `build_arena_from_strips_rank` :153, and the
loop of `elim_from_arena` :310-372 (copied; only the O(m x nodes) projection is replaced). **Replay is exact on
233/233 blocks**: steps 2,668,970, final nodes 816,102, sealed bands 827,858, short 262,001, long 106,866 all
equal `research/cost-map/results/block-costs.tsv` per block, and every row satisfies the band map identity below.

## 1. Definitions (exact)

- R = Open's retained rows: rows of maximal L runs of width <= 16, plus p (`blocks.py:98`). m = |R|.
  R-order = row order on R; R-rank a in [0, m). Thin runs = maximal runs of width <= 16 (14,386,587 C233).
- Tour: R sorted by time t = sa[z]; visit j at row z_j, t_0 = 0 (z_0 = p). Forward return word
  W(z_j) = T[t_j .. t_{j+1}) (cyclic), l_j = t_{j+1} - t_j. psiR(z_j) = z_{j+1}. The last byte of W(z) is
  L[psiR(z)]. **This is Open's own attribution**: Open's W_S(x) (induction.md, reversed backward word) equals
  W(LF_R(x)); lengths verified on every row by `elim.py` (l(a) = |node word| + 1, 233/233 blocks), content by
  `wordcheck.py` (W(z) = node word + bucket byte on the first and last row of every node, blocks 1, 47, 387;
  all rows of a node share it because each sealed band lies inside a maximal band).
- Classes: literal l = 1, inline 2..16, long > 16.
- Word equality of R-ranks a < a': l equal and LCP(rotations) >= l, LCP = min lcp over (R[a], R[a']].
- q-rank (queue rank) = order of R by (L byte, row) = Open's per-byte thin queue = order of LF(R) in F.
- **G**: R-rank a -> q-rank of psiR(z_a). **Q**: q-rank -> R-rank. psiR (as R-rank -> R-rank) = Q o G.
- **Maximal band** (P_G): maximal run of R-consecutive a, a+1 with W equal and G(a+1) = G(a) + 1.
  **Sealed (Open) band**: a final node of Open's eliminated IET (top = q-rank, bot = R-rank; eval(top j) =
  bot a iff psiR(z_a) = row of q-rank j) cut at byte-bucket boundaries of the queue (wiring.md:31). Every sealed
  band lies inside one maximal band (checked C233).
- **Piece of psiR in R-order** (task definition, = "twin" run): maximal run of R-consecutive a, a+1 with W
  equal and psiR(a+1) = psiR(a) + 1 in R-rank. P_1 = number of pieces (linear: m - 1 pairs per block).
- **P_k (cylinders of psiR^k)**: pair (a, a+1) unbroken iff the pair is a twin at each of its first k steps
  (then psiR^j(a+1) = psiR^j(a) + 1 for j <= k). P_k = m - #unbroken. P_k^out: unbroken iff psiR^k(a+1) =
  psiR^k(a) + 1 and equal k-visit output (concatenated words, intermediate boundaries free).
- **Aligned non-first**: steps j = 0, k, 2k, ... (< m); the k-cylinder of z_j is non-first if an earlier aligned
  step visited the same k-cylinder. Bytes = k-visit output length of those steps.
- **Co-travel at offset d**: D_d(a) = [psiR(a+d) = psiR(a) + d] and [W(a) = W(a+d)]; at tour step j with
  a = rank(z_j) (pair counted once, at its lower strand), the strands co-travel for the number of consecutive
  steps j, j+1, ... with D_d true (pair (a, a+d) moves to (psiR a, psiR a + d)).
- **LZ77**: greedy longest-previous-factor parse, self-overlap allowed, a new symbol is a 1-symbol phrase,
  per block, on the m-symbol tour sequence (word id / band id / piece id per visit, from visit 0 = p) and on T
  (via oracle sa/lcp in rotation order, LPF capped at n - i; exact for suffix LZ77). Phrase count z.
- **Twin-census convention** (`twins.rs`, branch claude/exciting-shannon-0vsbqx @ e7c6cb45,
  `research/explorations/synth-operation-holes/census/src/bin/twins.rs`): visit word T[t-1 .. t'-1) =
  L[z] + W(z)[:-1] (its `row_at[s] = x_{s+1}`, :64, :95-101), twin = next ranks consecutive and words equal (:106).

## 2. Results

### 2.1 Visit word lengths (C233; n = 209,697,662, m = 26,567,581, n/m = 7.893)

| class | visits | % m | bytes | % n |
|---|---:|---:|---:|---:|
| literal (1 B) | 21,672,913 | 81.58 | 21,672,913 | 10.34 |
| inline (2-16 B) | 3,186,535 | 11.99 | 17,563,701 | 8.38 |
| long (>16 B) | 1,708,133 | 6.43 | 170,461,048 | 81.29 |

l histogram 1..16: 21,672,913 / 860,822 / 525,057 / 287,264 / 280,929 / 339,288 / 120,176 / 194,594 / 98,616 /
40,209 / 79,655 / 52,965 / 29,551 / 107,011 / 130,631 / 39,767; 17-32: 466,392; 33-64: 580,356; >64: 661,385.
Long visits equal the cost map's `long_spells` on 203/233 blocks; 30 blocks exceed it by 1-20 (total +341,
1,708,133 vs 1,707,792; cause not investigated, spelling-side classification).
Distinct return words by content, per block summed: 206,078 (literal 19,097, inline 122,703, long 64,278);
the BRIEF's "distinct words 368,867" = bands_short + bands_long (262,001 + 106,866), i.e. non-literal sealed bands.

### 2.2 Single-literal rows and literal streaks (C233)

- Rows whose return word is a single literal: **21,672,913** (81.58% of m) = rows in literal bands.
- Literal streaks (maximal runs of consecutive literal visits in tour order): 2,459,412, mean 8.81, max 384.
  log2 histogram of lengths: [1] 676,343, [2-3] 534,443, [4-7] 520,259, [8-15] 327,127, [16-31] 109,989,
  **[32-63] 290,723**, [64-127] 485, [128-255] 34, [256+] 9. Non-literal streaks between them: mean 1.99 visits.
- Literal visits in streaks >= s: s=2 96.9%, 4 90.7%, 8 78.6%, 16 63.8%, **32: 11,467,407 = 52.9% of literal
  visits = 43.2% of all visits** (5.47% of bytes), 64: 0.21%.
- What the >= 32 streaks are (S12, `streaks12.txt`): 98.2% of their bytes are identifier characters
  [0-9a-fA-F$-]; 97.6% of streaks are pure identifiers; contexts `"hash":"` (SHA-1) and `"id":"Q...$` (statement
  GUIDs, 36-char UUIDs); length mode 40/41/38/39. Their rows: 65.7% in width-1 L runs; only 21.5% of their bytes
  lie in text-LZ77 phrases >= 8 B; they touch **58.6% of all maximal L runs** (479,346 of 818,480; 61.4% of thin runs).
- Literal order (C233): 21,571,902 R-adjacent literal pairs in one F bucket (= wiring.md:57's population exactly);
  21,653,816 consecutive literal pairs per bucket, **0 descents** of psiR (Lean `psi_m_strictMono_on_literal_bucket`);
  psiR advances by exactly +1 in R-rank on 8,795,958 (40.6%) of them (wiring.md reports 99.4% in q-rank).

### 2.3 Pieces, twins and bands: psiR = Q o G (C233 unless S12)

- Adjacent R pairs: 26,567,348. Forward-word twin breaks **14,353,130** -> **P_1 = 14,353,363 = 0.5403 m**.
- **Typed-hole count reproduced exactly**: in the twins.rs convention, breaks = **16,478,419**; twins.rs prints
  16,478,652 (`results/links-twin-copies.txt:1`) = 16,478,419 + 233, because `twin` has length m and slot m-1 is
  never set (`twins.rs:102-108`). The net 2,125,289 extra breaks come from the one-byte shift: it also demands
  L[z_a] = L[z_{a+1}], a byte that precedes the word. At most 173 pairs break only under Open's forward word
  (target consecutive but word differs), so >= 2,125,289 pairs are twins under the forward word but not under
  the shifted one.
- Causes of the 14,353,130 breaks: word differs 404,913 (1.52% of pairs); target split 14,352,957; word equal but
  target split 13,948,217; target consecutive but word differs 173. **R-adjacent rows have equal forward words
  98.5% of the time; nearly every break is the target-side reorder Q.**
- P_1 vs thin runs: P_1 = 0.9977 x 14,386,587 thin runs. S12: 99.3% of unbroken pairs have both targets in one
  thin run; P_Q = 776,238 = thin runs 781,073 - 4,835, the q-adjacent pairs that pass from one thin run to the
  next same-byte thin run with only thick rows between (Q is otherwise rigid exactly on thin runs);
  P_1 = 779,551; P_G = 31,230.
- **Bands**: maximal 598,260 (= P_G, 0.0225 m); sealed (Open) **827,858** (nodes 816,102; literal 458,991, short
  262,001, long 106,866; mean width 32.09 rows, visit-weighted 397.4). Sealed boundaries inside a maximal band:
  229,598, of which literal 213,994 (918.4/block = wiring.md:31's coalescable population).
- In queue coordinates (q-rank -> q-rank, `qcoord.py`) psiR has 14,417,318 pieces (0.5427 m), vs 14,353,363
  (0.5403 m) in R-coordinates.
- Consequence: the only rigid structure is G (0.6-0.8M pieces, mixed coordinates). Q, the per-byte queue
  reorder, has ~ one piece per thin run; every R-coordinate or q-coordinate composition of psiR inherits it.

### 2.4 P_k, cylinders of psiR^k (C233)

| k | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 16 | 32 | 64 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| P_k (M) | 14.353 | 16.501 | 17.421 | 18.048 | 18.532 | 18.917 | 19.213 | 19.461 | 20.885 | 22.896 | 25.036 |
| P_k / m | 0.540 | 0.621 | 0.656 | 0.679 | 0.698 | 0.712 | 0.723 | 0.733 | 0.786 | 0.862 | 0.942 |

P_k^out differs from P_k by <= 112 at every k (equal-output non-cylinder merges are negligible).
Per block P_1/m ranges 0.44-0.76, P_8/m 0.63-0.98 (S12 table below).

### 2.5 Non-first visits of k-cylinders at k-aligned steps (C233)

| k | aligned steps | non-first | share of aligned (= share of visits) | bytes share of n |
|---|---:|---:|---:|---:|
| 1 | 26,567,581 | 12,214,218 | 0.460 (= 1 - P_1/m) | 0.601 |
| 2 | 13,283,846 | 3,933,168 | 0.296 | 0.301 |
| 3 | 8,855,941 | 2,009,941 | 0.227 | 0.195 |
| 4 | 6,641,980 | 1,180,728 | 0.178 | 0.143 |
| 5 | 5,313,606 | 774,680 | 0.146 | 0.112 |
| 6 | 4,428,029 | 548,028 | 0.124 | 0.092 |
| 7 | 3,795,464 | 400,058 | 0.105 | 0.076 |
| 8 | 3,321,050 | 307,843 | 0.093 | 0.064 |
| 16 | 1,660,579 | 68,229 | 0.041 | 0.024 |
| 32 | 830,348 | 10,611 | 0.013 | 0.007 |
| 64 | 415,235 | 942 | 0.002 | 0.001 |

(k = 1 is no saving: a non-first row of a piece is exactly what Open's band link already gives.) Exact
k-step repetition decays fast: memoising whole k-cylinders reaches at most 9.3% of visits / 6.4% of bytes at
k = 8, before charging the cylinder lookup.

### 2.6 Itinerary structure and LZ77 compressibility

- Tour consecutive visits in the same band: sealed 117,632 (0.44%), maximal 179,954 (0.68%) (C233).
- Distinct k-grams of the sealed-band itinerary (C233): k=2 4,357,686 (0.164 m; 5.26 successor bands per band),
  k=4 0.548 m, k=8 0.694 m. For R-order pieces, distinct k-grams = P_k (each k-cylinder is an interval).
- LZ77 phrase counts (S12, m = 1,429,907, n = 10,799,959):

| sequence | phrases z | z / z_text | visits per phrase | literal (1-symbol) phrases |
|---|---:|---:|---:|---:|
| text T (bytes) | 311,835 | 1 | 4.585 (34.6 B) | - |
| word-id itinerary | 316,685 | 1.016 | 4.515 | 35,222 |
| maximal-band itinerary | 404,327 | 1.297 | 3.537 | 111,198 |
| sealed-band itinerary | 430,433 | 1.380 | 3.322 | - |
| R-order piece itinerary | 897,600 | 2.878 | 1.593 | 848,454 |

C233 sealed-band itinerary: **8,038,255 phrases, 3.305 visits per phrase** (fit 3.265, held-out 3.345).
The band sequence is no more compressible than the text: it carries the text plus 30-38% (routing inside
bands). The piece itinerary is nearly incompressible (94.5% of its phrases are single symbols).
- Band revisits (maximal, S12): median gap between consecutive tour visits of one band 53-190 visits per block;
  16.0% within 16 visits, 31.4% within 64, 62.4% within 256, 78.4% within 1024.

### 2.7 Text-LZ77 boundaries against the tour (S12, oracle parse)

- Phrase starts at a retained row (= a visit start): **85.6%** (267,010 / 311,835; base rate m/n = 13.2%); at an
  L-run head 67.3%, tail 66.0%, either boundary 76.8%; 95.5% of phrases start in distinct visits. The visit
  containing a phrase start is literal 79.2%, inline 8.2%, long 12.5%. z_text / m = 0.218.
- Phrase lengths are bimodal: phrases < 8 B are 78.8% of phrases but 7.1% of bytes (identifier regions);
  >= 64 B: **29,894 phrases (9.6%; 0.0209 m) carry 84.2% of bytes**; >= 256 B: 10,984 (0.0077 m) carry 63.6%;
  >= 1024 B: 240 carry 5.0%.
- Visits lying wholly inside one phrase of length >= q: q = 1 97.8%, 16 47.0%, **64 38.4%**, 256 25.2%.

### 2.8 Co-travel of strands at R-offset d (C233)

| d | steps co-travelling | runs | mean run (visits / B) | mean remaining from a random step (visits / B) | max run | LCP >= W | LCP >= 64 B |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.4597 | 2,147,706 | 5.69 / 58.6 | 30.67 / 152.4 | 5,799 | 0.9962 | 0.318 |
| 2 | 0.3265 | 1,536,548 | 5.65 / 61.5 | 16.28 / 91.6 | 3,951 | 0.9927 | 0.245 |
| 4 | 0.1995 | 1,132,913 | 4.68 / 52.7 | 6.25 / 44.7 | 2,817 | 0.9859 | 0.164 |
| 8 | 0.0741 | 531,531 | 3.70 / 42.4 | 1.57 / 12.2 | 1,061 | 0.9731 | 0.083 |
| 16 | 0.0015 | 40,507 | 1.00 / 16.5 | 0.0015 / 0.025 | 2 | 0.9496 | 0.036 |

Visits in co-travel runs >= 2 / >= 4 / >= 8: d=1 10.99M / 9.97M / 8.64M; d=2 7.80M / 7.05M / 6.18M; d=4 4.61M /
4.08M / 3.51M; d=8 1.61M / 1.39M / 1.19M; d=16 132 / 0 / 0. S12 per-offset steps (d = 1..16): 650,356, 454,670,
351,234, 273,148, ..., d=12 21,632, d=15 3,287, d=16 1,794 (all runs of length 1). Offset is kept only while both
strands land in one thin run (equal words share the last byte c; two thin c rows d apart in R-order lie in one run
unless exactly d-1 other retained rows separate them), so **LIMIT 16 caps co-travel at d <= 15** except by
coincidence (d = 16: 0.15% of steps, all runs of length <= 2). The d=1 run-length distribution is heavy-tailed:
57.6% of runs have length 1, but 5,342 runs (S12) last >= 32 visits.

## 3. S12 per-block table

| block | split | m | m/n | lit % m | long % m | long % B | streak>=32 % m | P_1/m | P_8/m | sealed bands | maximal | text LZ z | visits/z | sealed-band z / text z | piece z / text z | d=1 step |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 47 | fit | 65,112 | 0.0723 | 87.5 | 5.8 | 90.7 | 61.6 | 0.764 | 0.982 | 1,314 | 807 | 19,286 | 3.38 | 1.233 | 2.938 | 0.236 |
| 120 | fit | 91,587 | 0.1018 | 83.2 | 7.1 | 86.2 | 42.5 | 0.541 | 0.726 | 3,464 | 2,396 | 20,859 | 4.39 | 1.391 | 2.731 | 0.459 |
| 194 | fit | 96,509 | 0.1072 | 82.0 | 6.9 | 84.4 | 51.3 | 0.587 | 0.757 | 3,230 | 2,213 | 22,906 | 4.21 | 1.357 | 2.818 | 0.413 |
| 85 | fit | 101,980 | 0.1133 | 77.5 | 7.0 | 80.7 | 40.0 | 0.574 | 0.741 | 3,609 | 2,366 | 23,614 | 4.32 | 1.342 | 2.846 | 0.426 |
| 5 | fit | 118,570 | 0.1317 | 79.0 | 7.0 | 79.7 | 37.9 | 0.444 | 0.625 | 4,556 | 3,329 | 23,050 | 5.14 | 1.437 | 2.649 | 0.556 |
| 41 | fit | 231,600 | 0.2573 | 81.0 | 5.0 | 60.2 | 40.1 | 0.556 | 0.772 | 4,543 | 3,929 | 47,614 | 4.86 | 1.456 | 3.148 | 0.444 |
| 359 | held | 80,037 | 0.0889 | 83.8 | 7.6 | 88.2 | 45.4 | 0.567 | 0.750 | 3,210 | 2,115 | 19,252 | 4.16 | 1.363 | 2.695 | 0.433 |
| 367 | held | 96,705 | 0.1075 | 81.8 | 7.6 | 85.0 | 44.5 | 0.493 | 0.690 | 3,578 | 2,482 | 20,602 | 4.69 | 1.395 | 2.676 | 0.507 |
| 305 | held | 102,494 | 0.1139 | 80.1 | 6.4 | 82.8 | 37.9 | 0.485 | 0.667 | 3,504 | 2,544 | 21,033 | 4.87 | 1.373 | 2.725 | 0.515 |
| 321 | held | 110,695 | 0.1230 | 81.3 | 6.2 | 81.7 | 46.2 | 0.470 | 0.644 | 3,178 | 2,404 | 21,607 | 5.12 | 1.409 | 2.767 | 0.530 |
| 399 | held | 130,337 | 0.1448 | 80.6 | 6.1 | 77.7 | 40.2 | 0.485 | 0.664 | 4,009 | 3,080 | 25,561 | 5.10 | 1.421 | 2.845 | 0.515 |
| 387 | held | 204,281 | 0.2270 | 82.6 | 5.6 | 66.7 | 50.4 | 0.616 | 0.817 | 4,219 | 3,565 | 46,451 | 4.40 | 1.329 | 3.109 | 0.384 |

No fit/held-out divergence in any ratio (C233 sealed-band LZ: fit 3.265, held 3.345 visits/phrase).

## 4. Decision-relevant consequences (derived from the counts above; none is a charged mechanism)

1. **Rigidity lives only in mixed coordinates.** psiR = Q o G with G rigid on 598K (maximal) / 828K (sealed)
   pieces and Q rigid on ~thin runs. In R-coordinates P_k >= P_1 = 0.540 m (P_8 = 0.733 m, P_64 = 0.942 m;
   P_k is non-decreasing in k); in q-coordinates P_1 = 0.543 m. Any doubling, cylinder-memo, interval-power or
   co-travel scheme over R-ranks or q-ranks pays >= ~14.35M pieces per composed step on this corpus; strand
   offsets cannot exceed 15 except by coincidence (LIMIT 16).
2. **The identifier floor.** 43.2% of visits (11.47M) are 1-byte visits inside identifiers (statement GUIDs,
   SHA-1 hashes; 5.5% of bytes; 65.7% of their rows in width-1 L runs: both row neighbours have a different
   L byte); they touch ~59% of L runs (S12). Neither copies (text LZ77 covers only 21.5%
   of those bytes with phrases >= 8 B) nor runs compress them. r = 0.570 m, so r-scaling has 1.75x fewer units
   than m-scaling, not an order of magnitude, and ~0.6 r of the runs (S12) are identifier runs.
3. **The band itinerary has no hidden repetition beyond the text's.** Its LZ77 has 1.30-1.38 x z_text phrases
   (3.3 visits/phrase); its 8-gram complexity is 0.69 m. A band-level grammar of the tour therefore needs a row
   offset at about as many phrase ends as text LZ77 does: same obstruction (BRIEF section 4, #283).
4. **The phrase-end obstruction is concentrated.** Text-LZ77 phrase starts coincide with visit starts 85.6% of
   the time, so phrase-end state is (mostly) an R-rank. Only the >= 64 B phrases matter for bytes: 0.0209 m
   ranks (S12; ~0.56M when scaled to C233, fewer than the 0.83M sealed bands) cover 84.2% of bytes and
   38.4% of visits wholly; >= 256 B: 0.0077 m ranks (~0.20M scaled), 25.2% of visits. A phrase-end-rank
   constructor need only produce these, not z = 0.218 m (label: S12-scaled estimate; not priced here).
5. **Short-range exact repetition only.** Non-first k-cylinder visits fall to 9.3% (k=8), 4.1% (k=16), 0.23%
   (k=64) of visits; twins (d=1) cover 46% of steps but runs average 5.7 visits / 58.6 B. Word equality between
   R-neighbours is nearly free (98.5%); the routing (Q) is the whole obstruction.
6. The twin study's 16.48M breaks used a one-byte-shifted word; with Open's forward word the count is 14.35M
   (13% fewer breaks). Its STOP (bookkeeping 3.2x the chase) is not reversed by this alone.

## 5. Caveats

- S12 items (all LZ77 except the sealed-band itinerary, identifier content, Q/G split, boundary alignment, band
  revisits) are sample counts; C233 text LZ77 was not run (pure-Python LPF ~2 s/block). The per-block ratios
  are stable across fit/held-out and across m/n (table 3).
- No periodic block in the corpus; every definition above uses the single-cycle tour from p.
- LZ77 here is per block on pre-RLE1 T; BRIEF section 4's 42.5 B/phrase is a different window (12 pieces,
  three corpus positions); S12 gives 34.6 B/phrase.
