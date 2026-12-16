> Historical producer report at c519ca1c. The queue recommendation, B5 scope
> and gate claims below are superseded by the [December 16 audit](README.md).
> The exact pre-review object is preserved. The link now points to its archive.

# Composed Safe CE + Buffer-Lifetime Decoder (`flat-outq-wide-spell-lifetime`)

**Investigation:** `decoder-composition--flat-outq-wide-spell-lifetime`
**Baseline:** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (`origin/master`, includes `#3468` full-count `OpenCells` at 4–7T and `#3399` compact `u8` handover)
**Scope:** Isolated composition overlay + frozen schema-2 physical i9-10900K cooperative comparison (`bench/cooperative/bench-flat-outq-wide-spell-lifetime-i9.json`). Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`.

## Motivation and Causal Architecture

The physical i9-10900K pool ideal-delivery diagnostic (`#3437`, `origin/evidence:0c3947eaf`) established that Open construction (`C`, `+18.25%` log wall saving) and Open emission (`E`, `+9.63%`) interact super-additively (`CE` = `+39.90%` log wall saving, synergy `−12.02%`; `92.2 ms` vs `134.8 ms` on Wikidata ×4 at 10 unpinned threads). Meanwhile `#3473` proved earned 8 KiB OSF page settlement (`R`) on the physical i9 (`0.9742x [0.9667, 0.9818]`, `6.240 GB/s`), and `#3487`, `#3488`, `#3481`, and `#3482` demonstrated independent mechanisms targeting four disjoint physical costs.

This investigation composes those mechanisms cleanly on `origin/master` (`9a8eecd7d`), measures every constituent independently and together across both deterministic Callgrind (`w00.bz2`) and full-LTO reversed-order paired runs (`wikidata_x4.bz2`, 838.8 MB) across **all four public routes** (`BzReader::parallel_in_memory`, `BzReader::parallel`, `decode_parallel`, and `decode`), verifies 5 off-Wikidata guard corpora and malformed-input parity, and prepares a review-ready physical i9 cooperative screen.

### Composed Constituents (Zero New `unsafe` Blocks)

| Code | Mechanism | Files touched in overlay | Safety |
|---|---|---|---|
| **B** | `a4_zerofill` (`#3488`): large/small buffer-class lifetime preservation preventing short blocks truncating recycled ~900 KiB buffers | `src/pooled.rs` | `#![forbid(unsafe_code)]` |
| **C1** | `a5_flat_fused` (`#3488`): 1-pass guarded flat `OutQ` + cold-path thick-row count + `O(256)` injectivity | `src/runs.rs`, `src/open.rs`, `src/open/outq.rs` | 0 new `unsafe` blocks (2 safe `[u32; 256]` index lines inside existing `front_avx2*`; see [B5.md](B5.md)) |
| **C2** | `ord_regw_pre` (`#3487`): single-pass `ordered_lists_narrow` + register-cached `(word_x, word_y)` + branchless `put_short` + pre-copy `LONG` dedup | `src/open/endpoint/out_scratch_flat.rs` | `#![forbid(unsafe_code)]` |
| **E_wide** | `W_SPELL_V4` (`#3481`): zero-copy `out.split_at_mut(safe_top)` 16-code register-packed wide-bitmask collective spelling + packed-`u16` evacuation | `src/open/out_tail_tour.rs` | `#![forbid(unsafe_code)]` |
| **R** | Grant-free 8 KiB earned OSF page settlement (`#3473`/`#3489`) extended with zero-copy `page_front` inside `front` and generalized across all parallel public routes via `InverseBwt::invert_runs_settled` | `src/open/commit.rs`, `src/open/out_tail_tour.rs`, `src/bwt.rs`, `src/lib.rs`, `src/open.rs`, `src/rle.rs` | `#![forbid(unsafe_code)]` |

We also tested `E_pq4` (`PackedQuantumV4`, `#3482`, both AVX2-PSHUFB and pure-safe SWAR) head-to-head against `E_wide`.

## Tier 1: Deterministic Callgrind Attribution (`w00.bz2`, 37 Wikidata blocks, 19.80 MB)

### Public In-Memory Pool (`pool_mem_1w`, `--cache-sim=yes --branch-sim=yes --LL=2M`)

| Arm | `Ir` (M) | `ΔIr` | `Dr` (M) | `Dw` (M) | `ΔDw` | `D1mr` (M) | `DLmw` (K) | `ΔDLmw` | `Bcm` (M) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` | 322.16 | +0.00% | 72.32 | 60.23 | +0.00% | 4.30 | 434.2 | +0.00% | 1.23 |
| `b_lifetime` (B) | 309.62 | −3.89% | 70.58 | 47.69 | −20.83% | 4.27 | 206.1 | **−52.53%** | 1.23 |
| `c1_flat` (C1) | 315.57 | −2.05% | 69.70 | 55.92 | −7.16% | 4.26 | 383.5 | −11.68% | 1.27 |
| `c2_regw` (C2) | 316.41 | −1.79% | 71.90 | 56.40 | −6.35% | 4.32 | 438.5 | +0.98% | 1.14 (−7.7%) |
| `e_wide` (E_wide) | 294.85 | **−8.48%** | 68.66 | 57.61 | −4.35% | 4.29 | 382.0 | −12.03% | 1.39 |
| `e_pq4_avx2` (AVX2) | 293.03 | −9.04% | 69.40 | 58.22 | −3.35% | 4.34 | 400.7 | −7.73% | 1.30 |
| `e_pq4_safe` (SWAR) | 315.47 | −2.08% | 72.60 | 57.94 | −3.79% | 4.26 | 430.3 | −0.90% | 1.40 |
| `r_settle` (R) | 306.33 | −4.91% | 56.29 | 40.78 | **−32.30%** | 3.47 (−19.3%) | 453.8 | +4.50% | 1.24 |
| `c12` (C1+C2) | 316.12 | −1.88% | 69.28 | 58.39 | −3.05% | 4.28 | 480.1 | +10.56% | 1.18 |
| `er_wide` (E_wide+R) | 278.43 | **−13.57%** | 53.95 | 40.78 | −32.29% | 3.44 (−20.0%) | 415.1 | −4.41% | 1.40 |
| `bc12_wide` (B+C1+C2+E) | 280.64 | −12.89% | 63.76 | 47.62 | −20.94% | 4.23 | 277.8 | −36.03% | 1.33 |
| `bc12_pq4` (B+C1+C2+PQ4) | 279.79 | −13.15% | 64.56 | 49.18 | −18.35% | 4.29 | 230.9 | −46.82% | 1.26 |
| **`full_wide` (B+C1+C2+E+R)** | **266.03** | **−17.42%** | **49.05 (−32.2%)** | **32.59** | **−45.90%** | **3.39 (−21.2%)** | **213.2** | **−50.89%** | 1.35 |

### Key Causal Diagnostics (Preserving Negative Findings)

1. **`B` removes timing-dependent `memset` chaos:** Separating `__memset_avx2_unaligned_erms` from worker instructions proved that without `b_lifetime`, `memset` fluctuates randomly (`8.80M–13.31M` Ir, masking `c12`'s true gain); with `b_lifetime`, `memset` collapses identically to `2.50M` (−81.2%) and `DLmw` drops −52.53%.
2. **`E_wide` + `R` is super-additive:** `er_wide` achieves `−13.57% Ir` (exceeding `−8.48% + −4.91% = −13.39%`) with `#![forbid(unsafe_code)]`, zero `cur_buf` copy, and zero `unsafe` pointers.
3. **`E_wide` beats `E_pq4` on safety/simplicity:** Pure-safe `e_wide` (`−8.48% Ir`, `−12.03% DLmw`) beats pure-safe SWAR `e_pq4_safe` (`−2.08% Ir`) by 4× and matches unsafe AVX2 `e_pq4_avx2` (`−9.04% Ir`, `−7.73% DLmw`) within 0.56% `Ir` and 0.14% VM CPU.
4. **Non-Open route negative (`whole_1t`):** On `decode_parallel(1)` (which bypasses `OpenCells`), `c1_flat`'s two thick-count lines inside `runs::front_avx2_u8` add `+0.87% Ir` (`+3.43M`) and `+6.29% Bcm` (`results/tier1_callgrind_whole.tsv`). Therefore our physical i9 cooperative screen explicitly pits **100%-safe `ber_wide` (`B + E_wide + R`, zero `runs.rs` edits)** against **`full_wide` (`B + C1 + C2 + E_wide + R`)**.

## Tier 2: Full-LTO Reversed-Order Paired Benchmarks (`wikidata_x4.bz2`, 838.8 MB, 2-vCPU Xeon VM)

*All timings are 2-vCPU shared VM diagnostic evidence (`os.wait4` exact process CPU, `lto = "fat"`, separate binaries, reversed pairs, exact hash verified every run). Not physical i9 throughput.*

### 1. Public In-Memory Pool (`pool_mem_2w_x4`, 6 rounds, 838,800,784 B, hash `0x6eaad6b1e9eb7485`)

| Arm | CPU geo ratio [95% CI] | Wins | Med CPU (ms) | Peak RSS (MiB) | `minflt` |
|---|---|---:|---:|---:|---:|
| `stock` | 1.0000 | — | 2581.2 | 91.5 | 26,263 |
| `b_lifetime` | 0.9967 [0.9804, 1.0133] | 4/6 | 2568.0 | 91.5 (1.0000x) | 25,826 (−1.7%) |
| `c1_flat` | 0.9862 [0.9641, 1.0088] | 4/6 | 2544.4 | 91.5 (0.9999x) | 26,272 (+0.0%) |
| `c2_regw` | 1.0073 [0.9880, 1.0271] | 3/6 | 2583.9 | 91.5 (0.9998x) | 26,276 (+0.0%) |
| **`e_wide`** | **0.9397 [0.9280, 0.9516]** | **6/6** | 2423.0 | 91.5 (0.9998x) | 26,269 (+0.0%) |
| `e_pq4_avx2` | 0.9383 [0.9139, 0.9635] | 6/6 | 2409.4 | 91.5 (1.0004x) | 26,277 (+0.1%) |
| `r_settle` *(VM low-contention negative; #3473 i9 win)* | 1.0264 [1.0092, 1.0440] | 0/6 | 2646.2 | 91.5 (1.0001x) | 26,264 (+0.0%) |
| **`er_wide`** | **0.9510 [0.9418, 0.9602]** | **6/6** | 2451.1 | 91.5 (1.0002x) | 26,258 (−0.0%) |
| `bc12_wide` | 0.9829 [0.9541, 1.0126] | 4/6 | 2505.5 | 91.5 (0.9999x) | 25,622 (−2.4%) |
| **`full_wide`** | **0.9405 [0.8996, 0.9833]** | **5/6** | **2385.8 (−7.57%)** | 91.5 (0.9999x) | 25,831 (−1.6%) |

### 2. Cross-Route Survival: `BzReader::parallel` (4T), `decode_parallel` Whole-Output (4T), and `seq` (1T)

| Route (5 reversed rounds) | `stock` med CPU | `e_wide` CPU [95% CI] | `er_wide` CPU [95% CI] | `full_wide` CPU [95% CI] | `full_wide` RSS |
|---|---:|---|---|---|---:|
| **`whole_4t_x4`** (`decode_parallel`, 838.8 MB) | 3468.8 ms | **0.9524 [0.9099, 0.9969]** (5/5) | 0.9793 [0.9069, 1.0576] (3/5) | **0.9557 [0.8903, 1.0259]** (med 3269.6, −5.74%) | 0.9988x |
| **`pool_read_4t_x4`** (`BzReader::parallel`, 838.8 MB) | 2587.3 ms | **0.9396 [0.9138, 0.9661]** (5/5) | 0.9691 [0.9136, 1.0280] (4/5) | **0.9306 [0.9007, 0.9615]** (5/5) | 1.0044x |
| **`seq_1t_x1`** (`mibz2::decode`, 209.7 MB) | 808.8 ms | **0.9335 [0.9125, 0.9549]** (5/5) | 0.9675 [0.9341, 1.0022] (4/5) | **0.9287 [0.9159, 0.9417]** (5/5, API 0.8775) | 0.9998x |

### 3. Off-Wikidata Guard Corpora (`pool_mem 2W`, 3 rounds each, 100% exact byte/hash/malformed parity)

| Guard corpus | `e_wide` CPU | `er_wide` CPU | `full_wide` CPU | `full_wide` RSS |
|---|---:|---:|---:|---:|
| `text` (4.14 MB) | 0.9907x | 1.0300x | 1.0033x | 1.0305x |
| `runs` (3.92 MB) | 0.9997x | 1.0307x | 1.0107x | 1.0000x |
| `records` (3.42 MB) | 0.9860x | **0.9113x** (3/3) | **0.9486x** (3/3) | 1.0000x |
| `pattern` (4.00 MB) | 0.9666x | **0.9262x** (3/3) | **0.9436x** (3/3) | **0.9447x** |
| `random` (2.00 MB) | 0.9939x | 1.0058x | 1.0524x (med 67.0 vs 66.5 ms) | 1.0042x |

## Verification

- **Gate 0 exactness:** 13/13 arms passed exact byte length (`209,700,196`), FNV-1a (`0x7e03818a3b10adaa`), 8-byte fold (`0x59f7476f7df7e002`), and 6/6 malformed-input `ErrorKind` parity across `pool_mem`, `pool_read`, `whole`, and `seq`.
- **Guard corpora parity:** 5/5 off-Wikidata corpora (`text`, `runs`, `records`, `pattern`, `random`) passed exact byte/hash/malformed parity across all routes.
- **Full library unit tests:** `cargo test --locked --lib` on staged `full_wide` (including `commit::tests::all_binary_seams_both_paths` across all binary strings `n <= 13` at every split, `commit::tests::front_limit_postpones_cleanly`, `open::b5::*`, `open::checks::*`, `runs::*`, `pooled::*`, `parallel::*`, `whole::*`).
- **Cooperative recipe & scorer:** `test_score.py` (6/6), `bench/test_cooperative.py`, `score.py --carry <pin>`, and `frontier.py check`.

## Frozen Physical i9-10900K Cooperative Screen

Plan: [`bench/cooperative/bench-flat-outq-wide-spell-lifetime-i9.json`](withdrawn.json) (`comparative-development`, 2 batches × 10 rounds, 1 warmup/batch, 600 s/batch, 1200 s budget, unpinned i9 10T, Wikidata ×4, public `BzReader::parallel_in_memory`, full `ab` hash `0bb184f44d120804`).

Arms (4 separate zero-dispatch binaries built cold in `child.sh` and SHA-256 manifest-checked before every run):
1. `stock` — unmodified `9a8eecd7`
2. `e_wide` — `W_SPELL_V4` (`#![forbid(unsafe_code)]`)
3. `ber_wide` — `B + E_wide + R` (`#![forbid(unsafe_code)]`, zero `runs.rs` edits)
4. `full_wide` — `B + C1 + C2 + E_wide + R` (0 new `unsafe` blocks; 2 safe-index lines inside `front_avx2*`)

**Decision rule (`score.py`):** Paired geometric mean ratios & 95% Student-t CIs on `api_s` across 20 rounds (clearing = ratio ≤ 0.96 and CI upper < 1.0, no `wall` conflict CI lower > 1.0, median RSS ratio ≤ 1.05):
- `ADVANCE-FULL-WIDE` if `full_wide` clears vs `stock` AND beats `ber_wide` (`≤ 0.99`, CI upper `< 1.0`)
- Else `ADVANCE-BER-WIDE-SAFE` if `ber_wide` clears vs `stock`
- Else `ADVANCE-EWIDE-SAFE` if `e_wide` clears vs `stock`
- Else `RETIRE-COMPOSITION` if all three exclude 2% (`CI lower > 0.98`), else `UNRESOLVED`.

Next step: independent review (recipe + [B5.md](B5.md)) on the exact PR head before queuing `bench-flat-outq-wide-spell-lifetime-i9` behind release work. No workstation queue or production default change here.
