# Frozen diagnostic: v8 transposed 16-bit B×A table, zero-`q_ranks` branchless elimination, and fused Role-2/elim_packed wiring

Claim: `permutation-constructor-golf`. Written and committed before any v8 held-out timing. Existing v1–v7 protocols, scoped STOPs, and records remain unchanged.

## Motivation from dev-split sub-phase separation

Before designing v8, `dev-rank-profile` on the 117-block development split (`wikidata[0..117]`, warm, baseline x86-64, `rustc 1.99.1`) separated `v6`'s aggregate `rank_build_ns` into four sub-phases:

| arm (`wikidata[0..117]`) | `kept_init` | `elim_walk` | `rank_tbl` | `elim_pack` | `elim_v` reallocs |
|---|---:|---:|---:|---:|---:|
| `v6_B2_compact` | 0.39 ms (0.3%) | 111.70 ms (81.5%) | 3.10 ms (2.3%) | 21.94 ms (16.0%) | 0 |
| `v6_B4_lit_only` | 0.30 ms (0.3%) | 92.91 ms (80.1%) | 2.92 ms (2.5%) | 19.81 ms (17.1%) | 0 |

Allocation and `kept_bits` initialisation are negligible (`0` reallocations). Over 80% of `rank_build_ns` sits in the `thin_runs` L-order elimination walk, where every `B`-band run faces a ~50/50 `if fused != 0` branch, strided 32-bit `A × B` column lookups in `ab_fused`, random `q_ranks[zp0]` reads, and `elim_v` + `elim_spans32` pushes; another 16–17% sits in the separate `elim_pack` pass re-reading `elim_v` and `elim_spans32`.

## Mechanism (`v8`, `run_band_bipartite_v8`)

Keep Phase 1 (`bsort` + 32-row `dst_dir`), Phase 2 (`qdec` + strided sampled census + max-directed-cut + pre-gate), exact post-Phase-3a rollback, rank table (`rank1_v5`: 32-row `u64` under HW `popcnt`, 8-row `u32` + `POP7` under baseline), and forward 1-lane/4-lane consumers identical to `v6`. Change Phase 2b/3a/3b as one coherent mechanism:

1. **Transposed 16-bit `B × A` row-major `ab_fused16`:** In the flat-table regime (`(num_a + 1) * num_b <= 16_384`, so `fused_minted < 65_535`), store local minted index `+1` as `u16` indexed by `bid * (num_a + 1) + aid` with a trailing zero sentinel column. Slicing `bp_row` once per `B`-band keeps the entire band's lookup row inside 2–4 contiguous L1d cache lines.
2. **Zero-`q_ranks`, zero-`elim_v` branchless Phase 3a elimination into `elim_fc16`:** Phase 3a never reads `q_ranks` or writes `elim_v`. It uses compact `stream: [u32; 256]` + packed `b_end_aid: [u64; 256]` cursors, per-`B`-band `mark` hoisting, per-`B`-band `elim_fc16` capacity checks, and branchless `kept_bits` + `elim_fc16` (2 B per eliminated row vs 4 B per span `elim_spans32`) updates.
3. **Fused Pass-1 `Role 2` + `elim_packed` materialisation -> Pass-2 `Role 0/1` wiring:** Pass 1 scans `Role 2` (`B`-bands) once sequentially over `q_ranks`, using split `trailing_zeros()` loops on mixed 64-bit chunks to emit kept `Role 2` edges and packed `elim_packed` entries directly without a separate `elim_pack` pass. Pass 2 then wires `Role 0` and `Role 1` with `elim_packed` hot in cache.

The product must be bit-for-bit identical to `v6` on every input: identical decoded output, identical contracted `edges[..m_final]`, identical `extra` and `lens`, and identical product metrics (visits, representation bytes, minted codes, fallbacks, zero one-use).

## Frozen comparison and limits

- **Builds:** Both baseline x86-64 and `-C target-cpu=native` on `rustc 1.99.1`, pinned single-thread (`taskset -c 0`).
- **Arms:** One process per build running `v8-bench` with isolated per-arm state: `ctrl_fwd`, `ctrl_fwd_4lane`, and matched `v6_*` vs `v8_*` compact arms (`B2_compact`, `B3_compact_4l`, `B4_lit_only`, `B4_lit_only_4l`). Parameters fixed: `sample_stride = 16`, `min_mean_reuse = 8`, `min_cut_frac = 0.15`, `PROD_LIMIT = 16`.
- **Exactness before timing:** Both builds pass `cargo test` (debug and release), full `band-bipartite-f1a exact`, and `band-bipartite-f1a v8-exact` (4,550 direct `v6`/`v8` comparisons per build verifying decoded bytes, contracted `edges[..m_final]`, `extra`, `lens`, and all product metrics).
- **Corpus and repeats:** Canonical Wikidata SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks: 233 admitted, 198 forced non-admitted). Held-out evaluation uses only `wikidata[117..233]` (116 blocks, `104,398,845` rows), 7 rotating interleaved repeats in WARM and 64 MiB eviction (`COLD`, exceeding this VM's 45 MiB L3). Deterministic guards (`runs` 8×200k, `text` 8×40k BWT, `random` 8×100k forced) use 5 WARM interleaved repeats. Record CPU, cache, loadavg, toolchain, and process resources.

## Frozen C2 decision rules

- **Rule 0 (Exactness and bit-for-bit parity):** Any output, edge-table, dictionary, fallback, one-use, or product-metric mismatch rejects `v8`.
- **Rule 1 (Primary combined-phase lever `rank + wire`):** Because `v8` intentionally shifts eliminated-row `rank1` work from `rank_build_ns` into Pass 1 of `wire_ns`, evaluate the per-repeat sum `rank_build_ns + wire_ns` before taking the median. Pass requires `median(rank + wire)` at least **10% lower** than matched `v6` (`ratio <= 0.90`) in all **8/8** primary single-lane held-out cells (`B2_compact` and `B4_lit_only`, WARM and COLD, baseline and native), with peak scratch strictly lower than matched `v6` in every cell.
- **Rule 2 (Full constructor `C` and `C+E`):** Pass requires matched `v8` median `C` at least **5% lower** than `v6` (`C8 <= 0.95 * C6`) and matched `C+E` strictly lower (`CE8 < CE6`) in all **8/8** primary single-lane held-out cells. Report `min..max` ranges honestly; any VM contention overlap is recorded without rerunning.
- **Rule 3 (Guards):** `guard_runs` (8/8 fallback, 0 one-use, `C` within `+5%` of `ctrl_fwd`), `guard_random` (8/8 fallback, 0 one-use), `guard_text` (exact `B2` product, `B4` 8/8 fallback), and held-out `0/116` fallback / `0` one-use preserved.
- **Rule 4 (Scope):** Unpriced online constructor comparison within the `f1a` envelope; no decoder default change, no fabricated price, no modification to prior v1–v7 receipts or `#992`/`#1013`/`#1038` STOPs.
- **Rule 5 (Single-shot discipline):** At most **one** held-out timing invocation (`v8-bench`) per build; retain all raw repeats and process receipts; no post-data retuning or rerun to pass.
