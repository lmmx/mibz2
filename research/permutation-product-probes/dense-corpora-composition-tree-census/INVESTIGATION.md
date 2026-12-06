# Investigation: Dense-corpora composition-tree context selection census

Investigation: `permutation-product-discovery--dense-corpora-composition-tree-census`
Programme: `permutation-product-discovery` · Mechanism: `composition-tree-branch-context-census`
Frozen registration: commit `f5d73d69aaa254acd385617ebcd5436cb0c236fd` ([`registration.md`](registration.md), SHA-256 `2a093389bc1ecea3d409bc861b725e5002bccf1f00bc5b5e952cb16a559525f7`) on base `origin/master` `ee1c8875379c7429a69cdbd2eb4474914e88ea0d`.

## Verdict (strict C2 evaluation against frozen gates)

**SCOPED COMPOSITION-TREE BOUNDARY INVARIANCE OBSTRUCTION (`STOP` on all three dense corpora `docs_md`, `src_rs`, `repo_json`: `0 / 34` blocks pass even for exhaustive in-tree oracles and multi-context antichains) — WITH A SHARP DIRECTIONAL REVERSAL INSIDE THE `Open` REGIME (`r/n ∈ [0.10, 0.20]`).**

1. **Dense corpora (`r/n >= 0.21`, `34` text-panel blocks + `1` dense Wikidata block = `35` blocks, `0 / 35` pass):**
   - Evaluating **every single right-special branch point with `k >= 64` at any depth `d >= 1`** across the complete cyclic composition tree (`329,080` single-context derived BWTs across `docs_md`, `src_rs`, `repo_json` out of `16,120,094` total branch points, max depth `18,701`) PLUS `32` deterministic multi-context prefix-free branch-point antichains (`d_min ∈ {1, 2, 3, 4, 6}`, budgets `3..15%`) AND a per-block greedy oracle antichain (`top-64` branch points) yields **`0 / 35` blocks passing the non-transcript compactness gates (`U_1/n <= 25.0%` AND `derived_tot_B/n <= 0.60`)**:
     - `docs_md` (`13` blocks, `11.47 MB`, `r/n ∈ [0.2391, 0.4341]`): exhaustive single-context oracle floor `derived_tot/n = 0.9399` (`U_1/n = 88.48%`); only `4 / 13` blocks even contain *any* branch point with `U_1/n <= 25%` (`d = 1` `' '`, `k/n = 13.45%`, where `derived_tot/n = 1.4016`); greedy oracle antichain `derived_tot/n = 0.9608` (`U_1/n = 89.17%`).
     - `src_rs` (`10` blocks, `8.17 MB`, `r/n ∈ [0.2848, 0.3520]`): exhaustive single-context oracle floor `derived_tot/n = 0.9977` (`U_1/n = 99.26%`, degenerate `k/n = 0.02%`); **`0 / 10` blocks** even contain *any* branch point in the entire composition tree with `U_1/n <= 25%` (tree-wide `U_1/n` floor is `26.28%` at `d = 1` `' '`, `derived_tot/n = 1.4847`); greedy oracle antichain `derived_tot/n = 1.0046` (`U_1/n = 97.88%`).
     - `repo_json` (`11` blocks, `9.46 MB`, `r/n ∈ [0.2225, 0.3362]`): exhaustive single-context oracle floor `derived_tot/n = 0.8190` (`U_1/n = 64.51%`, `d = 1` `'"'`, `k/n = 4.10%`); only `1 / 11` block has any branch point with `U_1/n <= 25%` (`d = 1` `' '`, `U_1/n = 24.95%`, `derived_tot/n = 1.4860`); greedy oracle antichain `derived_tot/n = 0.8429` (`U_1/n = 66.64%`).
     - `wikidata` dense block `92` (`n = 1,185`, `r/n = 0.3975`): exhaustive oracle floor `derived_tot/n = 0.9072` (`U_1/n = 54.94%`).
2. **Longer, rarer contexts at branch points move in the WRONG direction on every corpus:**
   - Depth-stratified exhaustive oracles (`depth_density_stratified.tsv`) show a strict monotone degradation as depth increases (`d = 1 -> 2 -> 3 -> 4 -> 5..8 -> 9..16 -> >=17`):
     - `repo_json` (non-self-overlapping): `dtot/n = 0.8190 -> 0.9076 -> 0.9145 -> 0.9195 -> 0.9291 -> 0.9707 -> 0.9768`, `U_1/n = 64.51% -> 78.16% -> 79.47% -> 81.07% -> 84.73% -> 95.30% -> 96.49%`.
     - `docs_md` (non-self-overlapping): `dtot/n = 0.9407 -> 0.9506 -> 0.9919 -> 0.9921 -> 0.9921 -> 0.9966 -> 0.9979`, `U_1/n = 87.83% -> 90.26% -> 98.20% -> 98.48% -> 98.53% -> 99.28% -> 99.51%`.
     - `wikidata_heldout_116`: `dtot/n = 0.2523 (d=1) -> 0.2554 (d=2) -> 0.2841 (top_3gram) -> 0.3848 (d=4) -> 0.4635 (d=5..8) -> 0.6015 (d=9..16) -> 0.6218 (d>=17)`, `U_1/n = 13.37% -> 13.79% -> 16.97% -> 29.15% -> 39.20% -> 54.63% -> 57.22%` (`0 / 116` pass `U_1 <= 25%` for `d >= 5`).
   - Reason: descending from `w` to a longer branch point `w' = w · c` strictly subsets occurrences (`I(w') ⊂ I(w)`), concatenating consecutive return words into longer strings whose repetition probability collapses exponentially in `n/k`.
3. **Sharp axis separation — derived-column routing CAN compress on dense JSON/code, but the transcript wall dominates total bytes:**
   - On `repo_json`, `d = 1` `'"'` clears the `<= 0.75x` routing gate on **`11 / 11` blocks** (`r_D/k = 0.403`, `routing/packed = 0.658x`, and `top_2gram` `"  "` hits `r_D/k = 0.215`, `0.470x`, while `d = 8` `",\n    ..."` reaches `r_D/k = 0.111`), yet one-use dictionary bytes (`U_1/n = 64.5..92.9%`) keep `derived_tot/n >= 0.819`.
   - On `src_rs`, `top_2gram` (`"  "`) and `top_3gram` (`"   "`) clear `<= 0.75x` routing on **`10 / 10` blocks** (`r_D/k = 0.290` / `0.436`), purely via self-overlapping indentation runs (`49.9..66.6%` 1-byte visits); non-self-overlapping branch points clear routing on `0 / 10` blocks at every depth.
   - On `docs_md`, `oracle_single_min_rd_over_k` clears routing on `12 / 13` blocks (`r_D/k = 0.307`) only at degenerate rare contexts (`k/n = 0.09%`, `U_1/n = 99.67%`).
4. **The dual-vise obstruction at `r/n >= 0.21` vs the upward move inside `Open` (`0.10 <= r/n <= 0.20`):**
   - Across the full 268-block `r/n` continuum (`234` Wikidata blocks `>= 1024 B` covering `99.9994%` of `wikidata.bz2` + `34` dense-panel blocks), `top_3gram` already crosses `U_1/n > 25%` at **`r/n ≈ 0.109`** (`200/202` pass for `r/n < 0.10`, only `2/18` in `[0.10, 0.13]`, `0/13` in `[0.13, 0.20]`).
   - Moving **UP** the composition tree (shorter, *more* frequent `d = 1` contexts paired with `derived_select_rle_u8` routing) — the opposite of longer/rarer branch points — moves the non-transcript compact boundary from `r/n ≈ 0.11` all the way to **`r/n = 0.200`** inside Wikidata:
     - `d = 1` structural delimiters (`','` / `':'`, `k/n ≈ 3.6%`, `oracle_single_min_derived_tot`) cut held-out Wikidata `derived_tot/n` from `0.2841` (`top_3gram`) to **`0.2523`** (`-11.2%`) and lift passing blocks in `r/n ∈ [0.10, 0.16]` from `2 / 30` to `20 / 30`;
     - `top_1gram` (`'"'`, `d = 1`, `k/n = 15.0%`) + `derived_select_rle_u8` (`r_D/k = 0.059`, `rt/pk = 0.372x`) clears **all three gates on `233 / 233` (100%) of Open-admitted Wikidata blocks**, up to `r/n = 0.2000` (`U_1/n = 24.9%`, `dtot/n = 0.5437` on blk 146; `U_1/n = 9.05%`, `dtot/n = 0.3555` on held-out 116).
   - Immediately past `r/n = 0.21` (`r/n = 0.2225` onward), **both jaws of the vise close**: sparse/deep contexts hit the `U_1/n` transcript wall (`49..99.9%`), while dense/shallow `d = 1` contexts (`k/n = 13.9..20.7%`) still leave `U_1/n = 26.3..30.3%` *and* lose derived-column run clustering (`r_D/k = 0.49..0.85` vs `0.059` on Wikidata, plus `wide_blks` `k > 65535`), driving `derived_tot/n` to `1.26..1.58`.

## Exactness and continuity verification

- **Synthetic exactness (`15` fixtures, `624 / 624` cross-checks, `0` mismatches):** Every branch point in every primitive fixture checked for exact equality between the `O(k log k)` `SA + Kasai LCP` single-context evaluator (with `orig_ptr` split adjustment) and exact `FL`-walk + `HashMap` + byte-exact decode vs `mibz2::bwt::walk`, plus multi-context prefix-free antichains and periodic fixtures (`periodic_16`, `periodic_256`).
- **Real-corpus continuity (`0` bytes discrepancy):**
  - `wikidata_heldout_116` `top_3gram`: `116` blocks, `n = 104,398,845`, `k_i = 2,831,933`, `k_anchor = 2,832,044`, `|V| = 422,682`, `r_D = 741,399`, `U_1/n = 16.9743%`, `derived_select_rle_u8` routing = `5,847,585 B`, `csr32_c32` total = `35,136,640 B` — exact byte match to [`2026-12-01-kgram-flat-frontier.md`](../../../frontier/atlas/products/2026-12-01-kgram-flat-frontier.md) and [`2026-12-06-derived-column-routing.md`](../../../frontier/atlas/products/2026-12-06-derived-column-routing.md).
  - `docs_md`, `src_rs`, `repo_json` `top_1..4gram`: exact match on `vis`, `|V|`, `U_1/n`, and (on all `wide = 0` cells `k = 2..4`) exact byte match on `csr32_total_b` to `kgram-flat-frontier` Part 2.
- **Exhaustive coverage:** `268` primitive single-cycle blocks (`0` non-primitive skipped): `13` `docs_md` (`11,469,536 B`), `10` `src_rs` (`8,174,142 B`), `11` `repo_json` (`9,459,265 B`), `234` `wikidata_all` (`209,698,847 B` = `99.9994%` of `209,700,196 B`; remaining `197` blocks are `< 1024 B` stream-boundary runts summing to `1,349 B`). Total single-context derived BWTs evaluated: **`4,155,485`** (`k >= 64` out of `131,438,467` total right-special branch points).

## Summary tables

### 1. Dense corpora (`docs_md`, `src_rs`, `repo_json`) vs held-out Wikidata (`116` blocks)

| Corpus (`blks`, `r/n` range) | Arm | `k/n` | `iv` | `depth` | `U_1/n` | `csr32/n` | `dtot/n` | `rt/pk` | `r_D/k` | Pass `U_1` / `dtot` / `rt` / `ALL` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **`docs_md`** (`13`, `0.239..0.434`) | `top_1gram` (`' '`) | 13.86% | 1.0 | 1.0 | 28.12% | 1.0547 | 1.5779 | 1.943 | 0.845 | 4 / 0 / 0 / **0** |
| | `top_3gram` | 0.86% | 1.0 | 3.0 | 97.92% | 1.0511 | 1.0586 | 1.216 | 0.961 | 0 / 0 / 0 / **0** |
| | `oracle_single_min_derived_tot` | 1.37% | 1.0 | 2.9 | 88.48% | 0.9556 | **0.9399** | 0.712 | 0.457 | 0 / 0 / 5 / **0** |
| | `oracle_single_min_derived_tot_nt` (`4/13`) | 13.45% | 1.0 | 1.0 | 23.12% | 0.9574 | 1.4016 | 1.826 | 0.786 | 4 / 0 / 0 / **0** |
| | `oracle_single_min_rd_over_k` | 0.09% | 1.0 | 3.3 | 99.67% | 1.0013 | 0.9998 | 0.577 | 0.307 | 0 / 0 / 12 / **0** |
| | `antichain_greedy_oracle_15pct` | 1.51% | 1.8 | 2.0 | 89.17% | 0.9761 | 0.9608 | 0.746 | 0.491 | 0 / 0 / 4 / **0** |
| **`src_rs`** (`10`, `0.285..0.352`) | `top_1gram` (`' '`) | 20.65% | 1.0 | 1.0 | 26.28% | 1.2969 | 1.4847 | 1.227 | 0.489 | 0 / 0 / 0 / **0** |
| | `top_2gram` (`"  "`) | 7.08% | 1.0 | 2.0 | 76.63% | 1.1729 | 1.0439 | 0.544 | 0.290 | 0 / 0 / 10 / **0** |
| | `top_3gram` (`"   "`) | 4.72% | 1.0 | 3.0 | 78.01% | 1.0941 | 1.0356 | 0.690 | 0.436 | 0 / 0 / 10 / **0** |
| | `oracle_single_min_derived_tot` | 0.02% | 1.0 | 5.2 | 99.26% | 0.9976 | **0.9977** | 1.148 | 0.818 | 0 / 0 / 0 / **0** |
| | `oracle_single_min_derived_tot_nt` (`0/10`) | — | — | — | >25% | — | — | — | — | 0 / 0 / 0 / **0** |
| | `antichain_greedy_oracle_15pct` | 0.22% | 1.2 | 2.0 | 97.88% | 1.0032 | 1.0046 | 1.158 | 0.898 | 0 / 0 / 0 / **0** |
| **`repo_json`** (`11`, `0.223..0.336`) | `top_1gram` (`' '`) | 15.67% | 1.0 | 1.0 | 30.31% | 1.1097 | 1.2596 | 1.239 | 0.493 | 1 / 0 / 0 / **0** |
| | `top_3gram` (`"   "`) | 3.01% | 1.0 | 3.0 | 79.83% | 0.9768 | 0.9250 | 0.570 | 0.316 | 0 / 0 / 10 / **0** |
| | `oracle_single_min_derived_tot` (`'"'`) | 4.10% | 1.0 | 1.0 | 64.51% | 0.8751 | **0.8190** | 0.658 | 0.403 | 0 / 0 / 11 / **0** |
| | `oracle_single_min_derived_tot_nt` (`1/11`) | 17.31% | 1.0 | 1.0 | 24.95% | 1.1437 | 1.4860 | 1.494 | 0.620 | 1 / 0 / 0 / **0** |
| | `antichain_greedy_oracle_15pct` | 3.49% | 2.7 | 2.0 | 66.64% | 0.8804 | 0.8429 | 0.732 | 0.478 | 0 / 0 / 8 / **0** |
| **`wikidata_heldout_116`** (`116`, `0.053..0.200`) | `top_1gram` (`'"'`) | 15.01% | 1.0 | 1.0 | **9.05%** | 0.7325 | **0.3555** | 0.372 | 0.059 | 116 / 116 / 116 / **116** |
| | `top_2gram` | 4.55% | 1.0 | 2.0 | 14.27% | 0.3739 | 0.2688 | 0.422 | 0.168 | 108 / 116 / 116 / 108 |
| | `top_3gram` | 2.71% | 1.0 | 3.0 | 16.97% | 0.3366 | 0.2841 | 0.516 | 0.262 | 98 / 116 / 115 / 98 |
| | `oracle_single_min_derived_tot` (`d=1`) | 3.58% | 1.0 | 1.0 | 13.37% | 0.3296 | **0.2523** | 0.461 | 0.207 | 110 / 116 / 116 / 110 |
| | `oracle_single_min_derived_tot_nt` | 4.15% | 1.0 | 1.0 | 12.94% | 0.3475 | 0.2569 | 0.454 | 0.181 | 116 / 116 / 116 / **116** |

### 2. Run-density (`r/n`) phase transition across all `268` blocks

| `r/n` bin | Blocks (`corpora`) | `top_3gram` `U_1/n` | `top_3gram` `dtot/n` | `top_3gram` pass | Oracle `d` | Oracle `U_1/n` | Oracle `dtot/n` | Oracle pass | Any `U_1<=25%` (`dtot/n`) | Best AC `U_1/n` / `dtot/n` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `0.00..0.10` | 202 (`wiki:202`) | 14.62% | 0.2513 | **200/202** | 1.2 | 12.11% | 0.2300 | **202/202** | 202/202 (0.2300) | 12.17% / 0.2444 |
| `0.10..0.13` | 18 (`wiki:18`) | 28.45% | 0.4264 | 2/18 | 1.0 | 21.22% | 0.3667 | **18/18** | 18/18 (0.3667) | 21.02% / 0.3841 |
| `0.13..0.16` | 12 (`wiki:12`) | 34.18% | 0.4975 | 0/12 | 1.0 | 25.99% | 0.4327 | 2/12 | **12/12 (0.5076)** | 27.65% / 0.4388 |
| `0.18..0.20` | 1 (`wiki:1`) | 36.88% | 0.4833 | 0/1 | 2.0 | 34.60% | 0.4768 | 0/1 | **1/1 (0.5437)** | 32.80% / 0.4717 |
| `0.21..0.25` | 4 (`docs:1,repo:3`) | 78.11% | 0.9090 | **0/4** | 1.0 | 50.64% | 0.7269 | **0/4** | 1/4 (1.1673) | 67.84% / 0.8437 |
| `0.25..0.30` | 15 (`docs:2,repo:4,src:9`) | 80.68% | 1.0048 | **0/15** | 3.4 | 85.34% | 0.9256 | **0/15** | 1/15 (1.3141) | 76.13% / 0.9744 |
| `0.30..0.35` | 4 (`repo:4`) | 87.43% | 0.9761 | **0/4** | 1.0 | 78.89% | 0.9135 | **0/4** | 1/4 (1.4860) | 82.23% / 0.9676 |
| `0.35..0.45` | 12 (`docs:10,src:1,wiki:1`) | 93.87% | 1.0658 | **0/12** | 3.6 | 93.39% | 0.9787 | **0/12** | 3/12 (1.4234) | 89.94% / 1.0833 |

## Manifest and caveats

- **Files:** `registration.md`, `Cargo.toml`, `src/main.rs` (`#![forbid(unsafe_code)]`, `cargo fmt --check` & `cargo clippy --release -- -D warnings` clean), `data/{corpus_summary.tsv,depth_density_stratified.tsv,per_block_rn_boundary.tsv,dense_block_winners.tsv,exactness.log,env.txt,SHA256SUMS}`.
- **Caveats:**
  - Census only, zero timings and zero constructor costs charged (per Lead 6 scope: "Use the census only, before any timing").
  - Single-context exhaustive scan covers all right-special branch points with `k >= 64`; any branch point with `k < 64` has mean return-word length `>= n / 63 ≈ 14 KB`, which cannot beat `U_1/n <= 25%` on dense text.
  - Multi-context antichain policies tested `32` deterministic schedules (`b <= 15%`) plus a greedy oracle over top-64 branch points (`d >= 2`); an unrestricted exponentially-large subset of non-contiguous arbitrary rows (such as RePair or `l_le_16`) is outside the prefix-free composition-tree scope tested here. Note that in `antichain_d1_{3,6,10}pct`, the first `d = 1` byte already exceeded the budget (`13.9..20.7%`), so those rows replicate `top_1gram`; `antichain_kw_*` and `antichain_freq_*` for `d >= 2` exercised multi-interval antichains of `2..305` disjoint branch points.
- **Smallest distinct next question:**
  1. **Close dense-corpus context-tree return maps:** Do not spend constructor or timing work trying to extend context-selected derived-BWT return maps into dense non-Open prose/code/JSON (`r/n >= 0.21`). Dense-corpus acceleration requires a non-context-return mechanism (e.g., dense `Segmented` walk / multi-step lookup / L3 locality) rather than choosing deeper branch-point contexts.
  2. **Inside `Open` (`r/n < 0.21`):** The positive discovery here — that shallow `d = 1` structural bytes (`','` / `':'` at `3.6%`, or `'"'` at `15.0%`) paired with `derived_select_rle_u8` (`r_D/k = 0.059..0.207`) beat `top_3gram` on footprint (`0.2523` vs `0.2841`) and extend non-transcript coverage across `0.10 <= r/n <= 0.20` (`233/233` vs `202/233`) — is a concrete hypothesis for **depth-one acquisition / consumer pricing** inside `Open` once an online constructor beats Open.
