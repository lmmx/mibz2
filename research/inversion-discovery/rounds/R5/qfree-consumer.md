# R5 qfree-consumer: a consumer that needs no thin queue (Q-free wiring or a Q-free chase)

Status: **FINAL (2026-12-24). Verdict: STOP for both consumers at the cost bound, with exact ceilings below the bar.**
(A) inverse-G wiring is the cheaper one: +0.3 to +2.6 ms only under a CONDITIONAL MTF-side strip-rank allowance, -9.0 ms
without it, ceiling 6.38 ms (0.79 bar). (B) the Q-free chase loses 24.8 to 79.6 ms, ceiling 6.65 ms (0.83 bar) only if its
chase cost no more than Open's, which the residency model contradicts. Build-free: Python 3 + numpy on the captures,
with sa/isa/lf/lcp used as counting oracles only, plus one core-Lean file. Raw outputs are in `rounds/R5/qfree-consumer/`.

## Question
The R3 pass1-without-arena check names the only route by which Pass 1 shrinks: a consumer that needs no per-retained-row
queue Q_a (the D-ranks of every retained row), and that pays to acquire the rows it no longer links. Thin-queue stores are
12.37 of the 21.86 ms bottom-up Pass 1, and wiring is 8.99 ms (0.2212 ns/row + 3.76 ns/band, map/prices.md s3).

The task: price exactly two consumers, then decide.
- **(A) inverse-G wiring.** Write next[G^-1(i)] in a second thin pass, through per-byte cursors over band records in
  (c, isucc) order.
- **(B) a Q-free chase.** Walk a row-level balanced move structure over all r runs, with no D-ranks, no Q and no wiring.

For each: which is cheaper, whether either clears 8.05 ms on Runs->Output, the band runs per byte, and the table sizes.

## Mechanism or bound (exact)

### M0. The identity both consumers must realise, and a duality
Open's links are links = Q o G (map/open-structure 1.6 and 2):
- G is the band IET from D-ranks to the I-rank of the successor, rigid on bands;
- Q maps I-ranks to D-ranks and is rigid only on thin runs.

A Q-free consumer drops the **array** Q, not the **map**: it must still apply Q o G at every retained row. The pieces
of Q o G are the (band ∩ thin run) intersections.
- (A) writes one store segment per piece.
- (B) needs one table entry per piece: a maximal translation-and-word piece of psiR in row coordinates.

**These are the same pieces.** On every one of the 23 blocks, B2 entries = (A) store segments, block by block. On the
16 fresh blocks both are 1,006,406, and the oracle-minimal translation-plus-word count is also 1,006,406. At x1 this is
about **14,442,079 = 1.00386 x thin runs = 0.5436 m** (census-tour's P_1 = 0.5403 m is the same rigidity in R-rank
coordinates). The Q array is just the row-granular encoding (2 B/row) of these pieces. Removing it removes the
indirection, but not the per-piece work.

### M1. (A) inverse-G wiring

**Law.** For a retained row x with I-rank i = I(x) and D-rank Q(i) = D(x), let z = psiR^-1(x). Then G(D(z)) = i, so
G^-1(i) = D(z), and writing next[G^-1(i)] := code(band of D(z)) | D(x) writes Open's links[D(z)].

**Order.** Thin rows of byte c arrive in L order, which is increasing I-rank within bucket c. The bands of bucket c tile
[base_c, base_c + thin_c) in I order. One forward cursor per byte therefore suffices, and it never backtracks.

**1b loop.** For each thin entry (byte c, D-start d, width w), with per-byte state (dst, remaining, code) of the current
band of bucket c:
- store w links (code << bits) | (d + j) at dst + off;
- if w > remaining, split the entry (a straddle) and advance to the next band of bucket c;
- m += w.

Two details of the store:
- A blind 16-wide store is safe only if at least 16 positions remain in the band, which holds for 78.1% of segments.
  Otherwise a masked store is needed: spilling past the band end would overwrite links of a D-adjacent band of another
  bucket that may already be written.
- The primary, when it splits a thick run, is one extra entry at row p, and mark = D(p).

**Two realisations.**
- **(A1):** Pass 1a keeps a thin pass for counts and strip tb, then construction, then 1b.
- **(A2):** strips and their ranks rank_c(pos_s) come from the MTF front, so 1b is the only thin pass.
  - The MTF front already keeps `counts[256]` per record (src/runs.rs:152).
  - `split-flatq` (SplitMtf) already moved the LIMIT-16 split into MTF. It read back STOP for missing the 3% gate
    (Wikidata x4 +1.2%, #3800), not for regressing.
  - So A2's allowance is CONDITIONAL, and any gain from it belongs to that mechanism, not to (A).

**(c, isucc) order.**
- From Open's seal it is free: the seal walks live nodes in I order, bucket by bucket (open-structure 1.5), and wiring
  already consumes bands in that order.
- From P8 (row-order bands): bands tile the I axis, so the next band of bucket c starts at isucc + w. A head[isucc]
  scatter plus one load per band gives the order without a sort.

**Dependency.** 1b needs the complete band list, so it runs after the seal, exactly as wiring does.
- A1 keeps the chain Pass 1a -> construct -> 1b.
- A2 shortens the pre-construction chain to MTF -> construct.
- The 140 KB/block record stream must stay resident until 1b.

### M2. (B) Q-free chase in row coordinates

**Pieces.** These are the F-images of all maximal L runs, in F order (stable by byte), with f_k = C[c] + rank. The
primary's thick run is split into [s,p), {p} and [p+1,s+w), as Open does.
- **Literal visit:** x in R lies in a thin piece k, so x' = pos_k + (x - f_k) and the byte is c_k.
- **Non-literal visit:** x lies in a thick first piece, and non-literal bands lie inside one first piece.

**Variants.**
- **B1:** the r-piece table, plus a band list per thick piece, plus a terminal thin-piece step (y = LF(psiR x)). This is
  dominated: 66.2% of non-literal visits fall in first pieces holding at least 16 bands, so B1 needs a band search per
  visit. Its band-terminal intervals also need balancing (19.1% have at least 4 interior starts).
- **B2:** the entries of psiR in row coordinates. Literal entries are thin pieces. Non-literal entries are
  (band, terminal thin run) pairs, 0.109 per thin run. Each entry is one translation x -> x'.
- **Window:** the entry containing x' is found from ptr_e within 4 records once images hold at most 3 interior entry
  starts. Balancing uses the P9.3 rule (cut at every third interior start, cascade).

**Build, charged.** Placement of thin pieces (per-byte cursor, one record per thin run), non-literal entries, compaction
into row order, pointers (directory fill plus window lookup), balancing, and window inlining (32 B record variant).

### M3. Bounds (the decision)

**(A) ceiling.** Per thin entry, 1b contains Pass 1's thin-path skeleton:
- record decode;
- class test;
- per-byte state load and store;
- at least one vector store;
- m += w.

1b also pays one cursor transition per band, because G^-1 has at least 597,858 translation pieces x1 and the code
changes at every band. Open's replaced span is the thin path + wiring rows + wiring bands + Q zero-fill + push_slow.
Therefore

**saving(A) <= wiring rows 5.88 + zero-fill 0.35 + push_slow 0.15 = 6.38 ms = 0.79 bar**

The band term cancels for any band price. With i9p wire_row 0.214 the ceiling is 6.19 ms. The ceiling assumes:
- 1b's extra uops are free (code OR, second vector, remaining test, masked tail);
- the MTF snapshot is free;
- the record re-read is free.

**(B) ceiling.** Placement of thin pieces is the same skeleton as Pass 1's thin path, so it saves nothing there. Assume
the chase costs no more than Open's, and entries, compaction and balancing are free. Even then, pointers cost at least a
5-uop directory lookup per entry (14.57M x1), so

**saving(B) <= 21.87 - 12.37 - 2.85 = 6.65 ms = 0.83 bar**

With the best layout's modelled chase penalty (8 B records, +0.113 L2 misses per visit), the bound is -2.72 ms.

## Exactness
- **Law, in Lean** (`InverseWiring.lean`, core Lean 4.37.1, checked with no output). Three theorems:
  - `inverse_wiring_law`: if Ginv is a left inverse of G and next (Ginv i) = (code (Ginv i), Q i) for all i, then
    next d = (code d, Q (G d)) for every d.
  - `cursor_monotone`: the band index of a slot, counted as band starts <= slot, is monotone, so one forward cursor per
    byte suffices.
  - `cursor_bounded`: cursor advances per bucket are at most its band starts.
- **Numerical checks, 23 blocks.** These are 16 fresh blocks (fit 12 41 87 141 7 65 112 186; held-out 229 274 323 384 252
  297 351 409) and the 7 blocks with p inside a thick run (54 63 101 216 231 303 415).
  - bands, bands_short, bands_long and m equal block-costs.tsv on 23/23. The rule is row-adjacent, equal word length,
    no L-run head on the younger path at steps 1..w-1, same terminating bucket: P8's rule plus the bucket cut.
  - G(d+1) = G(d)+1 inside every band.
  - Bands tile the I axis.
  - G^-1 is one translation per band.
  - The 1b law Ginv[I(x)] = D(psiR^-1 x) holds on every retained row.
  - Every thin entry is I-consecutive.
  - (B): f_k == lf[pos_k], the literal law, and one translation per B2 entry are asserted on all rows. Windows are at
    most 3 steps after balancing (asserted). Non-literal bands lie in one thick first piece on 23/23.
- **Counterexample** to "bands lie inside one first piece" for literal bands: 27,399 literal bands on the 16 blocks span
  several thin images. This does not matter, because literal visits use thin pieces.
- **Primary:**
  - (A) adds one entry at row p when p splits a thick run. thin_entries = thin_runs + 1 on all 7 such blocks.
  - (B) splits the run: pieces = runs + 2, or + 1 on block 54, where p ends its run.
  - The chase starts at piece(p) and must return to p after exactly m visits, as Open's taken == m check does.
- **Periodic blocks:** the R1 Q1 gcd contract runs first, unchanged (all 233 blocks are primitive).
- **RLE1 and CRC:** (A) writes Open's links bit for bit, so chase, spell and settle are unchanged. (B) emits the same tour
  words. RLE1 seams and CRC are downstream and untouched.
- **Malformed input:**
  - bad origPtr is rejected first;
  - non-injective records take `maximal()` as today;
  - construction failure (tape overflow) takes the generic fallback from runs, which needs no Q;
  - (B) must reject a tour that does not close after m visits.

## Counts
Commands are in Replay. Outputs: `qfa_8a/8b.jsonl`, `qfa_ptick7.jsonl`, `qfb_8a/8b.jsonl`, `qfb_ptick7.jsonl`, `agg_16.txt`
and `band_runs_per_byte.tsv`. x1 = pooled 16-block ratio x x1 unit (thin runs 14,386,587; bands 827,858; m 26,567,581).

**(A), 16 fresh blocks**

| quantity | 16 blocks | ratio | x1 |
|---|---:|---:|---:|
| thin entries (thin runs; + p if it splits a thick run) | 1,002,539 | 1 / thin run | 14,386,587 |
| records re-read by 1b (2 B each) | | | 16,320,934 |
| straddles (band start inside a thin entry) | 3,867 | 0.00386 | 55,492 |
| store segments = entries + straddles | 1,006,406 | 1.00386 | 14,442,079 |
| segments blind-16-safe / blind-8-safe | 782,794 / 845,761 | 0.781 / 0.844 | 11.23M / 12.14M |
| bands (= Open) / band-final segments | 59,980 | | 827,858 |
| cursor transitions inside a bucket | 58,597 | 0.977 / band | 808,770 |
| D-contiguous transitions (literal-literal) | 16,664 (15,550) | 0.278 (0.259) | 230,000 (214,625) |
| **band runs** (maximal D-contiguous write segments per byte stream) | **43,316** | 0.722 / band | **597,858** (x1 estimate; census-tour maximal bands P_G = 598,260) |

Band-run shape:
- Rows per segment 1.849, per band 31.02, per band run 42.96.
- Band-run rows p10/p50/p90/p99: 1 / 13 / 87.5 / 473.5.
- Thin segments per band run: 1 in 34.3% of runs, more than 16 in 18.8%, mean 23.2.

**Band runs per byte.** Active bytes per block: 86.4. Per (block, byte): mean 31.3, p50 8, p90 96, p99 198, max 335.

| byte | runs | bands | | byte | runs | bands |
|---|---:|---:|---|---|---:|---:|
| '0' | 3,161 | 4,327 | | '3' | 1,859 | 2,648 |
| '"' | 2,955 | 3,121 | | '2' | 1,825 | 2,641 |
| '1' | 1,998 | 2,896 | | ':' | 1,747 | 1,948 |
| 'e' | 1,892 | 2,855 | | '6' | 1,482 | 2,267 |
| '4' | 1,880 | 2,790 | | | | |

All 104 active bytes are in `band_runs_per_byte.tsv`, and the per-block 256-arrays in `qfa_*.jsonl`.

**Scatter pattern, LRU model** (64 B lines, 32 KiB 8-way L1 and 256 KiB 4-way L2, i9-like). Link-write L2 misses are
121,020 in Open's wiring order against 122,060 in 1b's interleaved L-order. There are 116,308 link lines, so 1b costs
+0.86% (L1: +2.5%). Including the auxiliary streams (Open: Q reads and band records; 1b: record re-read and band records),
1b has 176,274 misses against 197,169 (-10.6%, no Q). The 256-stream interleaving is not a cost driver.

**(B), 16 fresh blocks**

| quantity | value |
|---|---|
| r pieces (= maximal runs; + 2 per thick-primary block) | 1,056,706: thin 94.9%, thick 5.1% |
| balanced pieces, all images (what P8 over this table needs) | 1.0474 r (5.6 rounds, max 6) |
| balanced pieces, thin images only (B1 chase) | 1.0062 r (2 rounds) |
| interior F starts in thin images | 0: 91.8%; >= 4: 0.40% |
| interior F starts in thick images | 0: 68.3%; >= 4: 9.55%; mean 2.18 |
| visits | literal 80.91%, non-literal 19.09% |
| thick pieces by non-literal bands held | none: 86.3%; >= 16: 0.57% |
| non-literal visits by first-piece band count (B1 search) | 1 band: 14.6%; >= 16 bands: 66.2% |
| B2 entries (literal / non-literal) | 1,006,406 (89.1% / 10.9%) = (A) segments; minimal pieces 1,006,406 |
| B2 balanced | 1.0091x (3 rounds) -> x1 14,573,584 = 0.546 m |
| B2 window steps after balancing (0, 1, 2, 3) | 87.4%, 9.5%, 2.6%, 0.5% |

**Table sizes and i9 residency**

| layout | bytes / Open links (pooled) | per block mean (233-block est.) | max block | 10 threads |
|---|---:|---:|---:|---:|
| Open links (m x 4 B, block-costs m) | 1 | 456 KB (p50 408, p90 676) | 926 KB | 4.35 MiB |
| B2, 8 B packed | 1.092 | 498 KB | 1,011 KB | 4.75 MiB |
| B2, 12 B | 1.637 | 747 KB | 1,517 KB | 7.12 MiB (max x10: 14.47) |
| B2, 16 B | 2.183 | 996 KB | 2,022 KB | 9.50 MiB |
| B2, 32 B window-inlined | 4.366 | 1.99 MB | 4.04 MB | 18.99 MiB (max x10: 38.57) |

Every layout exceeds the 256 KiB L2. The inlined one fills the 20 MiB L3 at 10 threads.

Per block on the 16 blocks (KB): links 355-926, B2@12 567-1,564, B1@12 628-1,627. The P8 table over these pieces is
636-1,653 KB at 12 B, against 186 KB for P10's window table.

**Chase LRU** (tour order, table accesses only):

| layout | L2 misses per visit | L1 misses per visit |
|---|---:|---:|
| Open | 0.290 | 0.679 |
| B2@8 | 0.403 | 0.872 |
| B2@12 | 0.685 | 1.131 |
| B2@16 | 0.824 | 1.214 |
| B2@32 inlined (1 line) | 0.613 | 0.744 |
| B1@12 | 0.788 | 1.317 |

## Charged budget
x1 ms, 10T pf; `price.py` -> `price.txt`. Prices:
- pass1_thin_run 0.86 (i9p:5167);
- wiring pf 0.2212/row + 3.76/band (s3, provisional);
- branch_miss 3.65 (i9p:5146);
- seq_read_l1l2_byte 0.006 (i9p:4874);
- word_copy_chunk32_byte 0.017 (i9p:4989);
- rand_hop_mlp_open_l2 / l3 1.33 / 4.45 (i9p:4961 / 4968);
- interval_isect 7.4 (i9p:5089, VM-derived);
- chase 1.433 (s3);
- DERIVED 0.0391 ns/uop (0.86 / 22-uop thin path, docs/site/stages/pass-1.md);
- merge-step proxy 1.066 (filter_thin_runs VM x 0.389, s6, as in R3).

**Open span replaced by (A): 21.87 ms**

| item | ms |
|---|---:|
| Pass 1 thin path, 14,386,587 x 0.86 | 12.37 |
| wiring rows | 5.88 |
| wiring bands | 3.11 |
| Q zero-fill | 0.35 |
| push_slow, 0.056 mispredicts per strip | 0.15 |

**(A) bodies**

| item | A1 | A2 |
|---|---:|---:|
| 1a thin pass without the queue store (19/22 uops, DERIVED) | 10.69 | - |
| MTF strip-rank snapshot, 755,021 x (12 B + 3 uops) (**CONDITIONAL**, split-flatq) | - | 0.24 |
| 1b thin-path skeleton | 12.37 | 12.37 |
| 1b extra uops per segment: +8 (range +6..+10) x 14,442,119 (code OR, 2nd vector, remaining test, masked tail) | 4.52 | 4.52 (3.38-5.66) |
| 1b band transitions, 827,858 x 3.76 (cancels against wiring bands) | 3.11 | 3.11 |
| record re-fetch, 32.6 MB | 0.20 | 0.20 |
| **total** | **30.88** | **19.31-21.57** |
| **saving vs 21.87** | **-9.02** | **+0.30..+2.56** |

- P8-banded construction would also need the (c, isucc) order. A head[isucc] scatter and load costs 2 x 827,858 x 1.33 =
  2.20 ms (**CONDITIONAL MLP allowance**: a plain scatter/gather, not an interval walk; at P9.3's 3.5x realisation, 7.7
  ms). The radix alternative costs 6.8-10.2 ms. Open's seal order costs 0.
- **P9/P10 realisation.** (A) prices nothing as an MLP hop except the P8 variant's head[] traffic. Its band transitions
  are priced at wiring's measured marginal band cost, not at a store. If 1b's per-band handling realised like P10's
  band-for-band kernels (25-40 ns/band), (A) would lose a further 17.6-30 ms. Realisation evidence moves (A) only further
  below the bar.

**(B) Q-free chase.** Open span replaced: 21.87 + chase 38.07 = 59.94 ms.

| item | B2@12 low-high | B2@8 | B2@32 inlined |
|---|---:|---:|---:|
| thin piece placement (Pass 1 skeleton) | 12.37 | 12.37 | 12.37 |
| non-literal entries, 1,569,777 x (merge step + store 1.27 .. interval_isect 7.4) | 1.99-11.62 | 1.99 | 1.99 |
| compaction into row order, 14.57M records | 2.97 | 1.98 | 7.93 |
| pointers, 14.57M (directory 18 uops .. 2 merge steps) | 10.25-31.07 | 10.25 | 10.25 |
| directory cells (n/16 x 2 B) | 0.45 | 0.45 | 0.45 |
| balancing: image-end pointer per entry, plus 131K split mispredicts | 5.04 | 5.04 | 5.04 |
| chase (Open stage price) | 38.07 | 38.07 | 38.07 |
| chase extra L2 misses x (4.45 - 1.33) (**CONDITIONAL** LRU model) | 32.78 | 9.37 | 26.83 (+ L3 overflow, uncharged) |
| window compare/select (5 / 5 / 3 uops per visit) | 5.19 | 5.19 | 3.12 |
| **total** | **109.1-139.6** | **84.7** | **106.0** |
| **saving vs 59.94** | **-49.2..-79.6** | **-24.8** | **-46.1** |

The chase penalty is priced at the MLP L3-L2 difference. P9/P10 evidence says MLP-hop allowances under-price realised
cost, so applying a realisation factor would only enlarge (B)'s loss.

## Verdict
**STOP (both; cost bound; exact ceilings).** Scope: consumers of Open's LIMIT-16 retained set and bands that drop the Q
array (inverse-G wiring in a thin pass, or a row-coordinate move-structure chase); par_fused, x1, i9 prices.

**(A) is the cheaper of the two, and still does not clear the bar.**
- Its best form (A2) nets +0.3 to +2.6 ms. It needs the CONDITIONAL MTF-side strip-rank allowance, whose own value
  belongs to split-flatq (STOP #3800).
- With a counting Pass 1a (A1), it loses 9.0 ms.
- Its exact ceiling is 6.38 ms (0.79 bar), and 6.19 ms at i9p wiring prices.
- The reason: the Q indirection is all it removes. Each of these remains:
  - one store segment per (band ∩ thin run) piece, 14.44M x1;
  - one cursor transition per band, 0.81M;
  - one thin-path pass per thin run.
- The 256-stream scatter is harmless (+0.9% link-line misses).

**(B) loses at least 24.8 ms.** Each of these alone outweighs the 8.99 ms of wiring it removes:
- the table has 0.546 m entries, the same (band ∩ thin run) pieces;
- at 8-32 B per entry it is 1.09-4.4x Open's link bytes;
- every visit needs a window search;
- pointers cost about 10 ms or more;
- the chase incurs +0.11 to +0.40 L2 misses per visit in the 256 KiB model.

Its ceiling (6.65 ms, 0.83 bar) holds only if the chase were free of that penalty.

**Do not reopen** without one of these changed premises:
- a representation of Q o G with fewer pieces than the (band ∩ thin run) pairs. This is census-tour's P_1 rigidity
  wall: 0.54 m in any single coordinate;
- a thin-pass kernel below Pass 1's 0.86 ns/thin-run skeleton that also writes links;
- link and chase traffic resident in 256 KiB.

What is new and reusable:
- the duality: (A)'s store segments = (B)'s minimal entries = (band ∩ thin run) pairs, 23/23 blocks;
- the exact band-run census per byte;
- the Lean inverse-wiring and monotone-cursor laws.

## Replay
```
cd /home/user/mibz2/research/inversion-discovery/rounds/R5/qfree-consumer
python3 qfa.py 12 41 87 141 229 274 323 384 > qfa_8a.jsonl      # ~2 s
python3 qfa.py 7 65 112 186 252 297 351 409 > qfa_8b.jsonl
python3 qfa.py 54 63 101 216 231 303 415 > qfa_ptick7.jsonl     # primary splits a thick run
python3 qfb.py 12 41 87 141 229 274 323 384 > qfb_8a.jsonl      # ~5 s
python3 qfb.py 7 65 112 186 252 297 351 409 > qfb_8b.jsonl
python3 qfb.py 54 63 101 216 231 303 415 > qfb_ptick7.jsonl
python3 agg.py > agg_16.txt
python3 price.py > price.txt
export PATH=$HOME/.elan/bin:$PATH; lean +leanprover/lean4:v4.37.1 InverseWiring.lean   # no output = checked
```
`band_runs_per_byte.tsv` was produced by the inline script recorded at the top of that file (header lines). It sums
`band_runs_per_byte` and `bands_per_byte` from `qfa_8a/8b.jsonl`.
