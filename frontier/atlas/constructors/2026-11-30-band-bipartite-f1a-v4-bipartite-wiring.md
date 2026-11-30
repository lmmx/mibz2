# Constructor receipt: `BandBipartite` `v4`, branchless bipartite band wiring, reused 4-byte interval stream, and reuse-per-code guard (`f1a` envelope)

- **Date:** 2026-11-30
- **Claim:** `permutation-constructor-golf`
- **Target product:** single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, 0% one-use inline words on Wikidata, exact production forward `emit` at 1 lane and 4 lanes), matching the [`v1`/`v2`](2026-11-30-band-bipartite-f1a.md) and [`v3`](2026-11-30-band-bipartite-f1a-v3-interval-replay.md) single-round product. Per `frontier/atlas/valuations/2026-11-30-first-disposition.md`, this product is distinct from RePair's `F1a_repair_inl16` witness (10.08–10.88 M visits vs 4.53 M) and is not a price-linked `catalog.json` row.
- **Kind:** `online`, unpriced.
- **Frozen protocol:** `research/permutation-constructor-probes/band-bipartite-f1a/protocol-v4.md`, committed at `4582d352000afdde7e8a659f4c86c9a155c10aff` before any `v4` held-out timing.
- **Implementation:** `d859701a60023cf10a6fd39a56ad298e6516a6b4` (`run_band_bipartite_v4` in `src/band_bipartite.rs`; `#![forbid(unsafe_code)]`, standalone crate, zero edits to `src/` or root `Cargo.toml`; `v1`/`v2`/`v3` unchanged).
- **Pin reachability:** both pins sit on `origin/research/constructor-golf-v4-pins`, whose tip is `d859701a60023cf10a6fd39a56ad298e6516a6b4` and whose parent is `4582d352000afdde7e8a659f4c86c9a155c10aff`. The merged `src/` tree is byte-identical to `d859701a`.
- **Raw logs:** `data/exact_v4.txt`, `data/heldout_v4_baseline.txt`, `data/heldout_v4_native.txt` in `research/permutation-constructor-probes/band-bipartite-f1a/`.

## What changed (`v4`)

1. **`DstBand`-order branchless bipartite side-partitioned wiring (`wire`):** Because `A ∩ B = ∅` and every edge `(u -> j)` in band `b` carries `w_out(u) = w_in(j) = b.code()`, each original code gets one `wire_role[c]` during dictionary materialisation (`0` untouched: neither `u` nor `j` eliminated; `1` `c ∈ A`: `u` never eliminated, `j` resolved branchlessly from `row_map[qs[t]]` where eliminated rows store pre-packed `0x8000_0000 | (fc << bits) | rv`; `2` `c ∈ B`: `j` never eliminated, iterating `bands_by_dst` in strictly increasing `dst` order writes `core.edges[ru]` sequentially and branchlessly via `ru += keep` with one sentinel slot).
2. **Reused 4-byte interval stream + L1d `kept_bits` replay (`rank` + scratch):** Census pre-indexes band dense codes (`band_dense_row`, `dst_dense_col`, `u16` with `u16::MAX` sentinel), caches `DstBand` fields in registers, uses a single-shot `mark_guard`, packs `(count << 32) | pid` in `PairIdTable` (`vals: Vec<u64>`), and writes one 4-byte `u32` per interval (`iv_rec4`, no `zp0`, no `iv_pairs`). Replay marks L1d `kept_bits`, builds `prefix`, reuses `iv_rec4` in-place as `row_map[0..m]`, and patches eliminated rows in `row_map` using L1d `rank1(kept_bits, prefix, elim_v[ei])`. Zeroed `dense_counts: Vec<u32>` is reused in-place as `dense_fused`.
3. **Mean reuse-per-code guard (`min_mean_reuse = 8`):** Requires `elim_total >= 8 * cut_pairs` alongside `elim_total >= min_cut_frac * m` before `dict_mat` and `qdec` (selected on `train[0..117]`, where `fb_blk = 0/117`).

## Exactness

Verified in both baseline x86-64 and `-C target-cpu=native` builds (and debug assertions via `cargo +stable test`) on `d859701a` before held-out timing: `cargo +stable test` 3/3 pass, `cargo +stable test --release` 3/3 pass, exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `234/234` (13 × 18 arms), guards `144/144` each, Wikidata admitted `4,194/4,194` (233 × 18 arms, `0` one-use violations), forced non-admitted `3,564/3,564` (198 × 18 arms).

## Held-out cells

`wikidata[117..233]`, 116 blocks, `104,398,845` rows; 7 interleaved repeats; single thread pinned (`taskset -c 0`); `min_cut_frac = 0.15` (`min_mean_reuse = 8` for `v4`). **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`+stable`), corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Load average at start: `1.52` (baseline), `1.14` (native).

### Baseline x86-64 (COLD, median ms)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 139.56 | 138.75..143.46 | 116.72 | 256.00 | 0.00 | 0.00 | 0.00 | 0.00 | 18.59 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 140.29 | 138.66..142.91 | 108.40 | 248.64 | 0.00 | 0.00 | 0.00 | 0.00 | 18.64 | 13.525 | 518.0 | 798.0 |
| `v2_B2_compact` | 575.85 | 572.00..586.89 | 93.14 | 669.77 | 7.29 | 130.84 | 171.08 | 6.28 | 125.66 | 10.083 | 416.8 | 1997.5 |
| `v3_B2_compact` | 534.20 | 525.72..549.37 | 95.57 | 629.42 | 7.55 | 163.38 | 89.30 | 6.36 | 131.95 | 10.083 | 416.8 | 3340.8 |
| `v4_B2_compact` | **482.40** | **480.19..496.38** | 93.25 | 575.46 | 11.17 | 166.50 | 130.94 | 6.27 | **35.22** | 10.082 | 416.7 | **2940.0** |
| `v2_B4_lit_only` | 511.28 | 507.13..526.87 | 98.24 | 609.39 | 7.14 | 98.01 | 148.72 | 5.83 | 121.89 | 10.883 | 434.6 | 1619.8 |
| `v3_B4_lit_only` | 462.60 | 457.82..473.38 | 98.34 | 560.25 | 7.05 | 122.68 | 69.76 | 6.07 | 127.30 | 10.883 | 434.6 | 3016.4 |
| `v4_B4_lit_only` | **395.11** | **391.54..396.94** | 101.49 | **497.19** | 11.12 | 102.61 | 111.13 | 5.92 | **34.06** | 10.883 | 434.6 | **2533.0** |
| `v4_B4_lit_only_4l` | **393.71** | **390.30..404.47** | 99.44 | **492.58** | 11.33 | 102.51 | 110.59 | 5.96 | **33.55** | 10.883 | 434.6 | **2533.0** |

### `-C target-cpu=native` (COLD, median ms; Haswell AVX2 + HW `POPCNT`)

| arm | `C` | `C` min..max | `E` | `C+E` | `bsort` | `cens+cut` | `rank` | `qdec` | `wire` | `vis_M` | `rep` KiB | `pk_scr` KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_fwd` | 139.91 | 138.73..145.39 | 122.74 | 262.92 | 0.00 | 0.00 | 0.00 | 0.00 | 18.62 | 13.525 | 518.0 | 798.0 |
| `ctrl_fwd_4lane` | 141.75 | 139.24..142.68 | 116.83 | 259.29 | 0.00 | 0.00 | 0.00 | 0.00 | 18.66 | 13.525 | 518.0 | 798.0 |
| `v2_B2_compact` | 575.21 | 558.79..589.94 | 100.05 | 675.54 | 7.28 | 139.99 | 182.59 | 5.98 | 99.65 | 10.083 | 416.8 | 1997.5 |
| `v3_B2_compact` | 489.24 | 482.75..497.50 | 98.23 | 587.47 | 7.33 | 148.98 | 99.74 | 6.02 | 88.75 | 10.083 | 416.8 | 3340.8 |
| `v4_B2_compact` | 478.21 | 468.96..489.08 | 98.81 | 577.42 | 12.28 | 163.43 | 124.39 | 5.70 | **34.24** | 10.082 | 416.7 | **2940.0** |
| `v2_B4_lit_only` | 503.66 | 497.40..506.60 | 104.86 | 607.28 | 7.13 | 102.92 | 157.12 | 5.58 | 95.49 | 10.883 | 434.6 | 1619.8 |
| `v3_B4_lit_only` | 419.33 | 415.04..426.58 | 102.57 | 521.83 | 7.13 | 108.78 | 80.50 | 5.66 | 84.69 | 10.883 | 434.6 | 3016.4 |
| `v4_B4_lit_only` | 409.70 | 404.62..416.32 | 105.79 | 514.88 | 12.05 | 117.99 | 107.68 | 5.72 | **32.58** | 10.883 | 434.6 | **2533.0** |
| `v4_B4_lit_only_4l` | 408.77 | 402.58..423.05 | 106.42 | 515.19 | 12.36 | 117.34 | 107.78 | 5.77 | **32.47** | 10.883 | 434.6 | **2533.0** |

WARM agrees in direction (`v4_B4_lit_only` `C`: `392.70` vs `v3` `465.72` vs `v2` `512.04` ms baseline, zero overlap; `405.11` [`400.11..411.70`] vs `v3` `417.58` [`416.48..418.73`] vs `v2` `504.62` ms native, zero overlap). Product parity on held-out Wikidata: `B4` is identical (`10.883 M` visits, `434.6 KiB/b`, `340` codes/b, `0` fallbacks, `0` one-use); `B2` differs by `0.01%` (`10.082` vs `10.083 M` visits, `416.7` vs `416.8 KiB/b`) from deterministic flat-scan tie-break order in `solve_max_directed_cut`.

## Guards (5 interleaved repeats, WARM)

Note: the harness runs `8×200k` runs, `8×40k` text, and `8×100k` forced random (matching `v1`/`v2`/`v3`; smaller than `protocol.md` §4 as disclosed in `first-disposition.md`).
- **`guard_random` (`8×100k` forced) — REPAIRED:** `v4_B4_lit_only` and `v4_B2_compact` both achieve **`fb_blk = 8/8`**, **`0` one-use fused visits** (down from `18,949`), unchanged `rep = 394.9 KiB/b` (eliminating `v1`–`v3`'s `443.6 KiB/b` bloat), and cut `C+E` from `75.3–80.8 ms` down to `44.47–49.31 ms`.
- **`guard_text` (`8×40k` BWT):** `v4_B2_compact` cuts `C` to `3.00 ms` baseline / `2.95 ms` native (vs `v3` `3.33` / `3.20`, `v2` `3.62` / `3.64`, with `wire` dropping `0.63 -> 0.13 ms`); `v4_B4_lit_only` falls back on `8/8`.
- **`guard_runs` (`8×200k`) — FAILS `+5%` CLAUSE:** `fb_blk = 8/8`, `0` one-use, but `v4_B4_lit_only` `C` is `9.34` vs `8.63 ms` (`+8.2%`) baseline and `9.46` vs `8.58 ms` (`+10.3%`) native (`v4_B2_compact` `+10.1%` both). Pre-indexing bands (`+0.08 ms`) and scanning `dense_counts[0..k^2]` (`+0.16 ms`) add fixed overhead on tiny-`m` thick-run blocks.

## Strict C2 disposition against `protocol-v4.md`

1. **Rule 1 (Smallest falsifier — `wire` lever): PASSED decisively.** COLD `wire` falls **`-73.2%` (`B4`) and `-73.3%` (`B2`)** on baseline x86-64 (required `>= 50%`) and **`-61.5%` (`B4`) and `-61.4%` (`B2`)** on `-C target-cpu=native` (required `>= 35%`), bringing `wire` down to `32.6–35.2 ms` (within `1.8×` of `ctrl_fwd`'s `18.6 ms`).
2. **Rule 2 (Cross-build new record): PARTIAL — NOT ESTABLISHED CROSS-BUILD under strict C2.**
   - Against `v2` (the prior established record): `v4` beats `v2` with zero `C` overlap in **both** builds (`-116.2 ms` / `-22.7%` baseline, `-94.0 ms` / `-18.7%` native for `B4`; `-93.5 ms` / `-16.2%` baseline, `-97.0 ms` / `-16.9%` native for `B2`).
   - Against `v3` (the un-recorded interval-replay comparator): `v4` beats `v3` with zero `C` overlap and lower peak scratch (`-483 KiB` `B4`, `-401 KiB` `B2`) on **baseline x86-64 COLD** (`391.54..396.94` vs `457.82..473.38` for `B4`; `480.19..496.38` vs `525.72..549.37` for `B2`) and on native WARM for `B4`, **but overlaps `v3` on native COLD** by `1.28 ms` (`404.62..416.32` vs `415.04..426.58` for `B4`) and `6.33 ms` (`468.96..489.08` vs `482.75..497.50` for `B2`). Per Rule 5, no rerun is taken.
3. **Rule 3 (Guards): MIXED.** `guard_random` is repaired (`8/8` fallback, `0` one-use visits) and held-out Wikidata keeps `0/116` fallbacks and `0` one-use visits, but `guard_runs` exceeds the `+5%` `C` bound (`+8.2..+10.3%`).
4. **Rule 4 (Decoder H1/H2 & prior STOPs): H1/H2 still fail.** `v4_B4_lit_only` `ΔC = +255.5 ms` baseline / `+269.8 ms` native; paid `C+E = 497.2` / `514.9 ms` vs `ctrl_fwd` `256.0` / `262.9 ms` and `ctrl_fwd_4lane` `248.6` / `259.3 ms`. Prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) stand intact. No decoder adoption claim.
5. **Library boundary (`research/permutation-compression`):** Inspected `src/lib.rs` (exact unlabelled original-coordinate bidirectional navigation via `Validated`/`Family::{Array,Packed,Blocks}`). `BandBipartite` constructs a labelled contracted first-return orbit tied to `open_core` thin runs; per `frontier/atlas/README.md`, it remains in the standalone constructor probe path with no library duplication.

## Phase accounting and next distinct lever

On native COLD (`-C target-cpu=native` with HW `POPCNT`), `v4_B4_lit_only` saves `-52.1 ms` in `wire` (`84.69 -> 32.58 ms`), but gives back `+27.2 ms` in `rank` (building `row_map[0..m]` + moving `elim_v` `rank1` into `rank`), `+9.2 ms` in `cens+cut`, and `+4.9 ms` in `bsort` — explaining why native net gain over `v3` is only `-9.6 ms` vs `-67.5 ms` on baseline x86-64 (where `v3` paid SWAR popcnt in `wire`). The smallest distinct next lever on this product is: (a) combine `v4`'s `DstBand`-order `wire_role` partitioning directly with L1d `kept_bits`+`prefix` + in-place pre-packed `elim_v` (avoiding the `+27 ms` `row_map` materialisation on HW-`POPCNT` targets and keeping peak scratch near `v2`), and (b) add an early `m/n` thin-row gate before `sort_bands_by_dst` to eliminate `guard_runs` overhead.
