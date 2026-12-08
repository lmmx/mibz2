# Exact BWT band decomposition and sparse anchor alignment: `B << r` is achievable, with two navigation and dictionary caveats

**Target / lever.** Labelled first-return bands (`p = FL`, source label `F[x] = L[FL[x]]`, return word `W(x)`, destination `R(x)`, maximal contiguous anchor bands of equal `R(x) - x` and `W(x)`), continuing the [band-bound receipt](2026-11-30-labelled-return-bands.md) and [return-band census](2026-11-30-return-band-census.md). Every cycle intersecting `A` is preserved in cyclic order; cycles disjoint from `A` emit no query or word.

**Frozen before data** at `c781d21c1c0a2a0d8e79d00024657331a431294e` ([registration](../../../research/permutation-product-probes/return-bands-alignment/registration.md)).

## Part A — Exact BWT theorem and non-BWT separation

For any BWT forward permutation `FL` on `[0, n)` with `r` maximal runs of `L` (`d = r - 1` FL-run boundaries) and any nonempty anchor set `A ⊆ [0, n)`:

1. **Monotonicity / non-reconvergence (proved).** If `x1 < x2` emit the same `k`-byte word under `FL`, then at every step `0 <= t < k` both `y1 = FL^t(x1)` and `y2 = FL^t(x2)` lie in the same contiguous `F`-bucket, on which `FL` is strictly increasing. Therefore `FL(y2) - FL(y1) >= y2 - y1`, with equality if and only if `[y1, y2]` lies inside one FL-run. Two adjacent walks that separate at a `d`-break (`FL(y2) - FL(y1) >= 2`) can never re-converge to displacement equality while emitting equal words.
2. **Exact BWT band identity (proved).** Consequently, an adjacent anchor pair `(x-1, x) ⊆ A` is a band break if and only if its forward walk hits a `d`-break or an `e`-break before both return to `A`:
   `B(A) = a(A) + d_reach(A) + e_reach(A)`,
   where `a(A)` counts contiguous intervals of `A`, `d_reach(A)` counts non-mixed FL-run boundaries whose backward `LF`-orbit (stepping only inside `L`-runs, `L[u-1] == L[u]`, and outside `A`) reaches `A × A` (at `t = 0` or `t >= 1`), and `e_reach(A)` counts mixed anchor boundaries whose backward `LF`-orbit from `t >= 1` (requiring `L[z-1] == L[z]` first) reaches `A × A`.
3. **Step-0 lower bound (proved).** Every band lies inside one FL-run, so `B(A) >= a_F(A) >= r_hit(A)`, where `r_hit(A)` is the number of FL-runs intersecting `A`. Achieving `B <= m/4` requires `m / r_hit(A) >= 4` at step 0 alone — which already rules out `l_le_16` (`m/r = 1.75`) and `fl_le_16`.
4. **L-run union corollary (proved).** If `A` is a union of maximal `L`-runs plus `orig_ptr`, every `e`-break except at most 2 around `orig_ptr` has `L[z-1] != L[z]`, so `e_reach(A) <= 2`.
5. **Non-BWT separation (counterexample).** On general permutations, equality fails. Exhaustive search over `n = 2..=5` finds the minimal counterexample at `n = 4`: `p = [1, 0, 3, 2]`, `labels = [0, 0, 0, 0]`, `A = {1, 2}`. Adjacent anchors `(1, 2)` hit a `d`-break at step 0 (`p(1) = 0, p(2) = 3`), then re-converge at step 2 with identical word `(0, 0)` and displacement `0`, giving `B = 1 < a + hit_breaks = 2`.

**Finite exhaustive check** ([`check_finite.py`](../../../research/permutation-product-probes/return-bands-alignment/check_finite.py), [`finite_check.txt`](../../../research/permutation-product-probes/return-bands-alignment/data/finite_check.txt), SHA-256 `db7dd0fb…3d9897`): all `86,870` binary `(BWT, A)` cases (`n = 1..=8`) and all `54,894` ternary `(BWT, A)` cases (`n = 1..=6`), **`141,764 / 141,764` PASS** with 0 failures (exact reconstruction, cycle preservation, `B == a + d_reach + e_reach`, `B >= a_F >= r_hit`, monotonicity). *(Arithmetic note: the frozen registration text miswrote the formula totals as `87,210` and `53,907`; the exact finite sums `sum 2^n(2^n-1)` and `sum 3^n(2^n-1)` are `86,870` and `54,894`.)*

## Part B — Real-block anchor-alignment census

**Input.** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (rebuilt via `bench/wikidata.py build` from `bench-data` windows; 431 blocks, 233 primary blocks with `1/64 <= r/n < 0.21`, `n = 209,697,662` rows, `r = 15,141,602` runs). Standalone probe [`return-bands-alignment`](../../../research/permutation-product-probes/return-bands-alignment/) (`#![forbid(unsafe_code)]`, public `mibz2` API, no `src/` edits, no timings).

**Exactness (all 431 blocks × 11 families = 4,741 cells).** Every cell passes byte-identical reconstruction vs `mibz2::bwt::walk`, exact anchor coverage, exact `B == a + d_reach + e_reach` (0 discrepancies), `B >= a_F >= r_hit`, `e_reach == 0` on all 4 `L`-run-aligned families, `B == r` on `all_rows`, and exact reproduction of `return-band-census` on primary `l_le_16` (`m = 26,567,581`, `B = 14,438,638`, `4m + dict = 113.77 MB`).

### Primary population results (233 blocks, summed over blocks)

| family | `m/n` (`vis/n`) | bands `B` | `B/m` | `B/r` | `a` | `d_reach` | `e_reach` | `4m` (MB) | `16B` (MB) | `dict` (MB, 1-use%) | `16B+dict` (MB) | `ff/vis` (`ff_max`) | frozen rule |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `l_le_16` *(control)* | 0.1267 | 14,438,638 | 0.5435 | 0.9536 | 544,612 | 13,894,026 | 0 | 106.27 | 231.02 | 7.50 (11.4%) | 238.52 | 0.213 (15) | control (`4m+dict = 113.77`) |
| `fl_le_16` | 0.1267 | 14,445,179 | 0.5437 | 0.9540 | 503,534 | 13,895,707 | 45,938 | 106.27 | 231.12 | 36.34 (31.4%) | 267.46 | 0.213 (15) | FAIL (ratio, total) |
| `fl_ge_64` | 0.8027 | 2,415,620 | 0.0144 | 0.1595 | 209,711 | 2,064,933 | 140,976 | 673.31 | 38.65 | 17.80 (82.6%) | 56.45 | 6.414 (4,912) | FAIL (not sparse) |
| `fl_ge_256` | 0.7136 | 2,181,034 | 0.0146 | 0.1440 | 94,905 | 2,026,300 | 59,829 | 598.53 | 34.90 | 20.41 (83.9%) | 55.31 | 8.941 (4,950) | FAIL (not sparse) |
| `fl_ge_1024` | 0.5095 | 2,024,818 | 0.0189 | 0.1337 | 33,608 | 1,969,746 | 21,464 | 427.40 | 32.40 | 23.44 (84.9%) | 55.84 | 15.542 (4,966) | FAIL (not sparse) |
| `l_ge_64` | 0.8027 | 2,428,655 | 0.0144 | 0.1604 | 221,804 | 2,206,851 | 0 | 673.32 | 38.86 | 17.89 (82.6%) | 56.74 | 5.951 (3,440) | FAIL (not sparse) |
| `l_ge_256` | 0.7136 | 2,183,454 | 0.0146 | 0.1442 | 98,463 | 2,084,991 | 0 | 598.53 | 34.94 | 20.46 (83.9%) | 55.40 | 8.803 (3,440) | FAIL (not sparse) |
| `l_ge_1024` | 0.5095 | 2,025,459 | 0.0190 | 0.1338 | 35,195 | 1,990,264 | 0 | 427.40 | 32.41 | 23.47 (84.9%) | 55.87 | 14.717 (3,440) | FAIL (not sparse) |
| **`fbucket_top1`** | **0.1505** | **1,862,661** | **0.0590** | **0.1230** | **428** | **1,862,221** | **12** | **126.27** | **29.80** | **24.38 (78.7%)** | **54.18** | **35.184 (4,240)** | **PASS** |
| **`prefix_12pct`** | **0.1250** | **2,080,164** | **0.0794** | **0.1374** | **438** | **2,079,506** | **220** | **104.85** | **33.28** | **22.43 (78.5%)** | **55.71** | **40.898 (4,231)** | **PASS** |
| `all_rows` *(dense)* | 1.0000 | 15,141,602 | 0.0722 | 1.0000 | 233 | 15,141,369 | 0 | 838.79 | 242.27 | 0.00 (0.0%) | 242.27 | 7.475 (3,160) | dense endpoint |

Per-block `B/r` on `fbucket_top1` spans `0.0549..0.1885` (median `0.1243`, mean `227.1 KiB/block` for `16B + dict`, median `203.5 KiB/block`, `95.9%` of anchors in width `>= 2` bands). On `prefix_12pct`, `B/r` spans `0.0666..0.2038` (median `0.1398`, mean `233.5 KiB/block`, median `203.5 KiB/block`, `94.6%` in width `>= 2`). On `all_rows`, `16B = 1.155 B/row` against the T-vector's `4 B/row`, with median block `ff_max = 379` (p95 `642`, max `3,160`).

## Why `B << r` works here (and why `fl_le_16` fails)

The exact decomposition explains both outcomes at once. Roughly `13 M` of the `15.14 M` FL-run boundaries sit inside thin `L`-runs (`<= 16`). Both `l_le_16` and `fl_le_16` place anchors directly on those thin runs (`r_hit = 13.03 M` and `14.39 M`), so step 0 alone forces `B >= 0.86 r`. Every family that avoids the thin-run dust (`fbucket_top1`, `prefix_12pct`, and the thick-run families) keeps `r_hit` tiny (`0.038 M..1.33 M`), and when backward `LF`-walks start at the remaining ~`13 M` outside `d`-breaks, they hit an `L`-run boundary (`L[u-1] != L[u]`) and terminate before ever reaching `A × A`. Consequently `d_reach` collapses by ~7× (from `13.89 M` to `1.86 M–2.21 M`, `12%–15%` of `r`), yielding `B = 0.123 r` at `m/n = 0.151` and `B = 0.137 r` at `m/n = 0.125`.

## Verdict and two real caveats

**Verdict against the frozen rule: PASS (structural space witness, NOT a consumer witness or decoder price).** Both `fbucket_top1` and `prefix_12pct` clear all three frozen criteria on the 233 primary blocks (`B/m = 0.059` and `0.079 <= 0.25`; `16B + dict = 54.18` and `55.71 MB <= 113.77 MB`; `visits/n = 0.1505` and `0.1250 <= 0.50`). Thus `B << r` at sparse `m` is genuinely possible on real BWTs, refuting the hypothesis that labelled return bands only work in the dense `m = n` regime.

However, the census exposes **two major caveats** that must be resolved before any consumer benchmark is warranted:

1. **Unbalanced fast-forward navigation is severe (`ff/vis = 35.2–40.9`, `ff_max = 4,231–4,240`).** Wide bands (mean width `12.6–17.0`, up to thousands) map onto intervals spanning many narrower destination bands. Unbalanced linear scan is 165–192× higher per visit than on `l_le_16` (`0.213`, max `15`) and ~5× higher than on `all_rows` (`7.48`, max `3,160`).
2. **One-use dictionary bytes and word-directory overhead.** While `dict_bytes` (`22.4–24.4 MB`, ~`11%` of `n`) is not a full transcript, `78.5%–78.7%` of it (`17.6–19.2 MB`) consists of words visited once per block (vs `0.86 MB` / `11.4%` on `l_le_16`), spread over `763,727–925,932` distinct words (adding `3–7 MB` for a 4–8 B offset/length table, uncharged in `16B + dict`). Moreover, visit count (`26.2 M–31.6 M`) matches Open's `A16` (`26.6 M`), not `F1a`/`F1b`'s 3–5× visit contraction.

## Scope and smallest distinct next question

- **Out of scope:** No timings, no constructor cost, no consumer benchmark, no decoder price, no `src/` edits, no `catalog.json` edits (`permutation-atlas-valuation` owns import). Prior STOPs (`#992`, `#1013`, `#1038`, `return-band-census` on `A_w`) retain their exact scopes.
- **Smallest distinct next question:** Apply Nishimoto–Tabei `d`-balancing (splitting any band whose image spans `> 2d` destination bands, for `d ∈ {2, 4, 8}`) to `fbucket_top1`, `prefix_12pct`, and `all_rows`, charging full word-directory bytes (`dict + offset/len table`) alongside `16·B_balanced`. Does `d`-balancing cut `ff/vis` from `35–41` down to `<= 2` (`ff_max <= 2d`) while keeping `B_balanced << r` and total representation below `113.77 MB`? Only a PASS on balanced navigation and full dictionary+index bytes justifies a prebuilt consumer benchmark.

[Registration (`c781d21c`)](../../../research/permutation-product-probes/return-bands-alignment/registration.md) · [Finite checker](../../../research/permutation-product-probes/return-bands-alignment/check_finite.py) · [Finite output (`db7dd0fb`)](../../../research/permutation-product-probes/return-bands-alignment/data/finite_check.txt) · [Rust probe](../../../research/permutation-product-probes/return-bands-alignment/src/main.rs) · [Per-block TSV (`e3c914a0`)](../../../research/permutation-product-probes/return-bands-alignment/data/census.tsv) · [Summary (`63c14598`)](../../../research/permutation-product-probes/return-bands-alignment/data/summary.txt)
