# Product & Obstruction Pre-Screen: Rank-3 Retained-Row Selection and Atlas Candidates on 233 Open Wikidata Blocks (`10t_par_fused`)

- **Date:** 2026-12-19
- **Owner direction:** `docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md` + Rank-3 amendment (`-25%..-40% m` at `C_add / S_m <= 0.35–0.50×`, ranked via `#3759` `research/cost-map/plan.py` on `10t_par_fused`)
- **Base commit:** `origin/master` `7d1b5da3a` (zero `src/` edits, zero `frontier/atlas/catalog.json` edits)
- **Kind:** Exact 233-block structural count pre-screen, set-associative cache-hierarchy simulation (i9-10900K geometry: 32 KiB 8-way L1d, 256 KiB 4-way L2, 64 B lines), and standalone micro-kernel primitive timing (`rustc 1.99.1`), priced and ranked on `10t_par_fused` using `#3759`'s extended `research/cost-map/plan.py` and `research/cost-map/results/i9-prices.json`. Not a matched-cell i9 catalogue price or decoder adoption claim.
- **Input manifest:** Canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), all 233 Open-admitted blocks (`n = 209,697,662 B`, `m = 26,567,581` at `LIMIT = 16`).
- **Implementation & raw evidence:** `research/cost-map/{calibrate_i9.py,plan.py,test_plan.py,results/i9-prices.json}`, `research/atlas-pricing/search-harness/` (`#![forbid(unsafe_code)]`, binaries `atlas-search-harness`, `inline_width_kernel`, `rank3_row_search`, `fbucket_1hop_kernel`), `research/atlas-pricing/rank_all_10t_par_fused.py`, and `research/atlas-pricing/results/{rank3-wordiet-233.tsv,rank3-direct-233.tsv,fbucket-1hop-233.tsv,relabel-233.tsv,limit-sweep-233.tsv,wordcap-233.tsv,hotbyte-fold-233.tsv,inline-width-233-default.tsv,inline-width-233-native.tsv,atlas-candidates-10t-par-fused.json,atlas-ranking-10t-par-fused.json}`. Full narrative: [`docs/journal/2026-12-19-atlas-paper-pricing.md`](../../../docs/journal/2026-12-19-atlas-paper-pricing.md).

## Exactness (PASS, 233/233 Open Blocks Across All Families)

- **36 `WordIET` row-selection policies (`rank3_row_search`):** Single cycle of exact length `m` spelling exact length `n` on **233/233 Open blocks**; `baseline_L16` reproduces `block-costs.tsv` totals (`m = 26,567,581`, `strips = 755,021`, `steps = 2,668,970`, `puts = 1,647,746`, `bands = 827,858`).
- **7 non-`WordIET` direct contractions (`rank3_row_search`):** Single cycle of exact length `m_new` on **233/233 Open blocks**.
- **10 `F`-bucket 1-hop skip settings (`fbucket_1hop_kernel`, `K=1..24`):** Exact **233/233 FNV-1a byte-exact output hash** (`209,697,662 B`) with standard 4 B/row Open `u32` `edges` + `inline16` speller and 0 `wide` blocks.
- **Row relabelling (`R0`–`R8`) & `INLINE = 16/32/64`:** Verified **233/233 byte-exact** in default (SSE2) and native (AVX2) builds.

## Summary of Candidate Outcomes (`10t_par_fused`, baseline `110.04 ms` / `7.62 GB/s`)

| Candidate family | Best `Δm%` (233 blks) | `10t_par_fused` Wall (GB/s) | `C_add / S_m` | Verdict |
|---|---:|---:|---:|---|
| **0. Oracles / Targets** (`D_alt_2step_lit_oracle`, `TARGET-Rank3`, `R8_oracle_tour`) | `-38.1%` / `-35.0%` / `0.0%` | `96.24` / `100.78` / `100.89 ms` (`8.72` / `8.32` / `8.31`) | oracle / `0.20×` / oracle | **Ceilings only** (`<= 1.0–1.9 ns/elim` bar) |
| **1. `WordIET` row subsets (36 policies)** (`L`/`F` per-byte `LIMIT`, `(L,F)` pairs, `L==F`, `thick_adj`, width windows, adaptive blk) | `-2.4%`..`-40.6%` (`LF_pair_top256_L0`) | `111.73–236.90 ms` (`7.51–3.54`) | `1.46–16.08×` | **STOP — `WordIET` Pareto Law** (`~60 ns/strip` ⇒ global `w > 16` dominates all predicates) |
| **2. Post-wiring direct literal contractions** (`MaxCut` `A→B` static/per-blk, `D_hot{4,8,12,16}_chain_all`) | `-6.1%`..`-21.8%` (`D_hot16`) | `140.68–155.26 ms` (`5.96–5.40`) | `4.83–16.04×` | **STOP — Post-Wiring L2/L3 Gather Wall** (`219–297 ms` VM = `4.46 ns/row` 10T) |
| **3. Monotonic-stream `F`-bucket 1-hop skip** (`FBucket1Hop:K=1..24`, 4B/row, 1 KiB `offset[256]`) | `-0.1%`..`-12.5%` (`K=10`) | `122.29–169.30 ms` (`6.86–4.95`) | `9.51–665×` | **STOP — Wire Vector-Break Wall** (breaks 8-wide AVX2 `vpor` `35.3 ms` → `122–352 ms` VM) |
| **4. Row relabelling (`R1`–`R6` static)** | `0.0%` | `177.47–177.55 ms` (`4.73–4.72`) | `7.4×` oracle | **STOP — Single-Use Conjugation Obstruction** (`6.10 ns/row` 10T vs `0.83 ns/row` `R8` ceiling) |
| **5. Word-length cap (`W_max = 16 B`)** | `+36.9%` | `117.12 ms` (`7.16`) | net loss | **STOP — L2-spill & visit-inflation loss** |
| **6. Inline slot widening (`INLINE = 32 / 64`)** | `0.0%` (`-27.3%` / `-61.3%` `LONG`) | `110.53 / 111.39 ms` (`7.59 / 7.53`) | `1.24–1.30×` | **KILL — Small-kernel check (Zorich rule)** (SSE2 `1.050×`/`1.212×` slower; confirms `#3759` §4.2) |

## Disposition and Smallest Distinct Next Question

- **Disposition:** **Zero** realizable candidates clear `10t_par_fused` baseline (`110.04 ms`) or the Rank-3 gate (`-25%..-40% m` with `C_add / S_m <= 0.35–0.50×`); **no prototype built or queued**, and `frontier/atlas/catalog.json` is untouched.
- **Smallest distinct next question:** Can a SIMD/run-space contraction operating *before* `edges` exists and *without* `WordIET`'s per-strip `~60 ns` arena cost cut `m` by `25–40%` at `<= 1.0–1.9 ns` of 10T CPU per eliminated row (matching `D_alt_2step_lit_oracle`'s `96.24 ms` / `8.72 GB/s` ceiling)?
