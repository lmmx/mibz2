# Constructor receipt: `BandBipartite` `v8`, transposed 16-bit B×A table, zero-`q_ranks` branchless elimination, and fused Role-2/elim_packed wiring (`f1a` envelope)

- **Date:** 2026-12-01
- **Claim:** `permutation-constructor-golf`; one bounded distinct `v6` follow-on targeting the dominant `rank` + `wire` pipeline.
- **Verdict:** **PASS (Rule 0, Rule 1, Rule 2, Rule 3) — new unpriced matched cross-build online constructor record within the `f1a` envelope.** `v8` reproduces `v6`'s exact contracted edge table and product bit-for-bit on every tested input, passes all **8/8** primary single-lane held-out cells on both Rule 1 (`rank + wire <= 0.90`, achieving `-12.7%` to `-16.4%` baseline and `-20.5%` to `-21.4%` native) and Rule 2 (`C <= 0.95` and `CE8 < CE6`, achieving `-5.5%` to `-8.9%` `C` baseline and `-9.0%` to `-9.7%` `C` native), and lowers tracked peak scratch in every cell (`-18.5` to `-43.4 KiB`). In `-C target-cpu=native`, all 8/8 cells (single-lane and 4-lane, WARM and EVICT64) have zero-overlap `C` repeat ranges. Still well above decoder break-even (`ΔC = +134.4` to `+164.3 ms`); no production decoder change or catalogue price claim.
- **Contract:** Sampled-cut, single-round `BandBipartite` labelled first-return map in the `f1a` envelope (`tau = 2`, inline words `<= 16 B`, `0%` one-use inline words on Wikidata, exact forward `emit` at 1 and 4 lanes). Distinct from RePair's `F1a_repair_inl16` witness (10.64–11.03 M visits vs 4.53 M) and not a price-linked `catalog.json` row.
- **Kind:** `online`, unpriced.
- **Pre-data protocol:** `a563f12683a1b57007b32717e03417f0d7d764b6`, `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v8.md`.
- **Implementation:** `093eb476756a1ab644fdb5ec682e8cd420a228c6` (`run_band_bipartite_v8` in `src/band_bipartite.rs`, CLI/parity harness in `src/main.rs`, runner/summariser `data/run_v8.py` and `data/summarize_v8.py`). Root baseline `28ef7ac6e0e4dff2540688eb5fcc5164630fe280`; `open_core.rs`, `v1`–`v7`, `src/`, root `Cargo.toml`, and `research/permutation-compression/` are untouched. All code stays within `#![forbid(unsafe_code)]`.
- **Raw evidence:** `research/permutation-constructor-probes/band-bipartite-f1a/data/v8/`: environment, binary SHA-256 digests, dev-split rank sub-phase profile (`dev-rank-profile-baseline.txt`), debug/release unit test logs, full exactness logs, `v6/v8` edge-table parity logs, complete raw phase repeats (`baseline.txt`, `native.txt`), process resource receipts (`*.process.json`), and `summary.csv`.

## Dev-split sub-phase diagnosis (before designing `v8`)

`dev-rank-profile` on the 117-block development split (`wikidata[0..117]`, 3 warm repeats, baseline x86-64, `rustc 1.99.1`, `data/v8/dev-rank-profile-baseline.txt`) decomposed `v6`'s aggregate `rank_build_ns`:

- **`v6_B2_compact` (`107.17 ms` sum):** `kept_init = 0.30 ms` (`0.3%`, `0` `elim_v` reallocs), `elim_walk = 86.68 ms` (`80.9%`), `rank_tbl = 2.71 ms` (`2.5%`), `elim_pack = 17.48 ms` (`16.3%`). Counts: `7,257,390` `thin_runs` (`54.5%` fast-skipped), `3,311,278` inner iterations, `1,629,173` eliminated spans (`49.2%` of inner iterations — near-50/50 branch), `2,814,510` eliminated rows (`21.6%` of `m`), `117/117` `flat_ab`.
- **`v6_B4_lit_only` (`99.36 ms` sum):** `kept_init = 0.28 ms` (`0.3%`, `0` reallocs), `elim_walk = 80.78 ms` (`81.3%`), `rank_tbl = 2.74 ms` (`2.8%`), `elim_pack = 15.56 ms` (`15.7%`). Counts: `7,257,390` `thin_runs` (`56.7%` skipped), `3,150,659` inner iterations, `1,518,351` eliminated spans (`48.2%`), `2,439,878` eliminated rows (`18.7%`), `117/117` `flat_ab`.

## What changed (`v8`)

1. **Transposed 16-bit `B × A` row-major `ab_fused16`:** In `flat_ab` (`(num_a + 1) * num_b <= 16_384`), stores `u16` local minted index `+1` indexed by `bid * (num_a + 1) + aid` with a trailing zero sentinel column. Slicing `bp_row` once per `B`-band keeps every lookup inside 2–4 contiguous L1d cache lines instead of strided 32-bit `A × B` columns.
2. **Zero-`q_ranks`, zero-`elim_v` branchless Phase 3a elimination (`elim_fc16`):** Phase 3a never touches `q_ranks` or `elim_v`. It uses compact `stream: [u32; 256]` (1 KiB) + packed `b_end_aid: [u64; 256]` (2 KiB) cursors, per-`B`-band `mark` hoisting, per-`B`-band `elim_fc16` capacity checks, and branchless `kept_bits` + `elim_fc16` (2 B/eliminated row vs 4 B/span `elim_spans32`) updates.
3. **Fused Pass-1 `Role 2` + `elim_packed` materialisation -> Pass-2 `Role 0/1` wiring:** Pass 1 scans `Role 2` (`B`-bands) once sequentially over `q_ranks`, using split `trailing_zeros()` bit loops on mixed 64-bit chunks to emit kept `Role 2` edges and packed `elim_packed` entries directly (eliminating Phase 3a's `q_ranks` reads and separate `elim_pack` pass). Pass 2 then wires `Role 0` and `Role 1` with `elim_packed` warm in cache. Uses the existing `rank1_v5` table (32-row `u64` under HW `popcnt`, 8-row `u32` + `POP7` under baseline).

## Cell, inputs and exactness

- **Machine & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned single-thread (`taskset -c 0`). The 64 MiB eviction buffer (`EVICT64` label in raw logs) exceeds the VM's 45 MiB L3 cache.
- **Process receipts (single invocation per build, quiet VM):** Baseline `wall_s = 78.45 s`, `user + sys = 77.43 s`, `maxrss = 367,716 KiB`, `loadavg 0.85 -> 1.00`; native `wall_s = 74.80 s`, `user + sys = 74.37 s`, `maxrss = 367,576 KiB`, `loadavg 1.00 -> 1.00`. Binary SHA-256 digests recorded in `data/v8/binaries.sha256`.
- **Corpus:** Canonical Wikidata SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks: 233 admitted, 198 forced non-admitted). Held-out timing evaluates only `wikidata[117..233]` (116 blocks, `104,398,845` rows), 7 interleaved repeats in WARM and EVICT64; guards use 5 WARM repeats.
- **Exactness before timing:** Both baseline and native builds pass `cargo test` 4/4 in debug and release (zero warnings); `exact` passes `5,039/5,039` exhaustive `n = 1..=6` + `5/5` invalid rejections, `494/494` synthetic/multicycle (`13 × 38`), `304/304` each on runs/text/random guards, `8,854/8,854` Wikidata admitted (`0` one-use violations), and `7,524/7,524` forced non-admitted; `v8-exact` passes **`4,550/4,550`** direct `v6/v8` comparisons per build (`4,310` Wikidata + `3 × 80` guards) verifying byte-identical decoded output, bit-identical contracted `edges[..m_final]`, identical `extra` and `lens`, and identical product metrics.

## Primary single-lane held-out results (`wikidata[117..233]`, 7 interleaved repeats)

Times are medians in ms; `rank+wire` and `C+E` are medians of per-repeat sums (`data/summarize_v8.py`), never sums of phase medians. Arrows show matched **`v6 -> v8`**. Controls (`ctrl_fwd`): baseline WARM `149.16` / EVICT64 `149.71 ms` (`C+E 267.28` / `273.79 ms`); native WARM `136.75` / EVICT64 `137.93 ms` (`C+E 256.84` / `260.88 ms`).

| Build / regime / product | `rank+wire` (ratio) | `rank` | `wire` | `C` (ratio) | `C` no-overlap | `C+E` (ratio) | `pk_KiB` |
|---|---:|---:|---:|---:|:---:|---:|---:|
| baseline / WARM / `B2_compact` | `152.52 -> 131.47` (`0.8620`) | `106.49 -> 62.19` | `46.53 -> 69.63` | `342.80 -> 320.90` (`0.9361`) | no (1 spike) | `441.24 -> 416.04` (`0.9429`) | `1768.2 -> 1749.7` |
| baseline / EVICT64 / `B2_compact` | `147.59 -> 127.69` (`0.8652`) | `102.43 -> 60.83` | `45.16 -> 66.82` | `332.15 -> 314.02` (`0.9454`) | no (1 spike) | `427.71 -> 409.27` (`0.9569`) | `1768.2 -> 1749.7` |
| baseline / WARM / `B4_lit_only` | `146.57 -> 122.48` (`0.8356`) | `99.36 -> 57.25` | `47.21 -> 64.78` | `331.14 -> 301.60` (`0.9108`) | no (1 spike) | `442.24 -> 403.04` (`0.9113`) | `1688.3 -> 1646.2` |
| baseline / EVICT64 / `B4_lit_only` | `138.66 -> 121.11` (`0.8734`) | `94.66 -> 57.06` | `43.88 -> 64.75` | `314.92 -> 296.33` (`0.9410`) | **yes (`3.41 ms`)** | `414.38 -> 395.22` (`0.9538`) | `1688.3 -> 1646.2` |
| native / WARM / `B2_compact` | `140.37 -> 111.54` (`0.7946`) | `98.17 -> 55.88` | `42.03 -> 55.14` | `321.81 -> 292.73` (`0.9096`) | **yes (`17.37 ms`)** | `420.20 -> 389.88` (`0.9278`) | `1718.4 -> 1699.8` |
| native / EVICT64 / `B2_compact` | `139.83 -> 110.42` (`0.7897`) | `98.12 -> 55.80` | `41.70 -> 54.82` | `319.34 -> 288.71` (`0.9041`) | **yes (`23.32 ms`)** | `417.91 -> 386.03` (`0.9237`) | `1718.4 -> 1699.8` |
| native / WARM / `B4_lit_only` | `131.68 -> 103.96` (`0.7895`) | `91.12 -> 51.43` | `40.14 -> 51.96` | `304.54 -> 275.08` (`0.9033`) | **yes (`8.81 ms`)** | `406.43 -> 379.37` (`0.9334`) | `1639.7 -> 1596.3` |
| native / EVICT64 / `B4_lit_only` | `130.43 -> 102.57` (`0.7864`) | `90.68 -> 51.22` | `39.97 -> 51.25` | `300.60 -> 272.33` (`0.9060`) | **yes (`16.05 ms`)** | `401.03 -> 376.22` (`0.9381`) | `1639.7 -> 1596.3` |

Secondary 4-lane held-out cells (all 4 native cells pass both rules with zero overlap): native EVICT64 `v8_B3_compact_4l` `C = 292.59` vs `320.47 ms` (`0.9130`, `C+E = 388.65` vs `416.89 ms`), `v8_B4_lit_only_4l` `C = 274.22` vs `302.84 ms` (`0.9055`, `C+E = 372.21` vs `403.60 ms`, `ΔC = +136.29 ms` vs `ctrl_fwd_4lane 252.48 ms`). Baseline EVICT64 `v8_B4_lit_only_4l` passes both with zero overlap (`C = 293.58` vs `317.61 ms`, `0.9243`, `C+E = 389.92`); baseline `v8_B3_compact_4l` is `rank+wire 0.8748` / `C 0.9566` zero-overlap in EVICT64 (`315.36` vs `329.66 ms`) and `0.9027` / `0.9774` in WARM (with one `399.22 ms` preemption outlier).

## Representation, scratch and guards

Products are bit-for-bit identical to `v6`: `B2_compact` `10.642 M` visits, `425.0 KiB/b` rep (`358.4 KiB/b` edges), `246` minted codes/b, `0` one-use, `0/116` fallbacks; `B4_lit_only` `11.033 M` visits, `437.0 KiB/b` rep (`371.5 KiB/b` edges), `176` minted codes/b, `0` one-use, `0/116` fallbacks. Peak scratch drops in every primary cell (`-18.5`/`-18.6 KiB` `B2`, `-42.1`/`-43.4 KiB` `B4`).

- **`guard_runs` (`8×200k`):** `8/8` fallbacks, `0` one-use, `pk_KiB = 1.2` in every arm/build. Primary single-lane `C`: baseline `v8_B2 = 8.81 ms` (`+0.6%`), `v8_B4 = 8.81 ms` (`+0.6%`) vs `ctrl_fwd 8.76 ms`; native `v8_B2 = 8.70 ms` (`-1.4%`), `v8_B4 = 8.65 ms` (`-1.9%`) vs `ctrl_fwd 8.82 ms`. (Secondary baseline `v8_B3_compact_4l = 9.49 ms`, `+8.3%`, from an `a6b` jitter spike `8.91` vs `8.35 ms` before `v8` runs; native `v8_B3_compact_4l = 8.71 ms`, `-1.2%`.)
- **`guard_text` (`8×40k` BWT):** `v8_B2_compact` keeps exact `0.044 M` visits, `173` codes/b, `0` one-use, cutting `C` (`2.54 -> 2.32 ms` baseline, `2.46 -> 2.20 ms` native) and scratch (`143.2 -> 135.4 KiB` baseline, `141.2 -> 133.4 KiB` native); `v8_B4_lit_only` keeps `8/8` fallbacks (`0.96` vs `0.92 ms` baseline; `0.91` vs `0.93 ms` native).
- **`guard_random` (`8×100k` forced):** `8/8` fallbacks, `0` one-use, `394.9 KiB/b` rep (`18.31` / `18.51 ms` baseline, `17.37` / `17.64 ms` native).

## Strict C2 disposition and remaining cost ledger

- **Rule 0 (Exactness & parity):** **PASS** (`4,550/4,550` direct edge-table + product parity per build; full unit and `exact` suites pass).
- **Rule 1 (`rank + wire <= 0.90` and lower scratch):** **PASS 8/8** primary single-lane cells (`0.8356–0.8734` baseline; `0.7864–0.7946` native; `-18.5` to `-43.4 KiB` scratch).
- **Rule 2 (`C <= 0.95` and `CE8 < CE6`):** **PASS 8/8** primary single-lane cells (`C` ratio `0.9108–0.9454` baseline, `0.9033–0.9096` native; zero-overlap on 4/4 native primary cells and baseline EVICT64 `B4_lit_only`; 3 baseline cells have single-repeat preemption overlap, retained without rerun).
- **Rule 3 (Guards):** **PASS** on all primary single-lane arms and all native arms (baseline `v8_B3_compact_4l` `a6b` jitter disclosed above).
- **Rule 4 (Scope & decoder bar):** Unpriced online constructor record within the `f1a` envelope; `ΔC = +134.4 ms` (native EVICT64 `B4_lit_only`) still exceeds decoder break-even (`C+E 372.21` vs `ctrl_fwd_4lane 252.48 ms`). Prior v1–v7 receipts and `#992`/`#1013`/`#1038` STOPs stand unchanged.

**Remaining `ΔC` ledger (native EVICT64 `v8_B4_lit_only`, `+134.40 ms` over `ctrl_fwd`):** `rank` (`51.22 ms`, `38.1%` — still dominated by the `thin_runs` L-order walk), `wire` excess over `ctrl_fwd` (`33.83 ms`, `25.2%`), `cens+cut` incl. `4.40 ms` `qdec` (`30.23 ms`, `22.5%`), `bsort` incl. `dst_dir` (`11.88 ms`, `8.8%`), and `a6a` `thin_runs` overhead (`6.57 ms`, `4.9%`). Next distinct opportunity: eliminating the `thin_runs` L-order walk (e.g., band-level or fused-pass elimination) or reducing `rank1_v5` lookup cost inside `wire`; valuation may disposition this unpriced receipt independently.
