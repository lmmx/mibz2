# Frozen protocol addendum: `v5` packed rank table, in-place `elim_packed`, L1d band-cursor cache, and early thin-row guard

**Claim:** `permutation-constructor-golf` (one bounded constructor-cost, scratch, and guard-repair lever on the existing single-round `BandBipartite` online baseline).
**Status:** written and committed before any `v5` held-out timing (RULES C1a). The original [`protocol.md`](protocol.md), [`protocol-v3.md`](protocol-v3.md), and [`protocol-v4.md`](protocol-v4.md) govern everything not restated here; their STOPs and prior receipts stand unchanged. Product identity follows `frontier/atlas/valuations/2026-11-30-first-disposition.md`: `BandBipartite` builds a single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, zero one-use inline words on Wikidata), distinct from RePair's `F1a_repair_inl16` witness.

## What changes (`v5` vs `v2`/`v3`/`v4`)

In `v4` (`2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md`), `DstBand`-order bipartite side-partitioned wiring cut `wire` by `-61.4..-73.3%`, but `v4` failed to establish a cross-build record against `v3` and failed the `guard_runs` `+5%` clause for four measured reasons:
1. **Materialising `row_map[0..m]` (`~466 KiB` L3-resident) added `+27.2 ms` (native) / `+41.4 ms` (baseline) to `rank`** (expanding `kept_bits` bit-by-bit into `m` `u32` slots and patching `elim_spans`), causing `v4` to overlap `v3` by `1.28 ms` on native COLD.
2. **Pre-indexing `band_dense_row` and `dst_dense_col` added `+4.0..+5.0 ms` to `bsort`**, and `census` reloaded `core.bands[ci]` + `band_dense_row[ci]` on every `thin_run` instead of caching per-byte band cursors across runs within the same band.
3. **`LitOnly` replay paid a per-interval skip branch (`tag == 2`) and `mark_guard_r` checks on every interval**, plus `Vec::extend_from_slice` on short spans (`span ≈ 1.7`).
4. **`guard_runs` (`8×200k`, `m ≈ 1,125` thin rows/block, `m / n ≈ 0.56%`) ran `bsort` + `census` + `dense_counts` scan unconditionally**, failing the `+5%` `C` clause (`+8.2..+10.3%`).

`v5` (`run_band_bipartite_v5`, `#![forbid(unsafe_code)]`, standalone crate) addresses all four without modifying `v1`, `v2`, `v3`, `v4`, `open_core.rs`, `src/`, or root `Cargo.toml`:
1. **Elimination of `row_map[0..m]` via single-load packed rank table + in-place `elim_packed` (`rank` + scratch):**
   - Under HW `popcnt` (`#[cfg(target_feature = "popcnt")]`, `-C target-cpu=native`), pack 32 rows per `u64` (`(prefix << 32) | bits32`, `~29 KiB` L1d-resident): one load + one `count_ones()`.
   - Without HW `popcnt` (`#[cfg(not(target_feature = "popcnt"))]`, baseline x86-64), pack 8 rows per `u32` (`(prefix << 8) | bits8`, `~58 KiB` L2-resident, valid for `m < 2^24`) indexed into a 128-byte L1d `POP7` LUT (`mask = (1 << (x & 7)) - 1 <= 0x7F` masks both low bits and bit position in one `AND`, eliminating SWAR popcnt).
   - Overwrite `elim_v` in-place with `elim_packed[ei] = (fc << bits) | rank1(v)` (with 1 sentinel slot at `elim_total` for branchless `Role 1` lookup) using 4-byte `elim_spans32` (`(span << 24) | fused`), freeing all 32 bits for `inline_ok = cfg.compact && !wide` and avoiding `iv_rec4.max(m)` expansion.
2. **Zero-extra-pass `bsort` + L1d 256-entry band-cursor cache + diagonal `idx = 0` skip sentinel (`bsort` + `cens+cut` + `rank`):**
   - Drop `band_dense_row` and `dst_dense_col` passes; skip radix pass 2 when `m <= 1024`.
   - Cache active byte cursors (`b_end`, `b_d1`, and `b_code`/`b_len` for `FullShort`) in L1d 256-entry stack arrays so `core.bands[ci]` is loaded only on band transitions, and write `iv_rec4` into a pre-sized slice (`thin_runs.len() + 2 * nb + 1`) without per-interval `Vec::push` growth checks.
   - In `LitOnly`, exploit the invariant that `(0, 0)` is a self-loop diagonal (`dense_counts[0] == 0` always) to encode skips as `(span << 16) | 0`, removing the skip branch from `LitOnly` replay; replace `mark_guard_r` with `mark.wrapping_sub(j_cur) >= span` only on eliminated intervals.
3. **`DstBand`-order bipartite wiring directly over packed `rank_tbl` + `elim_packed` (`wire`):**
   - `Role 0` (untouched): `out_e[t] = pack_c1 | rank1_v5(rank_tbl, qs[t])`.
   - `Role 1` (`c ∈ A`): branchless `cmov` between `pack_c1 | rj` and `elim_packed[(jt - rj) as usize]` (sentinel-guarded).
   - `Role 2` (`c ∈ B`): word-chunk scan of `kept_bits` with all-zero skip, all-one zero-branch loop, and branchless shift fallback on mixed chunks (avoiding `BSF`/`trailing_zeros` dependency chains on baseline x86-64).
4. **Scale-invariant early thin-row gate (`guard_runs` repair) + `min_mean_reuse = 8` (`guard_random` preserved):**
   - When `cfg.min_cut_frac > 0.0 && u64::from(m) * 32 < n as u64` (`m / n < 3.125%`), fall back directly to `wire_forward_outq` + `emit` before `byte_to_dense`, `bsort`, and `census` (honoring `cfg.four_lane`). Verified `0/117` fallbacks on `train[0..117]`.

## Arms and pre-data comparators

Interleaved in one suite (`--min-cut 0.15`, `min_mean_reuse = 8` for `v4` and `v5`):
- Controls: `ctrl_fwd`, `ctrl_fwd_4lane`
- Prior online comparators (unchanged): `v2_B2_compact`, `v2_B4_lit_only`, `v3_B2_compact`, `v3_B4_lit_only`, `v4_B2_compact`, `v4_B4_lit_only`, `v4_B4_lit_only_4l`
- Candidate arms: `v5_B2_compact`, `v5_B3_compact_4l`, `v5_B4_lit_only`, `v5_B4_lit_only_4l`

## Exactness before timing

On the exact implementation commit, before any held-out timing:
- `cargo test` (debug assertions enabled) and `cargo test --release`: 3/3 pass in both baseline x86-64 and `-C target-cpu=native` builds (zero warnings).
- `band-bipartite-f1a exact wikidata.bz2` (all 23 arms including `v5_*`, in both baseline and native builds): exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `299/299` (13 × 23), guards `184/184` each (8 × 23), Wikidata admitted `5,359/5,359` (233 × 23) with `0` one-use violations, forced non-admitted `4,554/4,554` (198 × 23).

## Machine, toolchain, corpus and cells

- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), single thread pinned (`taskset -c 0`). Load average recorded at run start.
- **Toolchain:** `rustc 1.100.0 (0ef1bc386 2026-11-09)`.
- **Corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, built from `origin/bench-data`).
- **Split:** `train = wikidata[0..117]` (used only during development and gate verification); `held-out = wikidata[117..233]` (`116` blocks, `104,398,845` rows).
- **Cells:** 7 interleaved repeats, WARM and COLD, for both **baseline x86-64** and **`-C target-cpu=native`**, plus the 3 deterministic guard suites (`guard_runs` `8×200k`, `guard_text` `8×40k` BWT, `guard_random` `8×100k` forced; 5 interleaved repeats WARM — same harness sizes as `v1`–`v4` for matched comparison, noting `first-disposition.md`'s size-deviation disclosure relative to `protocol.md` §4).

## Decision rules (strict C2)

1. **Smallest falsifier (`rank`, `bsort`, and scratch levers):** On held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` builds, both `v5_B4_lit_only` and `v5_B2_compact` must reduce median `rank` time by at least **15%** vs matched `v4`, reduce median `bsort` time by at least **30%** vs matched `v4`, and reduce peak scratch (`pk_KiB`) by at least **350 KiB** vs matched `v4` (and vs matched `v3`). Otherwise the `v5` lever is refuted.
2. **New comparable online constructor record (`BandBipartite` single-round product):** `v5_B4_lit_only` (and/or `v5_B2_compact`) establishes a new best comparable online constructor record if, on held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` cells:
   - median `C` is strictly lower than all three matched prior comparators (`v2`, `v3`, and `v4`),
   - `v5`'s `C` `min..max` range does not overlap matched `v2`'s, `v3`'s, or `v4`'s `C` `min..max` range, and
   - `v5`'s peak scratch is strictly lower than both matched `v3`'s and matched `v4`'s peak scratch.
   Otherwise: report the observed difference without claiming a cross-build record.
3. **Full guard repair (`guard_runs` + `guard_random`):** Both `v5_B4_lit_only` and `v5_B2_compact` must achieve `fb_blk = 8/8`, `0` one-use visits, and median `C` within `+5%` of `ctrl_fwd` on `guard_runs` WARM in both builds; achieve `fb_blk = 8/8` and `0` one-use visits on `guard_random` WARM in both builds; and keep `fb_blk = 0/116` and `0` one-use visits on held-out Wikidata.
4. **Decoder H1/H2 and prior STOPs:** Report H1/H2 honestly against controls; prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) remain intact. No decoder claim, no catalogue edit, no workstation queue or spending change.
5. **Marginal-value stop:** One held-out run per build (`baseline`, `native`). No post-data retuning and no rerun to turn an overlap or miss into a pass.
