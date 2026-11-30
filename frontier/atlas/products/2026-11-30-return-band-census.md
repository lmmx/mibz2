# On real blocks, labelled first-return bands track the runs of L, not the anchors: an obstruction at the witnesses' anchors

**Target.** The band product of the [band-bound receipt](2026-11-30-labelled-return-bands.md), on the F1a/F1b witnesses' starting anchors. **Operation and coordinates.** Its contract is unchanged. Rows are the BWT rows of one block. The map is `p = FL`. The label of row x is `F[x] = L[FL[x]]`. W(x) and R(x) are the first-return word and destination. A band is a maximal run of contiguous anchor rows with equal `R(x) − x` and equal W(x). **Anchors.** `A_w` is the rows in maximal runs of L of width at most w, plus `orig_ptr`. At w = 16 that is `width_limit_mask` at `PROD_LIMIT`, the witnesses' pre-RePair anchors. It is decision-bearing. The widths 2, 4, 8, 32 and 64 are reported only.

**Frozen before data** at `5a757dd8` ([registration](../../../research/permutation-product-probes/return-bands-census/registration.md)). The charges are 4 B per anchor for the edge table and 16 B per band for the band table (start, displacement, word code, destination band). The rule is PASS if `B ≤ m/4` and OBSTRUCTION if `B > m/3`. The population is the blocks with `1/64 ≤ r/n < 0.21`, a proxy for the admission band, not production admission.

**Input.** `corpora/wikidata.bz2`, SHA-256 `82f65ace…c29915`, built by `bench/wikidata.py` from the `bench-data` windows. It has 431 blocks, 233 of them in the primary band (209,697,662 rows). The probe is [`return-bands-census`](../../../research/permutation-product-probes/return-bands-census/) against mibz2's public `stream`/`mtf`/`bwt` API. It ran single-threaded in 39 s on a cloud VM. No timings are part of the result.

**Exactness (all blocks, all six widths).** The band walk from `orig_ptr` reproduces `bwt::walk` byte for byte. Every anchor lies in exactly one band. `B ≤ min(m, a+d+e)` holds on all 2,586 block-width cells, which checks the proved bound on real data.

## Results (primary population, sums over blocks)

| width w | m/n | bands B | B/m | B/r | anchors in bands of width ≥ 2 | 4m (MB) | 16B (MB) | fast-forward steps/visit (max) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 2 | 0.067 | 12,538,708 | 0.892 | 0.828 | 21.6% | 56.2 | 200.6 | 0.058 (1) |
| 4 | 0.081 | 13,415,861 | 0.786 | 0.886 | 35.7% | 68.2 | 214.7 | 0.098 (3) |
| 8 | 0.097 | 13,931,109 | 0.683 | 0.920 | 46.4% | 81.6 | 222.9 | 0.145 (7) |
| **16** | **0.127** | **14,438,638** | **0.544** | **0.954** | **59.0%** | **106.3** | **231.0** | **0.213 (15)** |
| 32 | 0.161 | 14,741,478 | 0.436 | 0.974 | 67.9% | 135.4 | 235.9 | 0.293 (31) |
| 64 | 0.198 | 14,902,554 | 0.359 | 0.984 | 73.9% | 166.3 | 238.4 | 0.408 (63) |

Here r = 15,141,602 runs of L (r/n = 0.0722). Per block at w = 16, B/m runs from 0.436 to 0.901, median 0.525. No block reaches m/3. The dictionary of distinct words of length 2 or more is the same set for both tables, so it cancels from the comparison. At w = 16 it is 7.50 MB.

**Verdict at w = 16: OBSTRUCTION** (`B = 0.544·m > m/3`). A band table costs 2.17 times the edge table with navigation and 1.63 times without. More than half of the anchors (59%) do sit in bands of width at least two, but the singleton bands, 10.9 M of 14.4 M, sink it.

## Why: on a BWT, d = r − 1 exactly, and bands stay near r

**Identity (proved; checked on all 431 blocks).** Inside an F-bucket c, FL lists the L-positions of c in increasing order. So `FL[x] = FL[x−1] + 1` with an equal label exactly when the two occurrences of c are adjacent in L, that is, in the same run. Summing `len − 1` over runs gives n − r such pairs, so `d = (n − 1) − (n − r) = r − 1`. On real blocks the proved bound therefore reads `B ≤ min(m, r − 1 + a + e)`.

**Observation (not proved).** Measured B is 0.83 to 0.98 of r at every width, while m nearly triples from w = 2 to w = 64. Most run boundaries that the bound allows to split a band do split it. At sparse anchors this is because adjacent anchors' walks diverge before both reach an anchor together. The band table is in effect a move structure (an LF/FL interval table, as in Nishimoto and Tabei's BWT-runs indexes) restricted to the anchors. Its size is governed by r, not by how few anchors are kept.

**Consequence.** With B ≈ r, bands beat 4-byte edges only once `m ≳ 4r`. On this corpus that means `m/n ≳ 0.29`, an anchor density the width rule does not reach (0.198 at w = 64). It also runs against every contraction that pays: F1a/F1b win by cutting visits, which are m, to 0.21–0.34 of Open's. Band reuse and first-return contraction pull in opposite directions on these anchors.

## Scope and what this does not show

- This is a diagnostic census. It has no consumer timing, no constructor cost and no price, and it makes no claim about F1a/F1b's own measured value, which this receipt does not touch. It covers the width-rule anchors only, not F1b's post-RePair anchors (a subset, so m is smaller and B/m presumably worse, but that is unmeasured) and not anchors chosen to align with run boundaries.
- Fast-forward steps are counts, not time. At w = 16 they average 0.21 per visit, at most 15.
- The census tests only the band table as a *replacement for the edge table*. It does not test bands as a cache-locality layout.

## Smallest distinct next question

Can an anchor set be chosen so that `a + e` is small **and** adjacent anchors' walks re-anchor together? For example, anchors placed so that every run boundary falls at a band boundary already paid for. The aim is `B ≪ r` at a sparse m. If not, the band product belongs to the dense-anchor regime (a move-structure FL for the whole block, B ≈ r, 16 B·r ≈ 1.15 B per row against the T-vector's 4 B per row). That is a different product with a different consumer, and it should be valued as such, not as a contraction.

[Registration](../../../research/permutation-product-probes/return-bands-census/registration.md) · [Probe](../../../research/permutation-product-probes/return-bands-census/src/main.rs) · [Per-block TSV](../../../research/permutation-product-probes/return-bands-census/data/census.tsv) · [Summary](../../../research/permutation-product-probes/return-bands-census/data/summary.txt)
