# Nishimoto–Tabei `d`-balancing on labelled first-return bands: navigation collapses 23–50× at 62–72 MB full bytes, justifying a prebuilt consumer benchmark

**Target / lever.** `d`-balanced labelled first-return bands (`p = FL`, source label `F[x] = L[FL[x]]`, return word `W(x)`, destination `R(x)`, exact contiguous sub-bands of equal `R(x) - x` and `W(x)` with bounded destination span), continuing the [band-bound](2026-11-30-labelled-return-bands.md), [return-band census](2026-11-30-return-band-census.md), and [anchor-alignment](2026-11-30-return-band-alignment.md) receipts. Every cycle intersecting anchor set `A` is preserved in exact cyclic order; cycles disjoint from `A` emit no query or word.

**Frozen before data** at `d30d4eee77cc7463f67a78e830cd84594065a217` ([registration](../../../research/permutation-product-probes/return-bands-balanced/registration.md)).

## Part A — Exact `d`-balancing theorem for arbitrary labelled first-return interval bijections

For any permutation `p` on `[0, n)`, source labelling `L`, nonempty anchor set `A ⊆ [0, n)` with `a(A)` contiguous anchor components, and initial maximal labelled first-return bands `I_0, ..., I_{B_0 - 1}` with pairwise disjoint contiguous output intervals `J_j = [L_j, R_j) ⊆ A`:

1. **Exact span/fast-forward identity (proved).** Let `c(J_j) = |{b : s_b ∈ (L_j, R_j)}|` count input-band left endpoints strictly inside `J_j`, and let `S = sum_j c(J_j)` (initial value `S_0`). Then `span(J_j) = 1 + c(J_j)`, worst-case fast-forward steps from `I_j` equal `c(J_j)` exactly, and `S_0 <= B_0 - a(A)`.
2. **Exact termination & `S_0 / d` split bound (proved).** For any integer `d >= 1`, repeatedly splitting any band `I_j` with `c(J_j) >= 2d + 1` at `p = q_{d+1} - delta_j` (the preimage of the `(d+1)`-st strict interior input start `q_{d+1} ∈ (L_j, R_j)`) preserves `S <= S_0` (removing `q_{d+1}` from `S` while adding `p` to at most one open output interval) and creates two halves each with `c >= d`, increasing `N_{>= d} = |{j : c(J_j) >= d}|` by at least `+1` per split (from `>= 1`). Thus for **any** split order:
   - `T = 0` splits if `S_0 < 2d + 1`;
   - `T <= max(0, floor(S_0 / d) - 1)` splits in general;
   - `B_bal = B_0 + T <= B_0 + floor(S_0 / d) <= B_0 + floor((B_0 - a(A)) / d) <= B_0 · (1 + 1/d)`.
3. **Worst-case navigation & dictionary invariance (proved).** At termination, `c(J_j) <= 2d` (`span(J_j) <= 2d + 1`, `ff_max <= 2d`) on every band, `R(x)`, `W(x)`, and all cycles on `A` are preserved identically, and **zero new distinct words** are created (`dict_bytes` and `W_dist` are strictly invariant).
4. **Cascades and split-order sensitivity (witnessed).** A single non-iterative pass is insufficient: inserting `p` can push a previously light band (`c <= 2d`) over `>= 2d + 1`. Minimal hand-constructed witness at `n = 16, d = 1`: `B_0 = 8 -> B_bal = 10`, `S_0 = 5`, `splits = 2`, `ff_max = 1`, `cascaded = True`. Final `B_bal` also depends slightly on split order while always obeying Claims 1–3 (`seeded_400` `idx = 166, n = 200, d = 1`: FIFO `28`, LIFO `30`, heaviest-first `28`).

**Finite exhaustive check** ([`check_finite.py`](../../../research/permutation-product-probes/return-bands-balanced/check_finite.py), [`finite_check.txt`](../../../research/permutation-product-probes/return-bands-balanced/data/finite_check.txt), SHA-256 `c7d0546e…b102f2e`):
- All `86,870` binary `(BWT, A)` cases (`n = 1..=8`, `d ∈ {1, 2}`): **PASS (0 failures)**;
- All `54,894` ternary `(BWT, A)` cases (`n = 1..=6`, `d ∈ {1, 2}`): **PASS (0 failures)**;
- All `125,162` general `(p, L, A)` cases (`n = 1..=5`, `d = 1`, FIFO/LIFO/heaviest): **PASS (0 failures)**;
- `400` deterministic seeded general/multicycle permutations (`n ∈ {50, 200, 1000}`, `d ∈ {1, 2, 4, 8}`, 3 orders = `4,800` runs): **PASS (0 failures)** (`d = 1`: `227/400` split, max `B_bal/B_0 = 1.5000`, `105` cascades, `26` order diffs; `d = 2`: `124/400` split, max `1.1739`, `10` cascades, `1` order diff; `d = 4`: `11/400` split, max `1.0556`).
*(Note: `n <= 8` binary BWTs and `n <= 5` general permutations have `split_cases = 0` because triggering `c >= 3` requires an interval of length `>= 4` containing 3 interior input starts supplied by distinct bands, which needs `n >= 9` on binary BWTs.)*

## Part B — Real-block `d`-balancing and full word-directory census

**Input.** `corpora/wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (rebuilt via `bench/wikidata.py build` from `origin/bench-data`; `431` blocks, `233` primary blocks with `1/64 <= r/n < 0.21`, `n = 209,697,662` rows, `r = 15,141,602` runs). Standalone probe [`return-bands-balanced`](../../../research/permutation-product-probes/return-bands-balanced/) (`#![forbid(unsafe_code)]`, public `mibz2` API, no `src/` edits, no timings).

**Exactness & invariants (all 431 blocks × 16 cells = 6,896 cells).** Every cell passes byte-identical reconstruction vs `mibz2::bwt::walk`, exact partition of `A`, independent `O(B)` verification of `c_max <= 2d`, `S_final <= S_0 <= B_0 - a`, `T <= max(0, floor(S_0/d) - 1)`, exact `dict_bytes`/`W_dist` invariance across `d`, observed `ff_max <= 2d`, and exact reproduction of `return-band-alignment` on primary `l_le_16` (`m = 26,567,581`, `B = 14,438,638`, `4m + dict = 113.77 MB`), `fbucket_top1` (`B_0 = 1,862,661`), `prefix_12pct` (`B_0 = 2,080,164`), and `all_rows` (`B_0 = 15,141,602`).

### Primary population results (233 blocks, summed over blocks)

Control `l_le_16`: `4m + dict = 113.77 MB` (`W_dist = 186,981`, `+dir4 = 114.52 MB`, `+dir8 = 115.26 MB`, `visits = 26,567,581`, `lit_v = 81.58%`, `1use_v = 0.10%`, `ff/vis = 0.2126`, `ff_max = 15`).

| family | `d` | `B_bal` (`B_bal/B_0`) | `B_bal/r` | `16B` (MB) | `dict` (MB) | `dir4` / `dir8` (MB) | `tot4` / `tot8` (MB) | med `tot4` / `tot8` (KiB/b) | `ff/vis` (`ff_max`) | `ff=0` / `<=2` | frozen rule |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `fbucket_top1` | `inf` | 1,862,661 (`1.000×`) | 0.1230 | 29.80 | 24.38 | 3.06 / 6.11 | 57.24 / 60.29 | 214.6 / 225.9 | 35.1835 (4,240) | 62.0% / 72.5% | diagnostic |
| `fbucket_top1` | `1` | 3,054,410 (`1.640×`) | 0.2017 | 48.87 | 24.38 | 3.06 / 6.11 | 76.31 / 79.36 | 285.4 / 296.3 | 0.5076 (2) | 56.5% / 100.0% | diagnostic |
| **`fbucket_top1`** | **`2`** | **2,461,756 (`1.322×`)** | **0.1626** | **39.39** | **24.38** | **3.06 / 6.11** | **66.82 / 69.88** | **250.5 / 261.6** | **0.8821 (4)** | **51.7% / 91.1%** | **PASS** |
| **`fbucket_top1`** | **`4`** | **2,154,741 (`1.157×`)** | **0.1423** | **34.48** | **24.38** | **3.06 / 6.11** | **61.91 / 64.97** | **232.0 / 243.0** | **1.5462 (8)** | **50.5% / 72.7%** | **PASS** |
| `fbucket_top1` | `8` | 2,001,906 (`1.075×`) | 0.1322 | 32.03 | 24.38 | 3.06 / 6.11 | 59.47 / 62.52 | 223.1 / 234.2 | 2.3465 (16) | 51.5% / 68.7% | FAIL (`ff/vis > 2`) |
| `prefix_12pct` | `inf` | 2,080,164 (`1.000×`) | 0.1374 | 33.28 | 22.43 | 3.70 / 7.41 | 59.42 / 63.12 | 216.3 / 229.5 | 40.8983 (4,231) | 65.2% / 73.5% | diagnostic |
| `prefix_12pct` | `1` | 3,201,803 (`1.539×`) | 0.2115 | 51.23 | 22.43 | 3.70 / 7.41 | 77.37 / 81.07 | 283.4 / 296.4 | 0.4541 (2) | 59.7% / 100.0% | diagnostic |
| **`prefix_12pct`** | **`2`** | **2,648,185 (`1.273×`)** | **0.1749** | **42.37** | **22.43** | **3.70 / 7.41** | **68.51 / 72.21** | **250.0 / 263.3** | **0.8175 (4)** | **53.3% / 93.1%** | **PASS** |
| **`prefix_12pct`** | **`4`** | **2,358,612 (`1.134×`)** | **0.1558** | **37.74** | **22.43** | **3.70 / 7.41** | **63.87 / 67.58** | **233.1 / 246.0** | **1.3954 (8)** | **52.8% / 75.1%** | **PASS** |
| `prefix_12pct` | `8` | 2,213,001 (`1.064×`) | 0.1462 | 35.41 | 22.43 | 3.70 / 7.41 | 61.55 / 65.25 | 224.4 / 237.2 | 2.2585 (16) | 54.1% / 69.3% | FAIL (`ff/vis > 2`) |
| `all_rows` | `inf` | 15,141,602 (`1.000×`) | 1.0000 | 242.27 | 0.00 | 0 / 0 | 242.27 | 875.5 | 7.4752 (3,160) | 70.0% / 85.3% | dense endpoint |
| `all_rows` | `1` | 16,464,039 (`1.087×`) | 1.0873 | 263.42 | 0.00 | 0 / 0 | 263.42 | 954.9 | 0.3835 (2) | 67.8% / 100.0% | dense endpoint |
| `all_rows` | `2` | 15,702,506 (`1.037×`) | 1.0370 | 251.24 | 0.00 | 0 / 0 | 251.24 | 910.0 | 0.5960 (4) | 65.5% / 94.4% | dense endpoint |
| `all_rows` | `4` | 15,372,977 (`1.015×`) | 1.0153 | 245.97 | 0.00 | 0 / 0 | 245.97 | 889.0 | 0.8468 (8) | 65.9% / 86.7% | dense endpoint |
| `all_rows` | `8` | 15,233,906 (`1.006×`) | 1.0061 | 243.74 | 0.00 | 0 / 0 | 243.74 | 881.0 | 1.1879 (16) | 67.5% / 84.7% | dense endpoint |

All-431-block totals match primary closely (`fbucket_top1 d=2`: `tot8 = 69.92 MB`, `ff/vis = 0.8821`; `prefix_12pct d=2`: `tot8 = 72.24 MB`, `ff/vis = 0.8175`; `all_rows d=1`: `1.0873× r`, `ff/vis = 0.3834`).

## Structural findings beyond the headline PASS

1. **Why `all_rows` inflates `7.3×` less than `fbucket_top1` (`+8.7%` vs `+64.0%` at `d = 1`):** Our tighter `S_0 / d` bound explains the gap from one invariant. On `all_rows`, `S_0 = 3,336,099 = 0.220 · B_0` (`78%` of FL-run starts already coincide with output-interval starts), capping inflation at `1 + 0.220/d` (`1.220×` at `d = 1`, actual `1.087×`; `1.055×` at `d = 4`, actual `1.015×`). On `fbucket_top1` (`S_0 / B_0 = 0.872`) and `prefix_12pct` (`S_0 / B_0 = 0.780`), most band starts fall inside wide output images, so splits track `~70–75%` of `S_0 / d`.
2. **Hot dictionary vs cold 1-use tail (resolving Caveat 2's cache question):** Although 1-use words account for `78.5–78.7%` of `dict_bytes`, they account for only **`1.85%` of visits** on `fbucket_top1` (`584,452 / 31,566,751`, `lit_v = 189` = `0.00%`, mean word `6.64 B`) and **`2.46%` of visits** on `prefix_12pct` (`645,161 / 26,212,391`, `lit_v = 2,352` = `0.01%`, mean word `8.00 B`). The remaining `97.5–98.1%` of visits read from the **reused core** (`5.18 MB` = **`21.7 KiB/block`** on `fbucket_top1`; `4.82 MB` = **`20.2 KiB/block`** on `prefix_12pct`), fitting inside 32 KiB L1d, while the entire balanced `tot4` structure (`232–250 KiB/block` median at `d ∈ {2, 4}`) fits inside 256 KiB L2.
3. **Dense move-structure endpoint (`all_rows`):** At `d = 1` (`ff_max = 2`, `ff/vis = 0.384`), a balanced dense FL move table costs `263.42 MB` (`1.256 B/row`, `0.314×` of the `838.79 MB` T-vector) at `1.087× r` bands and zero dictionary.

## Verdict, caveats, and smallest distinct next question

**Verdict against the frozen rule: PASS (balanced structural witness — justifies a prebuilt consumer benchmark; NOT a consumer timing witness or decoder price).** Four of six decision-bearing sparse cells (`{fbucket_top1, prefix_12pct} × {d = 2, 4}`) clear all four criteria: `ff/vis = 0.82–1.55 <= 2.0`, `ff_max <= 2d`, `B_bal = 0.142–0.175 · r <= 0.25 · r` (`B_bal <= 0.101 · m`), full `tot8 = 64.97–72.21 MB <= 113.77 MB` (`0.57–0.63×` of `l_le_16` control), and `visits/n = 0.125–0.151 <= 0.50`. Both `d = 8` cells fail navigation (`ff/vis = 2.26–2.35 > 2.0`).

**Honest consumer caveat:** Unlike `F1a`/`F1b` (`2.78–4.53 M` visits), `fbucket_top1` (`31.57 M` visits) and `prefix_12pct` (`26.21 M` visits) do not reduce visit count below `l_le_16` (`26.57 M`); instead they eliminate the `81.6%` 1-byte literal storm (`lit_v -> 0.00–0.01%`) and cut total representation by `37–43%` into L2 (`~232–263 KiB/block`), at the price of `16 B` band entries, `0.45–1.55` fast-forward steps/visit, and a dictionary lookup per step.

**Scope.** No timings, no constructor cost, no workstation run, no `src/` edits, no `catalog.json` edits (`permutation-atlas-valuation` owns import). Prior STOPs (`#992`, `#1013`, `#1038`, `return-band-census` on `A_w`) remain intact in their own scopes.

**Smallest distinct next question:** Build a matched prebuilt consumer benchmark on the frozen 116 held-out Wikidata blocks (warm and L3-cold, baseline x86-64 and `-C target-cpu=native`, 4-lane MLP alongside 1-lane) comparing `d`-balanced `prefix_12pct` and `fbucket_top1` (`d ∈ {1, 2, 4}`, `tot4` packed layout, zero hidden metadata) and `d`-balanced `all_rows` (`d ∈ {1, 2}`) directly against `ctrl_shipped_fwd_4lane` (`80.21 ms` warm / `125.4 ms` cold) and `F1a`/`F1b`. Does eliminating the literal storm inside a `~232–250 KiB` L2-resident balanced band table beat 4-lane Open in real wall time, or do `26–32 M` band+dict steps lose to `F1a`/`F1b`'s `2.8–4.5 M` contracted visits?

[Registration (`d30d4eee`)](../../../research/permutation-product-probes/return-bands-balanced/registration.md) · [Finite checker](../../../research/permutation-product-probes/return-bands-balanced/check_finite.py) · [Finite output (`c7d0546e`)](../../../research/permutation-product-probes/return-bands-balanced/data/finite_check.txt) · [Rust probe](../../../research/permutation-product-probes/return-bands-balanced/src/main.rs) · [Per-block TSV (`f95e5bcc`)](../../../research/permutation-product-probes/return-bands-balanced/data/census.tsv) · [Summary (`f5b4f8cf`)](../../../research/permutation-product-probes/return-bands-balanced/data/summary.txt)
