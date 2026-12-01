# Frozen protocol addendum: `v4` branchless bipartite band wiring, reused 4-byte interval stream, and reuse-per-code guard

**Claim:** `permutation-constructor-golf` (one bounded constructor-cost and guard-repair lever on the existing single-round `BandBipartite` online baseline).
**Status:** written and committed before any `v4` held-out timing (RULES C1a). The original [`protocol.md`](protocol.md) and [`protocol-v3.md`](protocol-v3.md) govern everything not restated here; their STOPs and prior receipts stand unchanged. Product identity follows `frontier/atlas/valuations/2026-11-30-first-disposition.md`: `BandBipartite` builds a single-round disjoint-class contraction within the `f1a` contract envelope (`tau = 2`, inline words `<= 16 B`, zero one-use inline words on Wikidata), distinct from RePair's `F1a_repair_inl16` witness.

## What changes (`v4` vs `v2`/`v3`)

In `v3` (`2026-11-30-band-bipartite-f1a-v3-interval-replay.md`), recording 8-byte intersection intervals cut `rank+elim`, but left three measured bottlenecks:
1. **`wire` remained ~5.6–6.0× slower than `ctrl_fwd`** (`66–71 ms` container / `~125–130 ms` Haswell baseline) because every row ran per-row `is_kept(jt)` and `is_kept(u0 + t)` branches, `rank1` popcounts (SWAR on baseline x86-64), and two random loads (`elim_v`, `elim_code`) plus a second `rank1(v)`.
2. **Peak scratch nearly doubled** (`1,620 -> 3,016 KiB` for `B4`) from the 8-byte `iv_rec` buffer (`zp0: u32` stored per interval) and `iv_pairs` side vector.
3. **`guard_random` failed** (`fb_blk = 0/8`, `18,949` one-use marked-cycle visits, `4.3×` regression) because `min_cut_frac = 0.15` admits high-entropy Poisson digram collisions (mean reuse `~1.8×`).

`v4` (`run_band_bipartite_v4`, `#![forbid(unsafe_code)]`, standalone crate) addresses all three without modifying `v1`, `v2`, `v3`, `src/`, or root `Cargo.toml`:
1. **`DstBand`-order branchless bipartite side-partitioned wiring (`wire`):** Because `A ∩ B = ∅` and every edge `(u -> j)` in band `b` has `w_out(u) = w_in(j) = b.code()`, each original code `c` receives a single `wire_role[c]` during dictionary materialisation:
   - `Role 0` (untouched): neither `u` nor `j` can be eliminated; tight direct loop `out[t] = pack_c1 | row_map[qs[t]]`.
   - `Role 1` (`c ∈ A`): `u` is never eliminated; `j` may be eliminated, resolved branchlessly from `row_map[qs[t]]` where eliminated rows carry pre-packed `0x8000_0000 | (fc << bits) | rv` (with a safe fallback when `wide` or `max_code >= 1 << (31 - bits)`).
   - `Role 2` (`c ∈ B`): `j` is never eliminated; iterating `bands_by_dst` in strictly increasing `dst` order makes `core.edges[ru]` strictly sequential so `core.edges[ru] = pack_c1 | row_map[qs[t]]; ru += keep;` is branchless and exact (with one sentinel slot at `core.edges[m_final]`).
2. **4-byte interval stream reused in-place as `row_map` + L1d-resident `kept_bits` replay:**
   - Pre-index `band_dense_row` and `dst_dense_col` (`u16`, sentinel `u16::MAX`) in `O(B)`, cache `DstBand` fields in registers, and replace per-interval `mark` arithmetic with a single-shot `mark_guard`.
   - Record one 4-byte `u32` per interval (`iv_rec4`, pre-reserved, no `zp0`, no `iv_pairs`; `PairIdTable` packs `(count << 32) | pid` in one `Vec<u64>` and resolves `pair_fused[pid]` in `O(1)` without replay re-hashing).
   - Replay `iv_rec4` into L1d-resident `kept_bits`, build `prefix`, reuse `iv_rec4` in-place as `row_map[0..m]` in one flat sequential pass, and patch eliminated rows in `row_map` via L1d-resident `rank1(kept_bits, prefix, elim_v[ei])`.
   - Reuse zeroed `dense_counts: Vec<u32>` as `dense_fused` in-place (eliminating `dense_fused: Vec<u16>` and `u16` overflow checks).
3. **Mean reuse-per-code guard (`min_mean_reuse = 8`):** Require `elim_total >= 8 * cut_pairs` alongside `elim_total >= min_cut_frac * m` before `dict_mat` and `qdec`. Selected on `train[0..117]` only (where `fb_blk = 0/117` for both `B2` and `B4`; Wikidata mean reuse is `~34–67×`, `guard_random` is `~1.8×`).

## Arms and pre-data comparators

Interleaved in one suite (`--min-cut 0.15`, `min_mean_reuse = 8` for `v4`):
- Controls: `ctrl_fwd`, `ctrl_fwd_4lane`
- Prior online comparators (unchanged): `v2_B2_compact`, `v2_B4_lit_only`, `v3_B2_compact`, `v3_B4_lit_only`, `v3_B4_lit_only_4l`
- Candidate arms: `v4_B2_compact`, `v4_B3_compact_4l`, `v4_B4_lit_only`, `v4_B4_lit_only_4l`

## Exactness before timing

On the exact implementation commit, before any held-out timing:
- `cargo +stable test` (debug assertions enabled) and `cargo +stable test --release`: 3/3 pass.
- `band-bipartite-f1a exact corpora/wikidata.bz2` (all 18 arms including `v4_*`): exhaustive `n = 1..=6` `5,039/5,039` + `5/5` invalid rejections, synthetic/multicycle `234/234`, guards `144/144` each, Wikidata admitted `4,194/4,194` with `0` one-use violations, forced non-admitted `3,564/3,564`.

## Machine, toolchain, corpus and cells

- **Machine:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), single thread pinned (`taskset -c 0`). Load average recorded at run start.
- **Toolchain:** `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`+stable`; pinned `1.99.1` lacks the `cargo` component on this host).
- **Corpus:** `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, built from `origin/bench-data`).
- **Split:** `train = wikidata[0..117]` (used only during development and guard-threshold verification); `held-out = wikidata[117..233]` (`116` blocks, `104,398,845` rows).
- **Cells:** 7 interleaved repeats, WARM and COLD, for both **baseline x86-64** and **`-C target-cpu=native`**, plus the 3 deterministic guard suites (`guard_runs` `8×200k`, `guard_text` `8×40k` BWT, `guard_random` `8×100k` forced; 5 interleaved repeats WARM — same harness sizes as `v1`/`v2`/`v3` for matched comparison, noting `first-disposition.md`'s size-deviation disclosure relative to `protocol.md` §4).

## Decision rules (strict C2)

1. **Smallest falsifier (wiring lever):** On held-out COLD, both `v4_B4_lit_only` and `v4_B2_compact` must reduce median `wire` time by at least **50%** vs matched `v3` on baseline x86-64 and at least **35%** on `-C target-cpu=native`. Otherwise the wiring lever is refuted.
2. **New comparable online constructor record (`BandBipartite` single-round product):** `v4_B4_lit_only` (and/or `v4_B2_compact`) establishes a new best comparable online constructor record if, on held-out COLD in **both** baseline x86-64 and `-C target-cpu=native` cells:
   - median `C` is strictly lower than both matched `v2` and matched `v3`,
   - `v4`'s `C` `min..max` range does not overlap matched `v2`'s or matched `v3`'s `C` `min..max` range, and
   - `v4`'s peak scratch is strictly lower than matched `v3`'s peak scratch.
   Otherwise: report the observed difference without claiming a new record.
3. **Guard repair (`guard_random`):** Both `v4_B4_lit_only` and `v4_B2_compact` must achieve `fb_blk = 8/8` and `0` one-use fused visits on `guard_random` (`8×100k` forced), keep `fb_blk = 0/116` and `0` one-use visits on held-out Wikidata, and stay within `+5%` of `ctrl_fwd` `C` on `guard_runs` WARM.
4. **Decoder H1/H2 and prior STOPs:** Report H1/H2 honestly against controls; prior STOPs (`#992`, `#1013`, `#1038`, `O1`/`O2`) remain intact. No decoder claim, no catalogue edit, no workstation queue or spending change.
5. **Marginal-value stop:** One held-out run per build (`baseline`, `native`). No post-data retuning and no rerun to turn an overlap or miss into a pass.
