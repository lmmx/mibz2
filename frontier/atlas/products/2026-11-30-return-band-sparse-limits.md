# Sparse-regime limits of `d`-balanced labelled return bands: `k`-gram BWT intervals match `F1a`/`F1b` visit counts inside compact balanced bands, while RePair anchors shatter band contiguity

**Target / lever.** Sparse low-visit `d`-balanced labelled first-return bands (`p = FL`, source label `F[x] = L[FL[x]]`, return word `W(x)`, destination `R(x)`, exact contiguous sub-bands of equal `R(x) - x` and `W(x)` with `c(J_j) <= 2d`) on sparser contiguous BWT intervals (`prefix_p`, exact `k`-gram BWT suffix intervals `I(w)`, and length-capped variants), together with the first exact BWT band decomposition and `d = 2` balancing of the canonical RePair phrase-contracted anchor sets `F1a_repair_inl16` and `F1b_repair_unb`. Continues the [band-bound](2026-11-30-labelled-return-bands.md), [return-band census](2026-11-30-return-band-census.md), [anchor-alignment](2026-11-30-return-band-alignment.md), and [d-balancing](2026-11-30-return-band-balancing.md) receipts. Every cycle intersecting `A` is preserved in exact cyclic order; cycles disjoint from `A` emit no query or word.

**Frozen before data** at `e8a0e55692458c959efc7ebb048de4a2fdfc1b10` ([registration](../../../research/permutation-product-probes/return-bands-sparse-limits/registration.md)). No timings were measured here because this 2-vCPU VM ran under concurrent swarm load (`load average ~16–36`); clean prebuilt consumer wall-time benchmarking belongs on an uncontended machine.

## Part A — Exact nested-anchor, component-bound, `k`-gram contiguity, and conservation theorems

For any BWT forward permutation `FL` on `[0, n)` with `r` maximal `L`-runs, source labelling `F[x] = L[FL[x]]`, and nonempty anchor sets `A_2 ⊆ A_1 ⊆ [0, n)` (recalling `B(A) = a(A) + d_reach(A) + e_reach(A)`):

1. **Claim 1a — `L`-run union monotonicity of `d_reach` (proved).** If `A_1` is a union of maximal `L`-runs, then for every nonempty `A_2 ⊆ A_1`, `D_reach(A_2) ⊆ D_reach(A_1)` and hence `d_reach(A_2) <= d_reach(A_1)` (while `B(A_2)` may still exceed `B(A_1)` via `a(A_2)` or `e_reach(A_2)`).
2. **Claim 1b — General non-monotonicity of `d_reach` and `B` under anchor coarsening (proved & minimal witness).** When `A_1` is not a union of maximal `L`-runs, shrinking `A_1 -> A_2` can unblock a backward `LF`-orbit previously stopped by a mixed boundary of `A_1`, strictly increasing both `d_reach` and `B` even when both `A_2 ⊂ A_1` are single contiguous intervals (`a(A_1) = a(A_2) = 1`). Minimal exhaustive witness: binary `n = 6`, `s = 001001`, `L = [1, 1, 0, 0, 0, 0]`, `F = [0, 0, 0, 0, 1, 1]`, `FL = [2, 3, 4, 5, 0, 1]`: `A_1 = [0, 4)` gives `d_reach = 0, e_reach = 1 (e = [4]), B = 2`; removing row `3` to `A_2 = [0, 3)` unmasks the `d`-break at `z = 4` (`L[3] == L[4] == 0`, `LF(4) = 2 ∈ A_2`), giving `d_reach = 1 (d = [4]), e_reach = 1 (e = [3]), B = 3 > 2`.
3. **Claim 1c — Unconditional `e_reach` bound (proved, tight).** Every anchor set `A` with `a(A)` contiguous intervals has at most `2 · a(A)` mixed boundaries, each contributing at most `1` to `e_reach(A)`, so `e_reach(A) <= 2 · a(A)`.
4. **Claim 2a — Contiguous `k`-gram BWT interval property (proved).** For every `k >= 1` and every `k`-byte substring `w` occurring `m >= 1` times in the cyclic text, `I(w) = { x ∈ [0, n) : (F[x], F[FL[x]], ..., F[FL^{k-1}[x]]) = w }` is one contiguous interval `[lo(w), hi(w))` of length `m`, so `A = I(w) ∪ {orig_ptr}` always satisfies `a(A) <= 2` and `e_reach(A) <= 4`.
5. **Claim 2b — Exact return-word conservation (proved).** On any single-cycle BWT of length `n` and nonempty `A`, `L_1(A) + U_1(A) + R_emit(A) = n` and `dict_bytes(A) = U_1(A) + U_{>=2}(A)`, partitioning all `n` emitted bytes into 1-byte literals (`L_1`), 1-use multi-byte words (`U_1`), and reused multi-byte emissions (`R_emit`).

**Finite exhaustive check** ([`check_finite.py`](../../../research/permutation-product-probes/return-bands-sparse-limits/check_finite.py), [`finite_check.txt`](../../../research/permutation-product-probes/return-bands-sparse-limits/data/finite_check.txt), SHA-256 `352229b2…1f5ff0c`):
- Claim 1a: `40,861` all-submask pairs (`n = 1..=6` binary, `n = 1..=5` ternary) + `175,719` contiguous submask pairs (`n = 7..=8` binary, `n = 6` ternary) = **`216,580 / 216,580` PASS (0 failures)** (`B` rose via `a`/`e_reach` in `2,556` pairs while `d_reach` never rose);
- Claim 1b: `199,716` nested single-contiguous pairs -> **`144` strict increases of both `d_reach` and `B`** (minimal witness `n = 6`, `001001`);
- Claim 1c: **`141,764 / 141,764` PASS (0 failures)** (`max e_reach / a = 2.0000`, tight);
- Claim 2a: **`18,559 / 18,559` `k`-gram intervals (`k ∈ {1, 2, 3}`) PASS (0 failures)**;
- Claim 2b: **`134,321 / 134,321` single-cycle BWT cases PASS (0 failures)**.

## Part B — Real-block sparse-regime and `F1a`/`F1b` band census

**Input.** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (rebuilt via `bench/wikidata.py build` from `origin/bench-data`; `431` blocks total, `233` primary blocks with `1/64 <= r/n < 0.21`, `n = 209,697,662`, `r = 15,141,602`; held-out subset = last `116` primary blocks, `n = 104,398,845`, `r = 7,508,693`, matching `ideal-permutation-structures` / `catalog.json`). Standalone probe [`return-bands-sparse-limits`](../../../research/permutation-product-probes/return-bands-sparse-limits/) (`#![forbid(unsafe_code)]`, public `mibz2` API, no `src/` edits, no timings).

**Exactness & invariant gates (all 431 blocks × 27 cells = 11,637 cells).** Every cell passes byte-identical reconstruction vs `mibz2::bwt::walk`, exact `B_0 == a + d_reach + e_reach`, `e_reach <= 2 · a`, `a <= 2 && e_reach <= 4` on `top_2gram` and `top_3gram`, `w_len <= 16` on `*_cap16`, `c_max <= 4`, `ff_max <= 4`, `S_final <= S_0 <= B_0 - a`, `T <= max(0, floor(S_0/2) - 1)`, exact `dict_bytes`/`W_dist` invariance across `d`, exact `L_1 + U_1 + R_emit == n`, and exact continuity with `return-band-balancing` on `l_le_16`, `fbucket_top1`, and `prefix_12pct`.

### Primary population results (`233` blocks, `d = 2` balanced except control `l_le_16`)

Control `l_le_16` (`d = inf`): `m = 26,567,581` (`vis/n = 0.1267`), `B = 14,438,638` (`0.9536 r`), `ctrl_legacy = 4m + dict = 113.77 MB` (`+dir8 = 115.26 MB`), `lit% = 81.58%`.

| family (`d`) | `vis/n` (`m` M) | `B_bal` (`B/r`) | `B/m` | `16B` / `4m` (MB) | `dict` (`U_1`, `U_1/n`) | `tot4` / `tot8` (MB) | med `tot4`/`tot8` (KiB/b) | `ff/vis` (`<=2`) | `1use_v` (`core` KiB/b) | rule |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `l_le_16` (`inf`) | 0.1267 (26.57) | 14,438,638 (0.954) | 0.544 | 231.02 / 106.27 | 7.50 (0.86, 0.41%) | 239.27 / 240.01 | 860.2 / 863.4 | 0.213 (98.0%) | 0.10% (27.8) | control |
| `fbucket_top1` (`2`) | 0.1505 (31.57) | 2,461,756 (0.163) | 0.078 | 39.39 / 126.27 | 24.38 (19.20, 9.15%) | 66.82 / 69.88 | 250.5 / 261.6 | 0.882 (91.1%) | 1.85% (21.7) | continuity |
| `prefix_12pct` (`2`) | 0.1250 (26.21) | 2,648,185 (0.175) | 0.101 | 42.37 / 104.85 | 22.43 (17.62, 8.40%) | 68.51 / 72.21 | 250.0 / 263.3 | 0.818 (93.1%) | 2.46% (20.2) | continuity |
| `prefix_6pct` (`2`) | 0.0625 (13.11) | 2,322,415 (0.153) | 0.177 | 37.16 / 52.43 | 26.90 (20.88, 9.96%) | 68.04 / 72.02 | 250.5 / 264.3 | 0.738 (95.1%) | 5.36% (25.2) | Q1:FAIL (`vis/n`) |
| **`prefix_4pct` (`2`)** | **0.0400 (8.39)** | **2,094,218 (0.138)** | **0.250** | **33.51 / 33.55** | **36.41 (28.71, 13.69%)** | **73.82 / 77.72** | **276.8 / 291.2** | **0.677 (96.6%)** | **8.34% (32.3)** | **Q1:PASS** |
| **`prefix_2p5pct` (`2`)** | **0.0250 (5.24)** | **1,701,927 (0.112)** | **0.325** | **27.23 / 20.97** | **45.72 (37.50, 17.88%)** | **76.51 / 80.08** | **281.8 / 294.0** | **0.610 (96.4%)** | **12.55% (34.4)** | **Q1:PASS** |
| `prefix_1p5pct` (`2`) | 0.0156 (3.28) | 1,375,297 (0.091) | 0.420 | 22.00 / 13.11 | 81.88 (72.24, 34.45%) | 107.06 / 110.24 | 410.2 / 421.5 | 0.562 (96.9%) | 18.98% (40.4) | Q1:FAIL (`U_1/n`) |
| **`top_2gram` (`2`)** | **0.0457 (9.59)** | **1,926,377 (0.127)** | **0.201** | **30.82 / 38.34** | **35.93 (29.75, 14.19%)** | **70.25 / 73.74** | **264.6 / 277.9** | **0.758 (95.3%)** | **7.42% (25.9)** | **Q1:PASS** |
| **`top_3gram` (`2`)** | **0.0272 (5.70)** | **1,743,680 (0.115)** | **0.306** | **27.90 / 22.79** | **43.25 (35.21, 16.79%)** | **74.53 / 77.90** | **279.4 / 291.7** | **0.660 (96.7%)** | **12.14% (33.7)** | **Q1:PASS** |
| `top2_2gram` (`2`) | 0.0789 (16.55) | 2,202,021 (0.145) | 0.133 | 35.23 / 66.21 | 28.25 (22.92, 10.93%) | 66.83 / 70.18 | 251.5 / 263.0 | 0.831 (93.1%) | 3.86% (22.3) | Q1:FAIL (`vis/n`) |
| `top_2gram_cap16` (`2`) | 0.0848 (17.79) | 3,475,990 (0.230) | 0.195 | 55.62 / 71.16 | 24.91 (19.23, 9.17%) | 87.14 / 93.75 | 313.7 / 336.6 | 0.635 (95.1%) | 7.03% (23.8) | Q1:FAIL (`vis/n`) |
| `fbucket_top1_cap16` (`2`) | 0.1656 (34.73) | 3,261,629 (0.215) | 0.094 | 52.19 / 138.90 | 20.28 (16.14, 7.70%) | 78.46 / 84.46 | 282.5 / 304.3 | 0.832 (91.3%) | 3.32% (17.3) | diagnostic |
| `f1a_repair_inl16` (`2`) | 0.0432 (9.07) | 6,686,563 (0.442) | 0.738 | 106.99 / 36.26 | 13.71 (1.27, 0.61%) | 125.59 / 130.48 | 460.2 / 476.0 | 0.181 (98.5%) | 1.36% (52.1) | **Q2:FAIL** |
| `f1b_repair_unb` (`2`) | 0.0271 (5.68) | 5,668,471 (0.374) | **0.998** | 90.70 / 22.73 | 61.18 (10.97, 5.23%) | 156.26 / 160.63 | 604.4 / 620.0 | 0.002 (100%) | 3.36% (210.5) | **Q2:FAIL** |

### Exact decomposition (`d = inf` base, primary 233 blocks) and 116-block held-out comparison with `F1a`/`F1b`

| family | primary `a` | primary `d_reach` | primary `e_reach` | primary `B_0` | primary `edge8` (MB) | held-out `m` (vis) | held-out `B_bal(d=2)` | held-out `tot4` / `tot8` (MB) | held-out `edge8` (MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `l_le_16` | 544,612 | 13,894,026 | 0 | 14,438,638 | 115.26 | 13,525,480 | 7,155,925 (`inf`) | 118.73 / 119.12 | 58.73 |
| `fbucket_top1` | 428 | 1,862,221 | 12 | 1,862,661 | 156.76 | 15,667,867 | 1,221,374 | 33.34 / 34.84 | 77.97 |
| **`top_2gram`** | **450** | **1,607,581** | **6** | **1,608,037** | **81.26** | **4,749,592** | **960,384** | **35.40 / 37.15** | **40.78** |
| **`top_3gram`** | **459** | **1,489,420** | **2** | **1,489,881** | **72.80** | **2,832,044** | **868,627** | **37.70 / 39.39** | **36.82** |
| `prefix_4pct` | 456 | 1,775,225 | 163 | 1,775,844 | 77.76 | 4,176,051 | 1,048,710 | 37.13 / 39.10 | 39.03 |
| `prefix_2p5pct` | 460 | 1,502,863 | 184 | 1,503,507 | 73.82 | 2,610,070 | 853,547 | 38.17 / 39.96 | 36.75 |
| `top_2gram_cap16` | 1,207,258 | 1,938,552 | 6 | 3,145,816 | 109.30 | 8,842,704 | 1,729,534 | 43.34 / 46.63 | 54.33 |
| `f1a_repair_inl16` | 2,762,851 | 3,846,006 | 12,233 | 6,621,090 | 59.76 | 4,557,961 | 3,303,992 | 62.40 / 64.89 | 30.25 |
| `f1b_repair_unb` | 2,654,089 | 2,998,366 | 16,016 | 5,668,471 | 92.67 | 2,791,965 | 2,784,661 | 78.44 / 80.64 | 47.25 |

*(Held-out `f1a_repair_inl16` `m = 4,557,961` and `f1b_repair_unb` `m = 2,791,965` match `catalog.json`'s `F1a` `4,534,061` and `F1b` `2,779,132` within `0.5%`, reflecting deterministic RePair tie-breaking. All-431-block totals match primary closely.)*

## Key structural findings

1. **Q1 PASS — Single contiguous `k`-gram BWT intervals match `F1a`/`F1b` visit counts inside compact `d = 2` balanced band tables:** Four of eight decision-bearing cells (`top_2gram`, `top_3gram`, `prefix_4pct`, `prefix_2p5pct`) clear all four frozen criteria. On the 116 held-out blocks:
   - **`top_2gram` (`d = 2`)** achieves **`4.75 M` visits** (`2.85×` fewer than `l_le_16`, matching `F1a`'s `4.56 M`), **`0.00%` literals**, **`B_bal / m = 0.202 < 0.25`** (genuine band compression: `16B = 15.37 MB < 4m = 19.00 MB`), `ff/vis = 0.781` (`94.8%` `<= 2`, `ff_max = 4`), `tot4 = 35.40 MB` (`261.4 KiB/blk` med), and a **`28.5 KiB/blk` L1d-hot reused dictionary core serving `92.6%` of visits**;
   - **`top_3gram` (`d = 2`)** achieves **`2.83 M` visits** (`4.78×` fewer than `l_le_16`, matching `F1b`'s `2.79 M` to `1.4%`!), **`0.00%` literals**, `B_bal = 0.116 r`, `ff/vis = 0.662` (`96.7%` `<= 2`, `ff_max = 4`), and **`tot4 = 37.70 MB` (`tot8 = 39.39 MB`, `278.4 KiB/blk` med)** — **smaller in total bytes than `F1b`'s `edge8 = 47.25 MB`**! Moreover, because `top_3gram` sits just past the exact `16B = 4m` crossover (`m/n ≈ 4.0%`, `prefix_4pct`: `B_bal/m = 0.250`), its direct `4 B/anchor` row-indexed edge table is also compact (`edge8 = 36.82 MB` on held-out, zero RePair pass!).
2. **Exact transcript phase transition between `2.5%` and `1.56%` density (`prefix_1p5pct` FAIL):** Below `m/n ≈ 2.5%` (mean return word `~40 B`), one-use bytes jump abruptly from `U_1 = 37.50 MB (17.88% n)` at `prefix_2p5pct` to **`72.24 MB (34.45% n)`** at `prefix_1p5pct` (failing Criterion 4), as return spans cross unique entity identifiers/values.
3. **Why naive interior length-capping (`*_cap16`) backfires:** Inserting anchors every 16 steps along long orbits explodes contiguous components (`a: 450 -> 1,207,258` on `top_2gram_cap16`), nearly doubling `B_bal` (`1.93 M -> 3.48 M`), raising visits `1.86×`, and worsening `tot8` (`73.74 -> 93.75 MB`) despite trimming `U_1` by `10.5 MB`.
4. **Q2 OBSTRUCTION — Exact band-vs-contraction separation for `F1a`/`F1b`:** RePair phrase contraction scatters surviving anchors into `2.65–2.76 M` tiny components (`a` is `5,782×` larger than `top_3gram`), driving `B_bal / m = 0.738` (`F1a`) and **`0.9975`** (`F1b`, `99.75%` singleton bands with `0` balancing splits). Consequently `16 · B_bal` is **`2.95×` (`F1a`) and `3.99×` (`F1b`) larger than `4 · m`**. RePair anchor sets require `4 B/anchor` row edges, never `16 B` return bands.

## Verdicts, honest caveats, and smallest distinct next question

- **Question 1 verdict: PASS (low-visit sparse `d`-balanced BWT interval witness — `top_2gram`, `top_3gram`, `prefix_4pct`, `prefix_2p5pct` at `d = 2`).**
- **Question 2 verdict: OBSTRUCTION (scoped to `F1a`/`F1b` RePair anchor sets — `B_bal / m = 0.738–0.998`, proving structural separation between RePair contraction and return-band compression).**
- **Caveats:** Structural/navigation witness only (zero timings, no constructor cost, no decoder price, no `src/` or `catalog.json` edits). Compared to `F1a`/`F1b`, `top_2gram` and `top_3gram` carry a larger cold 1-use dictionary tail (`U_1 = 14.2–16.8% n`, touched by `7.4–12.1%` of visits vs `1.4–3.4%` on `F1a`/`F1b`) and pay `0.66–0.76` fast-forward steps/visit plus a band table lookup. Real consumer wall time must be measured directly on an uncontended machine.
- **Smallest distinct next question:** On an **uncontended machine** (warm and L3-cold, baseline x86-64 and `-C target-cpu=native`, 1-lane and 4-lane MLP, frozen 116 held-out Wikidata blocks), benchmark prebuilt `d = 2` balanced **`top_2gram`** (`4.75 M` vis) and **`top_3gram`** (`2.83 M` vis) — alongside both **`top_3gram` direct `4 B/anchor` row edges** (`edge8 = 36.82 MB`, zero fast-forward!) and **`fbucket_top1` (`d = 2, 4`)** — directly against `ctrl_shipped_fwd_4lane` (`13.53 M` vis) and `F1a`/`F1b`/`F4a`. Does cutting visits `2.8–4.8×` via a single contiguous `k`-gram BWT interval match `F1a`/`F1b` consumer wall time (with zero RePair grammar pass), or does the `7.4–12.1%` cold 1-use visit tail erase the visit reduction?

[Registration (`e8a0e556`)](../../../research/permutation-product-probes/return-bands-sparse-limits/registration.md) · [Finite checker](../../../research/permutation-product-probes/return-bands-sparse-limits/check_finite.py) · [Finite output (`352229b2`)](../../../research/permutation-product-probes/return-bands-sparse-limits/data/finite_check.txt) · [Rust probe](../../../research/permutation-product-probes/return-bands-sparse-limits/src/main.rs) · [Per-block TSV (`b790817c`)](../../../research/permutation-product-probes/return-bands-sparse-limits/data/census.tsv) · [Summary (`f51a9719`)](../../../research/permutation-product-probes/return-bands-sparse-limits/data/summary.txt)
