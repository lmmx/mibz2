# Constructor receipt: `BandBipartite` `v5`, packed rank table, in-place `elim_packed`, L1d band-cursor cache, and early thin-row guard (`f1a` envelope)

- **Date:** 2026-11-30
- **Claim:** `permutation-constructor-golf`
- **Target product:** single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, 0% one-use inline words on Wikidata, exact production forward `emit` at 1 lane and 4 lanes), matching the [`v1`/`v2`](2026-11-30-band-bipartite-f1a.md), [`v3`](2026-11-30-band-bipartite-f1a-v3-interval-replay.md), and [`v4`](2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md) single-round product. Per `frontier/atlas/valuations/2026-11-30-first-disposition.md`, this product is distinct from RePair's `F1a_repair_inl16` witness (10.08–10.88 M visits vs 4.53 M) and is not a price-linked `catalog.json` row.
- **Kind:** `online`, unpriced.
- **Frozen protocol:** `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v5.md`, committed at `01eba6d7045c6e31256e0a953fa7f339a3045f12` before any `v5` held-out timing.
- **Implementation:** `3f2b47922894ce55c067516dc1d8a3ed964b69fd` (`run_band_bipartite_v5` in `src/band_bipartite.rs`; `#![forbid(unsafe_code)]`, standalone crate, zero edits to `open_core.rs`, `src/`, or root `Cargo.toml`; `v1`–`v4` unchanged).
- **Pin reachability:** both pins sit on `origin/research/constructor-golf-v5-pins`, whose tip is `3f2b47922894ce55c067516dc1d8a3ed964b69fd` and whose parent is `01eba6d7045c6e31256e0a953fa7f339a3045f12`. The merged `src/` tree is byte-identical to `3f2b4792`.
- **Raw logs:** `data/exact_v5.txt`, `data/heldout_v5_baseline.txt`, `data/heldout_v5_native.txt` in `research/permutation-constructor-probes/band-bipartite-f1a/`.

## What changed (`v5`)

1. **Elimination of `row_map[0..m]` via single-load packed rank table + in-place `elim_packed` (`rank` + scratch):** Under HW `popcnt` (`#[cfg(target_feature = "popcnt")]`, `-C target-cpu=native`), packs 32 rows per `u64` (`(prefix << 32) | bits32`, `~29 KiB` L1d-resident). Without HW `popcnt` (baseline x86-64), packs 8 rows per `u32` (`(prefix << 8) | bits8`, `~58 KiB` L2-resident, valid for `m < 2^24`) indexed into a 128-byte L1d `POP7` LUT (`mask = (1 << (x & 7)) - 1 <= 0x7F` masks low bits and bit position in one `AND`, removing SWAR popcnt). Overwrites `elim_v` in-place with `elim_packed[ei] = (fc << bits) | rank1(v)` (+1 sentinel slot at `elim_total`) using 4-byte `elim_spans32`, freeing all 32 edge bits for `inline_ok = cfg.compact && !wide` and avoiding `iv_rec4.max(m)` expansion.
2. **Zero-extra-pass `bsort` + L1d 256-entry band-cursor cache + diagonal `idx = 0` skip sentinel (`bsort` + `cens+cut` + `rank`):** Drops `band_dense_row`/`dst_dense_col` pre-index passes and skips radix pass 2 when `m <= 1024`; caches active byte band cursors in L1d stack arrays (`b_end`, `b_d1`, and `b_code`/`b_len` for `FullShort`) so `core.bands[ci]` is loaded only on band transitions; writes `iv_rec4` into a pre-sized slice (`thin_runs.len() + 2 * nb + 1`); exploits `dense_counts[0] == 0` (the `(0, 0)` self-loop diagonal) to encode `LitOnly` skips as `(span << 16) | 0`, removing the skip branch from `LitOnly` replay; replaces `mark_guard_r` with `mark.wrapping_sub(j_cur) >= span` only on eliminated intervals.
3. **`DstBand`-order bipartite wiring directly over packed `rank_tbl` + `elim_packed` (`wire`):** `Role 0` direct `rank1_v5`; `Role 1` branchless `cmov` between `pack_c1 | rj` and sentinel-guarded `elim_packed[jt - rj]`; `Role 2` word-chunk scan of `kept_bits` with all-zero skip, all-one zero-branch loop, and branchless shift fallback on mixed chunks.
4. **Scale-invariant early thin-row gate (`guard_runs` repair) + `min_mean_reuse = 8` (`guard_random` preserved):** Falls back directly to `wire_forward_outq` + `emit` (honoring `cfg.four_lane`) before `byte_to_dense`/`bsort`/`census` whenever `cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64` (`m / n < 3.125%`; verified `0/117` fallbacks on `train[0..117]`).

## Exactness

Verified in both baseline x86-64 and `-C target-cpu=native` builds (debug and release) on `3f2b4792` before any held-out timing, zero compiler warnings: `cargo test` 3/3 pass and `cargo test --release` 3/3 pass in both builds; `band-bipartite-f1a exact wikidata.bz2` (all 23 arms including `v5_*`) passes exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `299/299` (13 × 23), guards `184/184` each (8 × 23), Wikidata admitted `5,359/5,359` (233 × 23, `0` one-use violations), and forced non-admitted `4,554/4,554` (198 × 23) in both builds.

## Held-out cells

`wikidata[117..233]`, 116 blocks, `104,398,845` rows; 7 interleaved repeats; single thread pinned (`taskset -c 0`); `min_cut_frac = 0.15` (`min_mean_reuse = 8` for `v4` and `v5`). **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Load average at start: `0.84` (baseline), `1.14` (native).

### Baseline x86-64 (COLD, median ms)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 145.84 | 144.16..149.33 | 119.97 | 265.81 | 0.00 | 0.00 | 0.00 | 0.00 | 17.16 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 147.58 | 146.17..159.29 | 112.47 | 260.05 | 0.00 | 0.00 | 0.00 | 0.00 | 17.03 | 13.525 | 518.0 | 798.0 |
| `v2_B2_compact` | 579.94 | 575.46..582.48 | 95.50 | 676.22 | 7.12 | 127.19 | 165.20 | 6.31 | 142.04 | 10.083 | 416.8 | 1997.5 |
| `v3_B2_compact` | 521.46 | 501.40..543.00 | 98.89 | 620.36 | 8.08 | 151.08 | 98.97 | 7.30 | 122.04 | 10.083 | 416.8 | 3340.8 |
| `v4_B2_compact` | 491.31 | 476.81..534.30 | 98.20 | 589.51 | 11.82 | 172.81 | 128.81 | 6.74 | 40.19 | 10.082 | 416.7 | 2940.0 |
| `v5_B2_compact` | **455.13** | **444.75..460.90** | 94.80 | **550.95** | **7.31** | **144.47** | **105.87** | 6.70 | 58.84 | 10.082 | 416.7 | **2755.3** |
| `v5_B3_compact_4l` | **452.81** | **446.02..469.35** | 98.48 | **551.29** | **6.97** | **143.68** | **105.79** | 6.81 | 59.21 | 10.082 | 416.7 | **2757.8** |
| `v2_B4_lit_only` | 519.26 | 513.72..529.01 | 102.12 | 621.38 | 7.18 | 94.71 | 143.52 | 6.28 | 139.19 | 10.883 | 434.6 | 1619.8 |
| `v3_B4_lit_only` | 439.06 | 436.73..460.40 | 99.57 | 538.46 | 7.35 | 106.30 | 77.54 | 6.32 | 114.67 | 10.883 | 434.6 | 3016.4 |
| `v4_B4_lit_only` | 400.47 | 396.73..424.09 | 103.65 | 503.24 | 11.77 | 112.00 | 107.83 | 6.32 | 37.60 | 10.883 | 434.6 | 2533.0 |
| `v5_B4_lit_only` | **377.60** | **370.27..394.13** | 101.35 | **480.23** | **6.99** | **101.40** | **78.48** | 6.27 | 56.21 | 10.883 | 434.6 | **2374.4** |
| `v5_B4_lit_only_4l` | **377.75** | **373.84..404.40** | 103.03 | **480.55** | **6.89** | **101.54** | **78.77** | 6.41 | 56.56 | 10.883 | 434.6 | **2374.4** |

### `-C target-cpu=native` (COLD, median ms; Haswell AVX2 + HW `POPCNT`)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 133.18 | 132.61..136.82 | 121.34 | 254.52 | 0.00 | 0.00 | 0.00 | 0.00 | 17.09 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 135.44 | 134.18..144.43 | 116.29 | 252.79 | 0.00 | 0.00 | 0.00 | 0.00 | 17.56 | 13.525 | 518.0 | 798.0 |
| `v2_B2_compact` | 547.97 | 541.60..553.43 | 97.77 | 645.34 | 7.02 | 131.21 | 173.61 | 5.66 | 103.88 | 10.083 | 416.8 | 1997.5 |
| `v3_B2_compact` | 482.05 | 474.78..501.37 | 96.56 | 578.20 | 7.00 | 151.02 | 107.78 | 5.59 | 80.58 | 10.083 | 416.8 | 3340.8 |
| `v4_B2_compact` | 485.90 | 469.01..504.49 | 99.30 | 585.20 | 11.37 | 167.90 | 128.95 | 6.03 | 41.98 | 10.082 | 416.7 | 2940.0 |
| `v5_B2_compact` | **444.57** | **438.96..453.49** | 95.13 | **539.48** | **6.65** | **151.15** | **101.70** | 5.55 | 53.52 | 10.082 | 416.7 | **2706.7** |
| `v5_B3_compact_4l` | **442.78** | **440.32..460.79** | 98.76 | **542.23** | **6.57** | **150.62** | **101.84** | 5.56 | 53.44 | 10.082 | 416.7 | **2707.9** |
| `v2_B4_lit_only` | 483.71 | 478.95..512.82 | 101.96 | 586.27 | 6.96 | 98.44 | 149.83 | 5.37 | 101.35 | 10.883 | 434.6 | 1619.8 |
| `v3_B4_lit_only` | 417.18 | 411.05..430.85 | 100.58 | 517.36 | 7.11 | 115.01 | 90.03 | 5.43 | 74.63 | 10.883 | 434.6 | 3016.4 |
| `v4_B4_lit_only` | 386.18 | 383.13..430.60 | 104.42 | 490.60 | 10.91 | 103.69 | 106.83 | 5.54 | 38.87 | 10.883 | 434.6 | 2533.0 |
| `v5_B4_lit_only` | **348.18** | **342.83..353.20** | 101.84 | **449.65** | **6.49** | **91.89** | **73.70** | 5.48 | 49.92 | 10.883 | 434.6 | **2324.5** |
| `v5_B4_lit_only_4l` | **349.14** | **345.15..365.89** | 102.58 | **451.19** | **6.57** | **92.44** | **73.78** | 5.33 | 49.74 | 10.883 | 434.6 | **2324.5** |

WARM agrees in direction (`v5_B4_lit_only` `C`: `385.61` vs `v4` `411.68` / `v3` `459.80` / `v2` `536.30` ms baseline; `347.10` [`341.73..348.56`] vs `v4` `389.41` [`379.42..400.67`] / `v3` `415.84` / `v2` `485.09` ms native, zero overlap; `v5_B2_compact` `442.16` [`437.65..450.12`] vs `v4` `468.42` [`463.65..485.48`] / `v3` `483.31` native, zero overlap). Product parity on held-out Wikidata is exact against `v4` (`B4`: `10.883 M` visits, `434.6 KiB/b`, `340` codes/b, `0` fallbacks, `0` one-use; `B2`: `10.082 M` visits, `416.7 KiB/b`, `885` codes/b, `0` fallbacks, `0` one-use).

## Guards (5 interleaved repeats, WARM)

Note: the harness runs `8×200k` runs, `8×40k` text, and `8×100k` forced random (matching `v1`–`v4`; smaller than `protocol.md` §4 as disclosed in `first-disposition.md`).
- **`guard_runs` (`8×200k`) — REPAIRED:** `fb_blk = 8/8`, `0` one-use, `bsort = 0.00`, `cens+cut = 0.00`, `pk_scr = 1.2 KiB`. Baseline `v5_B4_lit_only` `C = 8.60` vs `ctrl_fwd` `8.56 ms` (`+0.5%`), `v5_B2_compact = 8.62 ms` (`+0.7%`); native `v5_B4_lit_only = 8.46` vs `8.51 ms` (`-0.6%`), `v5_B2_compact = 8.48 ms` (`-0.4%`) — all well within the `+5%` clause (repairing `v4`'s `+8.2..+10.3%` failure).
- **`guard_random` (`8×100k` forced) — PRESERVED & FASTER:** `fb_blk = 8/8`, `0` one-use, unchanged `rep = 394.9 KiB/b`; `C` improves further over `v4` (`40.75 -> 38.51 ms` `B4` / `43.68 -> 39.36 ms` `B2` baseline; `40.32 -> 37.79 ms` `B4` / `43.91 -> 40.90 ms` `B2` native).
- **`guard_text` (`8×40k` BWT):** `v5_B2_compact` cuts `C` to `2.64 ms` baseline / `2.65 ms` native (vs `v4` `3.00` / `2.94`, `v3` `3.23` / `3.12`); `v5_B4_lit_only` falls back on `8/8`.

## Strict C2 disposition against `protocol-v5.md`

1. **Rule 1 (Smallest falsifier — `rank`, `bsort`, and scratch clauses): PARTIAL under strict C2.**
   - **`rank` (`>= 15%` vs matched `v4`): PASSED** in all 4 cells (`-27.2%` `B4` / `-17.8%` `B2` baseline; `-31.0%` `B4` / `-21.1%` `B2` native).
   - **`bsort` (`>= 30%` vs matched `v4`): PASSED** in all 4 cells (`-40.6%` `B4` / `-38.2%` `B2` baseline; `-40.5%` `B4` / `-41.5%` `B2` native).
   - **Scratch (`>= 350 KiB` vs matched `v4`): MISSED vs `v4` (PASSED vs `v3`).** `v5` cuts peak scratch vs `v3` by `-642.0 KiB` (`B4`) / `-585.5 KiB` (`B2`) baseline and `-691.9 KiB` (`B4`) / `-634.1 KiB` (`B2`) native, and cuts peak scratch strictly below `v4` in every cell, but the reduction vs `v4` on held-out is `-158.6..-233.3 KiB` (below the frozen `350 KiB` threshold calibrated on `train[0..117]`, where the peak-scratch block had `m > iv_len` so `v4`'s `iv_len.max(m)` expansion added `~220 KiB`, whereas on `heldout[117..233]`'s peak-scratch block `iv_len >= m`). Retained honestly without relaxing C2.
2. **Rule 2 (New comparable online constructor record — cross-build, zero overlap): PASSED DECISIVELY for both `v5_B4_lit_only` and `v5_B2_compact`.**
   - On held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` builds, `v5_B4_lit_only` (`377.60` [`370.27..394.13`] baseline; `348.18` [`342.83..353.20`] native) and `v5_B2_compact` (`455.13` [`444.75..460.90`] baseline; `444.57` [`438.96..453.49`] native) beat all three matched prior comparators (`v2`, `v3`, and `v4`) with **zero `C` `min..max` overlap** and strictly lower peak scratch than both `v3` and `v4` (`2,374.4`/`2,324.5` vs `2,533.0`/`3,016.4 KiB` for `B4`; `2,755.3`/`2,706.7` vs `2,940.0`/`3,340.8 KiB` for `B2`).
3. **Rule 3 (Full guard repair): PASSED 100% in both builds.** `guard_runs` (`8/8` fallback, `+0.5..+0.7%` baseline, `-0.6..-0.4%` native), `guard_random` (`8/8` fallback, `0` one-use), and held-out Wikidata (`0/116` fallback, `0` one-use) all satisfy Rule 3 cleanly.
4. **Rule 4 (Decoder H1/H2 & prior STOPs): H1/H2 still fail.** `v5_B4_lit_only` `ΔC = +231.8 ms` baseline / `+215.0 ms` native; paid `C+E = 480.2` / `449.7 ms` vs `ctrl_fwd` `265.8` / `254.5 ms` and `ctrl_fwd_4lane` `260.1` / `252.8 ms`. Prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) stand untouched; no decoder adoption claim.
5. **Library boundary (`research/permutation-compression`):** Re-checked `src/lib.rs` (unlabelled original-coordinate bijection via `Validated`/`Family::{Array,Packed,Blocks}`). `BandBipartite` constructs a labelled contracted first-return orbit tied to `open_core` thin runs and stays in the standalone constructor probe path with no duplication.

## Phase accounting and next distinct lever

With `v5_B4_lit_only` establishing the new cross-build online constructor record (`348.18 ms` native / `377.60 ms` baseline COLD, `ΔC = +215.0 / +231.8 ms`, all guards clean), the remaining `ΔC` budget on native COLD (`215.0 ms`) concentrates in three places: `cens+cut` (`91.9 ms`, `42.7%` of `ΔC`), `rank` excluding `qdec` (`68.2 ms`, `31.7%` — dominated by `iv_rec4` replay's `if fused != 0` mispredictions and random `q_ranks[zp0]` loads), and `wire` excess over `ctrl_fwd` (`32.8 ms`, `15.3%`). The next distinct constructor lever is cutting `cens+cut` and replay together: e.g., **band-level / sampled digram cut** (estimating the bipartite partition from a bounded sample of `thin_runs` or thick-band intersections to cut `cens+cut` without full-stream `iv_rec4` materialisation, trading `~0.5%` cut weight for `-60..90 ms` and `-250..400 KiB` scratch), or **fusing `qdec` with `bands_by_dst` elimination** so `elim_v` never reads `q_ranks` across 256 cold buckets.
