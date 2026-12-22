# Distinct Wikidata blocks: why they retain twice the rows, and whether that opens a cheaper algorithm

*Pre-registration section, frozen before the counting kernel exists. The full entry follows below.*

## Frozen prediction: collective thin bands (kernel K)

**Idea.** On the distinct prefix the extra retained rows are mostly thin rows of width 2–16
(retained-row share in widths 2–16 rises from 0.075 n to 0.132 n). A thin run of width w is w
consecutive F rows that move together for one ψ step. If the distinct data's retained rows
travelled together further, an earlier stage could identify whole bands of retained rows from
the run records, by interval arithmetic on the move structure of ψ, with no per-row link. Such a
band has one word and an affine successor, so it could be wired and stored once per band.

**Kernel K** (research/explorations/distinct-block-retention/kernel): per Open block (n >= 800k),
(i) the row-by-row reference: the first return of every retained row through ψ, its word, and
`J` pieces as `piecewise-pair-composition` defined them (maximal retained-rank ranges whose target
advances by one, with one word); (ii) the collective constructor: retained-row intervals pushed
through ψ's run intervals, split at F-bucket, L-run and retained/eliminated boundaries, until every
fragment lands on retained rows, counting each interval operation; (iii) exactness: every
retained row's successor and word from (ii) equal (i), and adjacent fragments merged under the `J`
rule reproduce (i)'s pieces exactly.

**Predictions (frozen):**
- P1: rows per `J` piece on the benchmark (group A) lies in [1.7, 2.1], and on the distinct
  prefix (group D) it is **no higher than A's**.
- P2: m / run records on D is within ±5% of A's (census: 1.656 vs 1.628).
- P3: the collective constructor's interval operations W are at least the number of fragments it
  emits, and W / m >= 0.5 on both A and D.
- Decision: the idea survives only if, on D, the shared-model whole-decode upper bound (wiring
  paid once per `J` piece instead of once per row, consumer unchanged) minus W priced at the shared
  model's elimination-step price (10.86 ns, flagged as a stand-in) is at least 10% of D's
  predicted wall (171.0 ms at 10t_par_fused). Predicted: it fails, below 5% even with W free.

---

# Results (written after the kernel ran; the section above is unchanged since `e29a512b3e`)

## Worked example and the surprise

Take two full Open blocks of about 900k rows each, one from the repeated benchmark and one from
the distinct prefix of the 2026-12-14 dump. The pipeline below is the same for both; only the
counts differ (per row n, group means):

| | benchmark (A) | distinct prefix (D) | D / A |
|---|---:|---:|---:|
| Huffman symbols / n | 0.119 | 0.201 | 1.69 |
| run records / n | 0.078 | 0.136 | 1.75 |
| retained rows m / n | 0.127 | 0.225 | 1.78 |
| m / run records | 1.628 | 1.656 | 1.02 |
| share of m in width-1 L-runs | 0.408 | 0.412 | 1.01 |
| retained rows per `J` piece (kernel K) | 1.851 | 1.770 | 0.96 |
| strips / n | 3.60e-3 | 3.73e-3 | 1.04 |
| mean decoded word | 7.89 B | 4.45 B | 0.56 |

**The most surprising result is that the distinct blocks are not structurally different. They
are the same machine fed about 1.7 times as much entropy per byte.** Across all 3,662 run-route
blocks of n ≥ 800k, m/n is a linear function of Huffman symbols per row
(m/n = 1.206 · huff/n − 0.018, R² = 0.981). Retained rows per record, the width-1 share and rows
per affine piece all stay within 4% of the benchmark's values. The extra rows are thin rows in
proportion to the extra records, and they are slightly *less* band-like (9+-wide `J` pieces hold
15.6% of D's retained rows against 23.3% of A's). A cheaper algorithm for the distinct data would
have to be cheaper per compressed symbol, which is the same problem as on the benchmark.

## Like-for-like sampling

| group | sample | Open blocks (n ≥ 800k) | m/n |
|---|---|---:|---:|
| A | 2026-10-19 benchmark windows w00–w11 (odd positions j) | 233 | 0.1267 |
| B | 2026-12-14 windows at the same odd positions | 233 | 0.1236 |
| C | 2026-12-14 windows at even positions | 227 | 0.1293 |
| D | 2026-12-14 distinct prefix (300 MB) | 2,936 | 0.2249 |

The comparison is Open with Open, over the same n ≥ 800k denominator. The census reproduces the
shared model's benchmark counts exactly (233 blocks, m 26,567,581, steps 2,668,970,
bands 827,858, zero per-block mismatches against `block-costs.tsv`). The gap survives every cut:
- **Dump date:** irrelevant (B ≈ A).
- **Prefix slices:** all eight 0.214–0.234.
- **Windows:** heterogeneous. j00 (dump start) 0.227, j18 0.212, j21 0.220, w04 0.186,
  w07 0.185, while easy windows sit near 0.10.

Hard windows are of two kinds: large famous items (the prefix: 18.7 entities/MB, 1.0 sitelinks
per KB) and dense runs of small items (≥ 130 entities/MB). Escapes and random IDs do not separate
hard from easy. The 12-window benchmark is therefore a fair sample of mid-dump content, and the
distinct prefix is a hard but not unique tail.

By JSON field, D − A = +0.098 in m/n decomposes into mix −0.005 and rate +0.103. Every class's
retention rate roughly doubles:

| class | rate A → D |
|---|---|
| structure | 0.077 → 0.148 |
| keys | 0.011 → 0.037 |
| labels and values | 0.254 → 0.500 |
| numbers | 0.375 → 0.622 |
| 40-hex hashes | 0.541 → 0.791 |

There is no field to special-case: each byte is about half as predictable from its right context.

## Breakdown by run width, word length and induction outcome

Values are per row n (`results/breakdown.txt`).

- **Thin retained rows (A → D), by run width:**

  | width | A | D |
  |---|---:|---:|
  | 1 | 0.052 | 0.093 |
  | 2 | 0.015 | 0.035 |
  | 3–4 | 0.014 | 0.030 |
  | 5–8 | 0.016 | 0.032 |
  | 9–16 | 0.030 | 0.035 |

  All the growth is at widths 1–8.
- **Thick rows** fall from 0.873 to 0.775 of n, almost all of it in runs of width 128–1023.
- **Word length, share of m:** one-byte words 0.816 → 0.768. Long words (> 16 B) carry 81% of
  bytes on A but only 62% on D.
- **Induction:** steps per strip 3.54 → 4.50 and bands per strip 1.10 → 1.62. The settle split
  (literal / inline / long) moves from 0.816 / 0.120 / 0.064 to 0.768 / 0.180 / 0.052.

## Stage prices per decoded byte (shared model, 10t_par_fused, `results/stage-prices.txt`)

| CPU ns per decoded byte | A | D |
|---|---:|---:|
| acquisition (Huffman scan, MTF/RLE2) | 0.316 | 0.542 |
| constructor (Pass 1, elimination, wiring) | 0.429 | 0.603 |
| consumer (chase/walk, spell+settle) | 0.452 | 0.750 |
| fixed (magic, RLE1, CRC, other) | 0.064 | 0.064 |
| **total** | 1.261 | 1.960 |
| **predicted wall, ×4 size (838.8 MB)** | **110.0 ms, 7.62 GB/s** | **171.0 ms, 4.91 GB/s** |

D costs 1.55× A at 10t_par_fused, 1.46× at 1t and 1.67× at 10t_stream. The largest increments
are:
- chase +138 ms CPU (×1.93: the hop count follows m, and the mean word halves)
- spell+settle +112
- Huffman +98
- MTF/RLE2 +92

**Non-Open behaviour:**
- On the prefix, 95% of rows route `open_dense`, 3.9% `open_outright` and 1.1% `cap_reject`.
- An oracle router choosing Open or Segmented per block, both priced by the shared model
  (`route_bound.py`), never picks Segmented: Open/Segmented is 0.40–0.54 in every m/n bin up to
  0.26.
- The `within_cap` refusals on the prefix are the only non-Open cost, at 1.1% of rows.

So the gap is not a routing gap: no admission change recovers anything.

## Can an earlier stage find bands of retained rows collectively?

**Kernel K, verdict STOP, matching the frozen prediction.** Every assertion held: on all 3,629
Open blocks, the interval constructor's successors and words equal the row-by-row reference, and
its merged fragments reproduce the `J` pieces exactly.

| | A | B | C | D | frozen |
|---|---:|---:|---:|---:|---|
| retained rows per `J` piece | 1.851 | 1.789 | 1.847 | 1.770 | P1 A ∈ [1.7, 2.1], D ≤ A: **held** |
| m / records | 1.628 | 1.572 | 1.627 | 1.656 | P2 D within ±5% of A: **held** (+1.7%) |
| interval operations W / m | 1.271 | 1.325 | 1.280 | 1.235 | P3 ≥ 0.5: **held** |
| W / fragments | 2.34 | 2.36 | 2.35 | 2.17 | |
| decision bound, W free | 2.1% | 2.0% | 2.1% | **2.3%** | needs ≥ 10% on D: **fails** |
| decision bound, W at 10.86 ns | −137% | −139% | −137% | **−152%** | |

The constructor needs more interval operations than there are retained rows. It begins from
F-runs of retained rows (seeds), but each image splits at F-bucket, L-run and retained-row
boundaries. Fragments end up at 0.57 per retained row, and those fragments are the `J` pieces
plus about 1%. Bands of retained rows exist only at the width of the L-runs that created them,
and those are mostly one or two rows.

**Upper bounds** (`results/bounds.txt`, wall at the model's CPU-to-wall ratio of 0.104):

| bound | A | D |
|---|---:|---:|
| i. wiring once per `J` piece, acquisition free | 2.3 ms (2.1%) | 3.5 ms (2.1%) |
| ii. wiring, chase and spell all once per `J` piece | 20.4 ms (18.6%) | 32.0 ms (18.7%) |
| iii. every retained-row stage free, front end kept | → 65.6 ms | → 97.4 ms |

Bound ii is not reachable, and is listed only to show the size of the prize:
- **Consecutive tour positions don't exist.** Consecutive ranks of a `J` piece are separate
  positions in the text. A tour that treats a piece collectively must find its image aligned
  with another whole piece, which is a repeated substring. That is the Φ-copy line, already
  closed at a floor of r literal steps.
- **Even granted, it can't be paid for.** Paying it would need an interval operation under
  1.45 ns. The shared model's own elimination step, the nearest priced operation of this kind,
  is 10.86 ns.

Bound iii shows the front end alone on D (Huffman scan, MTF/RLE2 and Pass 1) costs 66.0 ms of
wall. Adding the round-1 fresh-store floor of about 52 ms puts 10 GB/s (83.88 ms) beyond any
design that decodes the distinct data symbol by symbol.

**Prior work, checked rather than repeated.** This round shares their structural assumption and
adds the distinct-data counts. Its new piece of information: the distinct data does not change
that assumption.
- `piecewise-pair-composition` found 1.69–1.90 rows per piece on the benchmark's held-out half,
  and D is lower still.
- `return-band-census` found that bands track the runs of L.
- `residual-elimination-margin-price` found that eliminating width-1 runs costs 36.7 ns per step
  against 9.1 ns.
- #3869's drop composition, the move-structure FAIL, nested induction (the direct route was
  cheaper) and the constructor-first P/Q/S of round 1 do not change on D. Their unit costs are per
  row or per step, and D's rows per piece, rows per record and steps per strip move by less than
  30%.

## What would have to be true for a cheaper algorithm on the distinct data

1. **A per-symbol constructor.** Its cost per retained row would have to fall well below
   0.453 + 1.390 + 2.180 ns while still emitting every row's word. The kernel shows that 41% of
   rows stand alone in their piece, so any band-level shortcut is capped at the 59% that don't,
   and its acquisition already costs more than the saving.
2. **Overlapping acquisition and output.** On D the front end is 0.54 ns per byte against the
   consumer's 0.75. A 10 GB/s decode of the distinct data needs both to overlap with the
   fresh-output stores (round 1's thread 1), not a smaller retained set.

Neither is a new algorithm suggested by the distinct data, and this round records no credible
gain from it.

## Files

`research/explorations/distinct-block-retention/` holds:
- `census*.{py,rs}`, the route-exact census;
- `fields.py`, the field attribution;
- `price_groups.py`, `route_bound.py`, the shared-model pricing;
- `kernel/`, kernel K;
- `results/`, every table above.

The corpora are rebuilt from `origin/bench-data` and from public dump byte ranges, as the README
describes. All runs are VM census or counting only. Prices come from the shared i9 model; no
timing was taken.
