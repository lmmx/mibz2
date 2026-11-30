# Frozen protocol addendum: `v6` sampled `q_ranks` digram cut, zero-`iv_rec4` single-pass non-`B`-skip elimination, L1d `|A|×|B|` table, and guarded Role 1 / sparse-chunk Role 2 wiring

**Claim:** `permutation-constructor-golf` (one bounded constructor-cost and scratch lever on the single-round `BandBipartite` online baseline).
**Status:** written and committed before any `v6` held-out timing (RULES C1a). The original [`protocol.md`](protocol.md), [`protocol-v3.md`](protocol-v3.md), [`protocol-v4.md`](protocol-v4.md), and [`protocol-v5.md`](protocol-v5.md) govern everything not restated here; their STOPs and prior receipts stand unchanged. Product identity follows `frontier/atlas/valuations/2026-11-30-first-disposition.md`: `BandBipartite` builds a single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, zero one-use inline words on Wikidata, exact production forward `emit`), distinct from RePair's `F1a_repair_inl16` witness.

## What changes (`v6` vs `v2`/`v3`/`v4`/`v5`)

In `v5` (`2026-11-30-band-bipartite-f1a-v5-packed-rank-wiring.md`), `v5_B4_lit_only` established the cross-build record (`348.18 ms` native / `377.60 ms` baseline COLD, `ΔC = +215.0 / +231.8 ms`, peak scratch `2,324.5 / 2,374.4 KiB`), with `89.7%` of native `ΔC` concentrated in three phases:
1. **`cens+cut` (`91.9 ms` `B4` / `151.1 ms` `B2`, `42.7%` of `ΔC`):** walked all `~61,932` `(thin_run ∩ band ∩ dst_band)` intervals/block in L-order, updated a `k_bytes² × 4 B` L2-resident `dense_counts` histogram (plus `PairIdTable` in `B2`), and materialised a 4-byte `iv_rec4` stream (`~250–450 KiB`/block) solely for Phase 3a replay.
2. **`rank` excluding `qdec` (`68.2 ms` `B4` / `96.2 ms` `B2`, `31.7%` of `ΔC`):** replayed all `61,932` `iv_rec4` records across all four `(A/B/untouched) × (A/B/untouched)` combinations, paying L2 `dense_counts` loads and unpredictable `if fused != 0` branches on every interval.
3. **`wire` (`49.9 ms` native / `58.8 ms` baseline `B4`, `+17–24 ms` slower than `v4`):** unconditionally loaded `elim_packed[jt - rj]` on kept `Role 1` rows (serialising `jt - rj` and polluting L1d with L2 `elim_packed` loads), and called `rank1_v5` even on eliminated rows in mixed `Role 2` 64-bit chunks.

`v6` (`run_band_bipartite_v6`, `#![forbid(unsafe_code)]`, standalone crate) addresses all three without modifying `v1`, `v2`, `v3`, `v4`, `v5`, `open_core.rs`, `src/`, or root `Cargo.toml`:
1. **Uniform strided `core.bands` × `q_ranks` sampled digram census (`bsort` + `cens+cut`):**
   - Builds a 32-row O(1) `dst_dir` bucket directory over `bands_by_dst` (`~15 KiB` L1d) and decodes `q_ranks[0..m]` up front (timed inside `census_cut_ns` so `total_c_ns()` accounts for 100% of wall time).
   - Samples `core.bands` at deterministic stride `sample_stride = 16` (exact stride `1` when `m <= 8192`), looking up `w_out(j)` via a register-cached `(prev_dst, prev_end, prev_code)` fast path + `dst_dir`. Because `q_ranks` is a bijection and `j == mark` is excluded, every sampled row is distinct, so requiring `sample_count >= 2` mathematically guarantees `exact_count >= 2` (`0` one-use inline words on single-cycle BWTs) without touching `thin_runs` or materialising `iv_rec4`.
   - Applies a conservative pre-gate (`0.85 × min_cut_frac`) before `dict_mat` and Phase 3a, followed by the exact post-Phase-3a gate (`elim_total >= min_cut_frac * m` and `elim_total >= min_mean_reuse * fused_minted`) with full rollback on failure.
   - Trade-off disclosed up front: sampling omits rare pairs (`exact_count ≲ 25`) that never reach `sample_count >= 2`, producing a sparser minted dictionary (`~168` vs `322` codes/b on `train` `B4`; `~230` vs `787` on `train` `B2`) with a small visit delta (`+1.5%` on `train` `B4`, `+5.2%` on `train` `B2`) while remaining strictly within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, `0` one-use inline words, exact production forward `emit`).
2. **Zero-`iv_rec4` single-pass non-`B`-skip direct elimination + L1d `|A|×|B|` table (`dict` + `rank` + scratch):**
   - Materialises `ab_fused` of size `(num_a + 1) × num_b` (`~8 KiB` L1d in `LitOnly`, with a trailing zero sentinel row so non-`A` codes map directly to zero without an extra branch; hybrid literal flat table + compact minted-only `PairTable` if `(num_a + 1) * num_b > 16_384`).
   - Walks `thin_runs` once in L-order while coalescing consecutive non-`B` bands (`wire_role != 2`) into `skip_end`: thin runs inside non-`B` regions execute a 2-op fast path (`stream[a] += rem; j += rem; continue;`), skipping `b_cur`/`b_end`/`core.bands`/`ab_fused`/`kept_bits`/`q_ranks` completely and advancing `b_cur[a]` lazily on entering a `B`-band. Eliminates `iv_rec4` completely.
3. **Guarded `Role 1` + sparse-chunk `trailing_zeros` `Role 2` wiring (`wire`):**
   - `Role 1` (`c ∈ A`): checks `if kept { pack_c1 | rj } else { elim_packed[(jt - rj) as usize] }`, exploiting L-order monotonicity of `qs[t]` (`kept` clusters in runs; confirmed `-30%` `wire` on `train[0..117]`) to avoid L2 `elim_packed` loads and `jt - rj` chains on kept rows.
   - `Role 2` (`c ∈ B`): iterates mixed 64-bit chunks with `while kb != 0 { let k = kb.trailing_zeros() as usize; kb &= kb - 1; ... }`, skipping `rank1_v5` and `qs_chunk` loads on eliminated rows.
4. **Early thin-row gate (`m / n < 1/32`) and `min_mean_reuse = 8` preserved from `v5`.**

## Arms and pre-data comparators

Interleaved in one suite (`--min-cut 0.15`, `min_mean_reuse = 8` for `v4`, `v5`, and `v6`; `sample_stride = 16` for `v6`):
- Controls: `ctrl_fwd`, `ctrl_fwd_4lane`
- Prior online comparators (unchanged): `v2_B2_compact`, `v2_B4_lit_only`, `v3_B2_compact`, `v3_B4_lit_only`, `v4_B2_compact`, `v4_B4_lit_only`, `v4_B4_lit_only_4l`, `v5_B2_compact`, `v5_B3_compact_4l`, `v5_B4_lit_only`, `v5_B4_lit_only_4l`
- Candidate arms: `v6_B2_compact`, `v6_B3_compact_4l`, `v6_B4_lit_only`, `v6_B4_lit_only_4l`

## Exactness before timing

On the exact implementation commit, before any held-out timing:
- `cargo test` (debug assertions enabled) and `cargo test --release`: 3/3 pass in both baseline x86-64 and `-C target-cpu=native` builds (zero warnings).
- `band-bipartite-f1a exact wikidata.bz2` (all 28 arms including `v6_*`, in both baseline and native builds): exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `364/364` (13 × 28), guards `224/224` each (8 × 28), Wikidata admitted `6,524/6,524` (233 × 28) with `0` one-use violations, forced non-admitted `5,544/5,544` (198 × 28).

## Machine, toolchain, corpus and cells

- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), single thread pinned (`taskset -c 0`). Load average recorded at run start.
- **Toolchain:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)` (resolved by `rust-toolchain.toml`).
- **Corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, built from `origin/bench-data`).
- **Split:** `train = wikidata[0..117]` (used only during development and `sample_stride` / `Role 1` selection); `held-out = wikidata[117..233]` (`116` blocks, `104,398,845` rows).
- **Cells:** 7 interleaved repeats, WARM and COLD, for both **baseline x86-64** and **`-C target-cpu=native`**, plus the 3 deterministic guard suites (`guard_runs` `8×200k`, `guard_text` `8×40k` BWT, `guard_random` `8×100k` forced; 5 interleaved repeats WARM — same harness sizes as `v1`–`v5` for matched comparison).

## Decision rules (strict C2)

1. **Smallest falsifier (`cens+cut`, `wire`, and scratch levers):** On held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` builds, both `v6_B4_lit_only` and `v6_B2_compact` must reduce median `cens+cut` (including `v6`'s upfront `qdec`) by at least **45%** vs matched `v5` `cens+cut`, reduce median `wire` by at least **15%** vs matched `v5` `wire`, and reduce peak scratch (`pk_KiB`) by at least **400 KiB** vs matched `v5`. Otherwise the `v6` lever is refuted.
2. **New comparable online constructor record within the `f1a` envelope:** `v6_B4_lit_only` (and/or `v6_B2_compact`) establishes a new best comparable online constructor record within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, `0` one-use inline words, exact forward `emit`) if, on held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` cells:
   - median `C` is strictly lower than all four matched prior comparators (`v2`, `v3`, `v4`, and `v5`),
   - `v6`'s `C` `min..max` range does not overlap matched `v2`'s, `v3`'s, `v4`'s, or `v5`'s `C` `min..max` range,
   - `v6`'s peak scratch is strictly lower than matched `v3`, `v4`, and `v5` peak scratch, and
   - product preservation holds: `vis_M` stays within `+2.5%` of matched `v5` for `v6_B4_lit_only` and `+6.0%` of matched `v5` for `v6_B2_compact`, with `0` one-use inline words and `0/116` fallbacks on held-out Wikidata. (Recorded transparently as a sampled-cut single-round product rather than byte-identical to `v5`'s full-stream cut.)
   Otherwise: report the observed difference without claiming a cross-build record.
3. **Full guard preservation (`guard_runs` + `guard_random`):** Both `v6_B4_lit_only` and `v6_B2_compact` must achieve `fb_blk = 8/8`, `0` one-use visits, and median `C` within `+5%` of `ctrl_fwd` on `guard_runs` WARM in both builds; achieve `fb_blk = 8/8` and `0` one-use visits on `guard_random` WARM in both builds; and keep `fb_blk = 0/116` and `0` one-use visits on held-out Wikidata.
4. **Decoder H1/H2 and prior STOPs:** Report H1/H2 honestly against controls; prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) remain intact. No decoder claim, no catalogue edit, no workstation queue or spending change.
5. **Marginal-value stop:** One held-out run per build (`baseline`, `native`). No post-data retuning and no rerun to turn an overlap or miss into a pass.
