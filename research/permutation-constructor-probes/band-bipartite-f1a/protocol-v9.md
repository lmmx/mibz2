# Frozen diagnostic: v9 bitmask-only register-buffered elimination and zero-`elim_fc16` pre-shifted wiring

Claim: `permutation-constructor-golf`. Written and committed before any `v9` held-out timing. Existing `v1`–`v8` implementations, protocols, scoped STOPs, and receipts remain unchanged.

## Motivation from `v8`'s remaining `ΔC` ledger and dev-split ablation

In `v8` (`2026-12-01-band-bipartite-v8-transposed-elim-fused-wire.md`), `rank` (`51.2–62.2 ms`) and `wire` excess (`33.8–45.1 ms`) remain the two largest components of `ΔC` (`~63%` combined). Inspection of `run_band_bipartite_v8` identified three avoidable costs inside Phase 3a (`rank`) and Phase 3b (`wire`):

1. **Per-run `kept_bits` store-to-load forwarding and `elim_fc16` materialisation:** Phase 3a performs a read-modify-write on `kept_bits[w]` on every active `thin_run` (~35 consecutive runs hitting the same 64-bit word) and writes 2 bytes per eliminated row into `elim_fc16` (~48–50 KiB/block) with a serial `ei_len` dependency and `rem > 2` branch, even though `c1` (`aid`) is already known during Pass 2 (`Role 1`) and `c2` (`bid`) is already known during Pass 1 (`Role 2`).
2. **Unnecessary band-advance checks on constant-`aid` byte buckets:** Over half of active byte buckets contain zero `Role 1` (`A`) bands (or only a single `aid`), yet Phase 3a walks `core.bands` lazily for them whenever `z >= bend`.
3. **Per-eliminated-row `elim_fc16` reads and shifts in Pass 1:** Pass 1 reads `elim_fc16[ei]`, adds `orig_base`, and shifts `fc << bits` per eliminated row, whereas `bid` is loop-invariant across an entire `Role 2` `DstBand`.

Dev-split ablation on `wikidata[0..117]` (pinned single-thread, 3 warm repeats, `rustc 1.100.0`, baseline x86-64 and `-C target-cpu=native`) compared Pass-2 band ordering (`dst`-order vs `F`-order), guarded vs branchless `Role 1` wiring, and `rank_tbl` layouts:
- `dst`-order sequential `core.edges` writes with guarded `if kept` and the existing `rank1_v5` rank table beat `F`-order and unconditional branchless `Role 1` on both builds, while cutting `rank` by `-30%` to `-42%`, `wire` by `-0%` to `-10%`, `rank + wire` by `-16.0%` to `-25.6%`, `C` by `-6.5%` to `-8.7%`, and tracked peak scratch by `-90` to `-102 KiB/block` across all four dev-split cells (`B2_compact` and `B4_lit_only`, baseline and native).

## Mechanism (`v9`, `run_band_bipartite_v9`)

Keep Phase 1 (`bsort` + 32-row `dst_dir`), Phase 2 (`qdec` + strided sampled census + max-directed-cut + pre-gate), exact post-Phase-3a rollback, rank table (`rank1_v5`: 32-row `u64` under HW `popcnt`, 8-row `u32` + `POP7` under baseline), `dst`-order Pass-2 wiring, and forward 1-lane/4-lane consumers identical to `v8`. Change Phase 2b/3a/3b as one coherent `#![forbid(unsafe_code)]` mechanism:

1. **1-bit `B × A` bitset `ab_bits`:** Replace `ab_fused16` during Phase 3a with a packed 1-bit `B × A` bitset (`row_words = 1` for `num_a <= 63`, `2` for `num_a <= 127`, `(num_a + 64) >> 6` otherwise; sentinel `aid` bit always `0`). Specialised `#[inline(never)]` `elim_v9_bitmask::<1|2|3>` keeps `bp_m0` (and `bp_m1` for `num_a <= 127`) in CPU registers — zero `ab_bits` memory loads in the inner `thin_runs` loop.
2. **Zero-`elim_fc16`, register-buffered, bucket-constant-pruned Phase 3a elimination:** Hold `(cur_w, cur_word)` in registers inside each `B`-band and flush `kept_bits[cur_w]` only on 64-row boundaries or `B`-band exit; pre-scan each active byte bucket in `core.bands` so constant-`aid` buckets (including all non-`A` buckets) get `bend = u32::MAX` and never enter band-advance slow paths; drop `elim_fc16` completely and compute `elim_total = m - popcount(kept_bits)`. (Non-`flat_ab` or `num_b >= (1 << (32 - bits_max))` retains `v8`'s exact `elim_spans32` fallback.)
3. **Zero-`elim_fc16` Pass-1 Role-2 (`pack_bid | rv`) + pre-shifted `A × B` `ab_pack32` Pass-2 Role-1 wiring:** Pass 1 hoists `pack_bid = (bid as u32) << bits` per `B`-band and writes `elim_packed[ei] = pack_bid | rank1_v5(rank_tbl, v)` without touching `elim_fc16`. After `bits` is known, scatter the minted pairs into `ab_pack32` (`A × B`, `num_a * num_b` `u32`s holding `fc << bits`). Pass 2 slices `a_row = &ab_pack32[aid * num_b..(aid + 1) * num_b]` once per `Role 1` band and resolves eliminated targets as `a_row[(ep >> bits) as usize] | (ep & idx_mask)` under the existing guarded `if kept` check.

The contracted product must be bit-for-bit identical to `v8` (and `v6`) on every input: identical decoded output, identical contracted `edges[..m_final]`, identical `extra` and `lens`, and identical product metrics (visits, representation bytes, minted codes, fallbacks, zero one-use).

## Frozen comparison and limits

- **Builds:** Both baseline x86-64 and `-C target-cpu=native` on `rustc 1.100.0`, pinned single-thread (`taskset -c 1`, avoiding CPU 0 while a sibling process occupies CPU 0).
- **Arms:** One process per build running `v9-bench` with isolated per-arm state: `ctrl_fwd`, `ctrl_fwd_4lane`, and matched `v8_*` vs `v9_*` compact arms (`B2_compact`, `B3_compact_4l`, `B4_lit_only`, `B4_lit_only_4l`). Fixed parameters: `sample_stride = 16`, `min_mean_reuse = 8`, `min_cut_frac = 0.15`, `PROD_LIMIT = 16`.
- **Exactness before timing:** Both builds pass `cargo test` (debug and release), full `band-bipartite-f1a exact`, and `band-bipartite-f1a v9-exact` (`4,550` direct `v8`/`v9` comparisons per build verifying decoded bytes, contracted `edges[..m_final]`, `extra`, `lens`, and all product metrics).
- **Corpus and repeats:** Canonical Wikidata SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks: 233 admitted, 198 forced non-admitted). Held-out evaluation uses only `wikidata[117..233]` (116 blocks, `104,398,845` rows), 7 rotating interleaved repeats in WARM and 64 MiB eviction (`EVICT64`, exceeding this VM's 45 MiB L3). Deterministic guards (`runs` 8×200k, `text` 8×40k BWT, `random` 8×100k forced) use 5 WARM interleaved repeats. Record CPU, cache, loadavg, toolchain, binary SHA-256 digests, and process resources.

## Frozen C2 decision rules

- **Rule 0 (Exactness and bit-for-bit parity):** Any output, edge-table, dictionary, fallback, one-use, or product-metric mismatch rejects `v9`.
- **Rule 1 (Primary combined-phase lever `rank + wire` and peak scratch):** Evaluate the per-repeat sum `rank_build_ns + wire_ns` before taking the median. Pass requires `median(rank + wire)` at least **10% lower** than matched `v8` (`ratio <= 0.90`) in all **8/8** primary single-lane held-out cells (`B2_compact` and `B4_lit_only`, WARM and EVICT64, baseline and native), with tracked peak scratch strictly lower than matched `v8` in every primary cell.
- **Rule 2 (Full constructor `C` and `C+E`):** Pass requires matched `v9` median `C` at least **5% lower** than matched `v8` (`C9 <= 0.95 * C8`) and matched `C+E` strictly lower (`CE9 < CE8`) in all **8/8** primary single-lane held-out cells. Report `min..max` ranges honestly; any overlap is retained without rerunning.
- **Rule 3 (Guards):** `guard_runs` (8/8 fallback, 0 one-use, `C` within `+5%` of `ctrl_fwd`), `guard_random` (8/8 fallback, 0 one-use), `guard_text` (exact `B2` product, `B4` 8/8 fallback), and held-out `0/116` fallback / `0` one-use preserved.
- **Rule 4 (Scope):** Unpriced online constructor comparison within the `f1a` envelope; no decoder default change, no fabricated catalogue price, no modification to `v1`–`v8` code, prior receipts, or `#992`/`#1013`/`#1038` STOPs.
- **Rule 5 (Single-shot discipline):** At most **one** held-out timing invocation (`v9-bench`) per build; retain all raw repeats and process receipts; no post-data retuning or rerun to pass.
