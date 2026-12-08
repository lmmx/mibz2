# Constructor receipt: `BandBipartite` `v6`, sampled `q_ranks` digram cut, zero-`iv_rec4` single-pass non-`B`-skip elimination, L1d `|A|×|B|` table, and guarded Role 1 / sparse-chunk Role 2 wiring (`f1a` envelope)

- **Date:** 2026-11-30
- **Claim:** `permutation-constructor-golf`
- **Target product:** sampled-cut single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, `0%` one-use inline words on Wikidata, exact production forward `emit` at 1 lane and 4 lanes). Compared against the exact-census [`v1`/`v2`](2026-11-30-band-bipartite-f1a.md), [`v3`](2026-11-30-band-bipartite-f1a-v3-interval-replay.md), [`v4`](2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md), and [`v5`](2026-11-30-band-bipartite-f1a-v5-packed-rank-wiring.md) single-round constructors (`v6` omits rare pairs with `sample_count < 2`, yielding `+1.38%` visits on `B4_lit_only` and `+5.55%` on `B2_compact`, disclosed transparently below). Per `frontier/atlas/valuations/2026-11-30-first-disposition.md`, this product is distinct from RePair's `F1a_repair_inl16` witness (10.64–11.03 M visits vs 4.53 M) and is not a price-linked `catalog.json` row.
- **Kind:** `online`, unpriced.
- **Frozen protocol:** `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v6.md`, committed at `966e9dbaba33a91b180464e289627cf1b487c148` before any `v6` held-out timing.
- **Implementation:** `f290c6b162e7e59069fdab72c98b306b0f0c4bcc` (`run_band_bipartite_v6` in `src/band_bipartite.rs`; `#![forbid(unsafe_code)]`, standalone crate, zero edits to `open_core.rs`, `src/`, or root `Cargo.toml`; `v1`–`v5` unchanged).
- **Pin reachability:** both pins sit on `origin/research/constructor-golf-v6-pins`, whose tip is `f290c6b162e7e59069fdab72c98b306b0f0c4bcc` and whose parent is `966e9dbaba33a91b180464e289627cf1b487c148`. The merged `src/` tree is byte-identical to `f290c6b1`.
- **Raw logs:** `data/exact_v6.txt`, `data/heldout_v6_baseline.txt`, `data/heldout_v6_native.txt` in `research/permutation-constructor-probes/band-bipartite-f1a/`.

## What changed (`v6`)

1. **Uniform strided `core.bands` × `q_ranks` sampled digram census (`bsort` + `cens+cut`):** Builds a 32-row O(1) `dst_dir` bucket directory over `bands_by_dst`, decodes `q_ranks[0..m]` up front (timed inside `census_cut_ns` so `total_c_ns()` accounts for 100% of wall time), and samples `core.bands` at deterministic stride `16` (exact stride `1` for `m <= 8192`) using a register-cached `(prev_dst, prev_end, prev_code)` lookup. Because `q_ranks` is a bijection and `j == mark` is excluded, `sample_count >= 2` mathematically guarantees `exact_count >= 2` (`0` one-use inline words on single-cycle BWTs) without walking `thin_runs` or materialising `iv_rec4`. Uses a `0.85 × min_cut_frac` pre-gate before `dict_mat`/Phase 3a plus an exact post-Phase-3a gate (`elim_total >= min_cut_frac * m` and `elim_total >= min_mean_reuse * fused_minted`) with full rollback on failure.
2. **Zero-`iv_rec4` single-pass non-`B`-skip direct elimination + L1d `|A|×|B|` table (`dict` + `rank` + scratch):** Materialises `ab_fused` of size `(num_a + 1) × num_b` (with a trailing zero sentinel row mapping non-`A` codes to `0` without an extra branch; hybrid literal flat table + compact minted-only `PairTable` when `(num_a + 1) * num_b > 16_384`). Walks `thin_runs` once in L-order while coalescing consecutive non-`B` bands (`wire_role != 2`) into `skip_end`: runs inside non-`B` regions execute a 2-op fast path (`stream[a] += rem; j += rem; continue;`) with lazy `b_cur[a]` catch-up on entering a `B`-band. Eliminates `iv_rec4` completely.
3. **Guarded `Role 1` + sparse-chunk `trailing_zeros` `Role 2` wiring (`wire`):** `Role 1` (`c ∈ A`) guards `elim_packed[(jt - rj) as usize]` behind `if kept`, exploiting L-order clustering of `kept` along monotonic `qs[t]` to skip L2 `elim_packed` loads on kept rows; `Role 2` (`c ∈ B`) iterates mixed 64-bit chunks with `while kb != 0 { let k = kb.trailing_zeros() as usize; kb &= kb - 1; ... }`, skipping `rank1_v5` and `qs_chunk` loads on eliminated rows.
4. **Early thin-row gate (`m / n < 1/32`) and `min_mean_reuse = 8` preserved from `v5`.**

## Exactness

Verified in both baseline x86-64 and `-C target-cpu=native` builds (debug assertions enabled and release) on `f290c6b1` before any held-out timing, zero compiler warnings: `cargo test` 3/3 pass and `cargo test --release` 3/3 pass in both builds; `band-bipartite-f1a exact wikidata.bz2` (all 28 arms including `v6_*`) passes exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `364/364` (13 × 28), guards `224/224` each (8 × 28), Wikidata admitted `6,524/6,524` (233 × 28, `0` one-use violations), and forced non-admitted `5,544/5,544` (198 × 28) in both builds.

## Held-out cells

`wikidata[117..233]`, 116 blocks, `104,398,845` rows; 7 interleaved repeats; single thread pinned (`taskset -c 0`); `min_cut_frac = 0.15` (`min_mean_reuse = 8` for `v4`–`v6`; `sample_stride = 16` for `v6`). **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Load average at start: `4.03` (baseline — settled to quiet during COLD), `2.22` (native — experienced a concurrent 2-vCPU contention spike mid-COLD; see below).

### Baseline x86-64 (COLD, median ms; quiet cell, `ctrl_fwd = 136.57 ms`)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 136.57 | 135.09..140.84 | 119.88 | 255.62 | 0.00 | 0.00 | 0.00 | 0.00 | 16.77 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 136.55 | 135.32..140.36 | 110.46 | 246.83 | 0.00 | 0.00 | 0.00 | 0.00 | 17.00 | 13.525 | 518.0 | 798.0 |
| `v2_B2_compact` | 583.49 | 577.41..638.00 | 95.27 | 679.05 | 7.29 | 135.44 | 176.50 | 6.16 | 128.58 | 10.083 | 416.8 | 1997.5 |
| `v3_B2_compact` | 512.76 | 502.32..554.86 | 96.74 | 609.90 | 7.72 | 141.38 | 103.75 | 6.49 | 124.96 | 10.083 | 416.8 | 3340.8 |
| `v4_B2_compact` | 491.91 | 479.90..544.71 | 95.42 | 586.89 | 12.39 | 170.92 | 136.23 | 6.60 | 37.65 | 10.082 | 416.7 | 2940.0 |
| `v5_B2_compact` | 462.13 | 447.77..515.28 | 99.03 | 562.20 | 7.38 | 145.44 | 106.72 | 6.20 | 63.66 | 10.082 | 416.7 | 2755.3 |
| `v6_B2_compact` | **331.72** | **328.48..414.16** | 97.18 | **431.31** | 12.28 | **39.90** | 103.25 | 5.46 | **46.04** | 10.642 | 425.0 | **1768.2** |
| `v6_B3_compact_4l` | **332.35** | **328.46..341.15** | 96.78 | **430.13** | 12.32 | **40.05** | 103.48 | 5.46 | **46.04** | 10.642 | 425.0 | **1768.2** |
| `v2_B4_lit_only` | 522.77 | 510.68..656.86 | 103.24 | 626.60 | 7.32 | 103.03 | 154.08 | 6.02 | 126.39 | 10.883 | 434.6 | 1619.8 |
| `v3_B4_lit_only` | 431.62 | 425.12..448.45 | 98.96 | 530.18 | 7.16 | 101.30 | 75.27 | 6.10 | 115.68 | 10.883 | 434.6 | 3016.4 |
| `v4_B4_lit_only` | 392.34 | 387.04..479.92 | 100.10 | 491.98 | 12.02 | 102.37 | 112.84 | 5.77 | 35.31 | 10.883 | 434.6 | 2533.0 |
| `v5_B4_lit_only` | 378.65 | 373.43..404.26 | 97.78 | 476.44 | 7.02 | 101.83 | 79.90 | 5.94 | 60.50 | 10.883 | 434.6 | 2374.4 |
| `v6_B4_lit_only` | **313.41** | **309.22..314.52** | 99.48 | **413.87** | 12.03 | **31.44** | 95.25 | 5.34 | **45.16** | 11.033 | 437.0 | **1692.0** |
| `v6_B4_lit_only_4l` | **315.26** | **311.40..336.78** | 98.78 | **412.67** | 11.91 | **31.25** | 98.37 | 5.73 | **46.09** | 11.033 | 437.0 | **1692.0** |

Note: in `v6`, `qdec` is executed up front and timed inside `cens+cut` (in `v2`–`v5`, `qdec` is timed inside `rank`); `total_c_ns()` accounts for 100% of constructor time in all versions.

### `-C target-cpu=native` (COLD, median ms; **contended cell** — `ctrl_fwd` `145.89..313.19 ms`, median `204.56 ms`; no rerun per Rule 5)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 204.56 | 145.89..313.19 | 159.92 | 364.48 | 0.00 | 0.00 | 0.00 | 0.00 | 21.98 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 219.61 | 145.31..312.81 | 169.64 | 433.92 | 0.00 | 0.00 | 0.00 | 0.00 | 38.84 | 13.525 | 518.0 | 798.0 |
| `v5_B2_compact` | 691.18 | 464.29..1002.64 | 157.09 | 860.89 | 7.92 | 213.14 | 156.56 | 7.57 | 72.97 | 10.082 | 416.7 | 2706.7 |
| `v6_B2_compact` | 352.18 | 323.26..659.40 | 109.78 | 461.96 | 12.63 | **42.41** | 103.60 | 5.75 | **41.76** | 10.642 | 425.0 | **1718.4** |
| `v6_B3_compact_4l` | 428.26 | 322.38..664.73 | 132.26 | 601.93 | 13.80 | **54.04** | 121.63 | 6.35 | 53.49 | 10.642 | 425.0 | **1718.4** |
| `v5_B4_lit_only` | 402.42 | 375.90..887.75 | 105.84 | 506.76 | 9.46 | 114.46 | 84.13 | 6.30 | 57.48 | 10.883 | 434.6 | 2324.5 |
| `v6_B4_lit_only` | 405.40 | 303.05..628.56 | 137.56 | 551.67 | 12.75 | **35.80** | 98.98 | 6.06 | 54.75 | 11.033 | 437.0 | **1642.1** |
| `v6_B4_lit_only_4l` | 483.11 | 302.95..624.44 | 195.64 | 678.75 | 17.34 | **45.49** | 133.06 | 6.47 | **43.88** | 11.033 | 437.0 | **1642.1** |

Diagnostic context from the quieter native WARM cell immediately prior (`ctrl_fwd = 146.04 ms`, `v5_B4 = 381.69`, `v5_B2 = 464.75 ms`): `v6_B4_lit_only` `C = 319.50` (`304.36..470.89`), `v6_B4_lit_only_4l` `308.02` (`302.65..505.77`), `v6_B2_compact` `324.90` (`322.56..486.77`), with `cens+cut` `31.19` vs `103.64 ms` (`-69.9%` `B4`) / `39.10` vs `149.48 ms` (`-73.8%` `B2`) and `wire` `38.73` vs `49.86 ms` (`-22.3%` `B4`) / `39.88` vs `53.46 ms` (`-25.4%` `B2`). Native COLD `min` agrees (`303.05` vs `375.90 ms` `B4`; `323.26` vs `464.29 ms` `B2`), while mid-COLD VM preemption spiked `v6_B4`'s identical `open_core` `a6a+a6b` to `183.68 ms` vs `v5_B4`'s `144.51 ms`. Per Rule 5, no rerun was taken.

## Guards (5 interleaved repeats, WARM)

Note: the harness runs `8×200k` runs, `8×40k` text, and `8×100k` forced random (matching `v1`–`v5`).
- **`guard_runs` (`8×200k`) — PRESERVED:** `fb_blk = 8/8`, `0` one-use, `bsort = 0.00`, `cens+cut = 0.00`, `pk_scr = 1.2 KiB`. Baseline `v6_B4_lit_only` `C = 8.81` vs `ctrl_fwd` `8.80 ms` (`+0.1%`), `v6_B2_compact = 8.29 ms` (`-5.8%`); native `v6_B4_lit_only = 16.78` vs `16.94 ms` (`-0.9%`), `v6_B2_compact = 16.87 ms` (`-0.4%`) — all well within the `+5%` clause.
- **`guard_random` (`8×100k` forced) — PRESERVED & 2.3–2.9× FASTER:** `fb_blk = 8/8`, `0` one-use, unchanged `rep = 394.9 KiB/b`; sampled pre-gate slashes `cens+cut` from `24.96 -> 2.04 ms` (`B4`) / `26.03 -> 2.14 ms` (`B2`) baseline (`C`: `39.70 -> 17.02 ms` `-57.1%` / `40.93 -> 16.91 ms` `-58.7%`, `ΔC = +3.3 ms`) and `54.57 -> 2.13 ms` / `55.21 -> 2.16 ms` native (`C`: `87.06 -> 30.50 ms` / `83.95 -> 38.10 ms`).
- **`guard_text` (`8×40k` BWT):** `v6_B2_compact` cuts peak scratch from `395.7 -> 143.2 KiB` baseline / `393.7 -> 141.2 KiB` native with identical product (`0.044 M` visits, `173` codes/b, `0` 1-use, because `m <= 8192` uses exact stride `1`); `v6_B4_lit_only` falls back on `8/8` (`0.92` vs `v5` `1.18 ms` baseline; `0.98` vs `1.34 ms` native).

## Strict C2 disposition against `protocol-v6.md`

1. **Rule 1 (Smallest falsifier — `cens+cut`, `wire`, and scratch levers): PARTIAL under strict C2.**
   - **`cens+cut` (`>= 45%` vs matched `v5`, including `v6` upfront `qdec`): PASSED ALL 4/4 CELLS** (`-69.1%` `B4` / `-72.6%` `B2` baseline; `-68.7%` `B4` / `-80.1%` `B2` native).
   - **Peak scratch (`>= 400 KiB` vs matched `v5`): PASSED ALL 4/4 CELLS** (`-682.4 KiB` `B4` / `-987.1 KiB` `B2` baseline; `-682.4 KiB` `B4` / `-988.3 KiB` `B2` native — `v6_B2` even drops below `v2`'s `1,997.5 KiB`).
   - **`wire` (`>= 15%` vs matched `v5`): PASSED 3/4 CELLS, MISSED 1/4** (`-25.4%` `B4` / `-27.7%` `B2` baseline; `-42.8%` `B2` native; missed on contended native COLD `B4` at `-4.8%` despite `-22.3%` in native WARM and `-26.0%` on native COLD `v6_B4_lit_only_4l`). Retained honestly per C2 without rerunning.
2. **Rule 2 (Cross-build online constructor record within `f1a` envelope): BASELINE COLD PASSED DECISIVELY FOR BOTH `B4` AND `B2`; CROSS-BUILD NOT ESTABLISHED UNDER STRICT C2.**
   - **Baseline x86-64 COLD (quiet):** `v6_B4_lit_only` (`313.41 ms` [`309.22..314.52`], `-65.24 ms` / `-17.2%` `C` / `-26.9%` `ΔC`, `58.91 ms` zero-overlap gap vs `v5` `373.43..404.26`, `pk = 1,692.0 KiB`, `vis = +1.38%` `< +2.5%`) and `v6_B2_compact` (`331.72 ms` [`328.48..414.16`], `-130.41 ms` / `-28.2%` `C` / `-40.1%` `ΔC`, `33.61 ms` zero-overlap gap vs `v5` `447.77..515.28`, `pk = 1,768.2 KiB`, `vis = +5.55%` `< +6.0%`) both clear every comparator (`v2`–`v5`), scratch, and product-preservation clause (`0` 1-use, `0/116` fallbacks).
   - **Native COLD (contended):** concurrent VM load caused `1.5×–2.3×` preemption spikes (`ctrl_fwd` `145.89..313.19 ms`), overlapping `C` `min..max` ranges (`v6_B4` `303.05..628.56` vs `v5_B4` `375.90..887.75`; `v6_B2` `323.26..659.40` vs `v5_B2` `464.29..1002.64`). Under strict C2 and Rule 5, `v5` stays the formal cross-build record until a quiet native COLD verification (or `v7`) clears both builds without overlap.
3. **Rule 3 (Full guard preservation): PASSED 100% IN BOTH BUILDS.** `guard_runs` (`8/8`, `+0.1%`/`-5.8%` baseline, `-0.9%`/`-0.4%` native), `guard_random` (`8/8`, `0` 1-use, `-57..-59%` `C` baseline), and held-out Wikidata (`0/116` fallback, `0` 1-use) all pass cleanly.
4. **Rule 4 (Decoder H1/H2 & prior STOPs): H1/H2 still fail.** On quiet baseline COLD, `v6_B4_lit_only` `ΔC = +176.8 ms`, `C+E = 413.9 ms` vs `ctrl_fwd` `255.6 ms` and `ctrl_fwd_4lane` `246.8 ms` (`v6_B2_compact` `ΔC = +195.2 ms`, `C+E = 431.3 ms`). Prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) stand untouched; no decoder adoption claim.
5. **Library boundary (`research/permutation-compression`):** Re-checked `src/lib.rs` (unlabelled original-coordinate bijection via `Validated`/`Family::{Array,Packed,Blocks}`). `BandBipartite` constructs a labelled contracted first-return orbit tied to `open_core` thin runs and stays in the standalone constructor probe path with no duplication.

## Phase accounting and next distinct lever

On quiet baseline COLD, `v6_B4_lit_only` reduces `ΔC` from `+242.1 ms` (`v5`) to **`+176.8 ms`** (`v6_B2_compact`: `+325.6 -> +195.2 ms`) and peak scratch by **`-682.4 KiB` (`B4`) / `-987.1 KiB` (`B2`)**. The remaining `+176.8 ms` `ΔC` breaks down as: **`rank` (`95.25 ms`, `53.9%` of `ΔC` — now the single dominant phase)**, `wire` excess over `ctrl_fwd` (`28.39 ms`, `16.1%`), `cens+cut` incl. `5.34 ms` `qdec` (`31.44 ms`, `17.8%`), `bsort` incl. `dst_dir` (`12.03 ms`, `6.8%` — `dst_dir` added `+5.0 ms` over `v5`), and `a6a` `thin_runs` overhead (`8.24 ms`, `4.7%`). Next distinct levers: (a) eliminate the `thin_runs` walk or `elim_v`/`elim_spans32` materialisation inside `rank` (e.g., direct F-order `A`-band elimination or fused `rank`+`wire`), (b) replace the 32-row `dst_dir` build (`+5 ms`) with a coarser 128-row directory or direct binary search on the `5.9k` sampled points, and (c) verify quiet native COLD without concurrent VM contention.
