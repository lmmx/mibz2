# Protocol: Composed Safe CE + Buffer-Lifetime Decoder (`flat-outq-wide-spell-lifetime`)

**Investigation:** `decoder-composition--flat-outq-wide-spell-lifetime`
**Baseline pin:** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (`origin/master`, includes `#3468` full-count OpenCells at 4–7T and `#3399` compact `u8` handover)
**Frozen before any measurements.**

## 1. Research Question

The physical i9-10900K pool ideal-delivery diagnostic (`#3437`, `origin/evidence:0c3947eaf`) showed that on Wikidata ×4 at 10 unpinned threads, Open construction (`C`, +18.25% log wall saving) and Open emission (`E`, +9.63%) combine super-additively (`CE` = +39.90%, synergy −12.02% log wall; 92.2 ms vs 134.8 ms). Meanwhile `#3473` proved earned 8 KiB OSF page settlement (`R`) on the physical i9 (`0.9742x [0.9667, 0.9818]`, 6.240 GB/s), and `#3487`, `#3488`, `#3481`, and `#3482` demonstrated independent mechanisms targeting four disjoint physical costs.

**Question:** Do these four demonstrated mechanisms compose without losing the gains of their constituents, survive both pooled scheduling (`BzReader::parallel_in_memory`, `BzReader::parallel`) and complete contiguous whole-output (`decode_parallel`) on Wikidata ×4, and yield a clean, minimal-unsafe production transfer candidate ready for independent review and physical i9 qualification?

## 2. Constituent Mechanisms and Ablation Matrix

All edits live strictly inside an isolated staged copy of `origin/master` (`9a8eecd7d`) built under `target/`; root `src/`, `Cargo.toml`, `Cargo.lock`, and `bench/workstation-queue.txt` remain untouched.

| Arm | Constituents | Target Files & Physical Cost Removed | New `unsafe` |
|---|---|---|---|
| `stock` | Unmodified `9a8eecd7d` (`out-scratch-flat`, `#3468`, `#3399`) | Control | 0 |
| `b_lifetime` | **B**: `a4_zerofill` large/small buffer-class preservation (`#3488`) | `src/pooled.rs`: prevents short blocks truncating ~900 KiB recycled buffers (−91–98% `out.resize` zero-fill) | 0 (`#![forbid(unsafe_code)]`) |
| `c1_flat` | **C1**: `a5_flat_fused` 1-pass guarded flat `OutQ` + `O(256)` injectivity (`#3488`) | `src/runs.rs`, `src/open.rs`, `src/open/outq.rs`: eliminates 40,310 2 KiB chunks, 40,604 `push_slow`, 16.3M `records_injective` | 0 new blocks (2 safe array-index lines inside existing `front_avx2*`) |
| `c2_regw` | **C2**: `ord_regw_pre` uniform branchless `FlatSlice` + register-cached `(word_x, word_y)` + pre-copy `LONG` dedup (`#3487`) | `src/open/endpoint/out_scratch_flat.rs`: single-pass `ordered_lists_narrow`, 63% endpoint reuse, 39.8% pre-copy `LONG` dedup | 0 (`#![forbid(unsafe_code)]`) |
| `e_wide` | **E_wide**: `W_SPELL_V4` zero-copy `split_at_mut(safe_top)` 16-code wide-bitmask collective spelling + packed-`u16` evacuation (`#3481`) | `src/open/out_tail_tour.rs`: zero `cur_buf` copy, 81.6% literal skipping via `tzcnt`, 2× less evac traffic | 0 (`#![forbid(unsafe_code)]`) |
| `e_pq4` | **E_pq4**: `PackedQuantumV4` economical 32-step inline-packed quantum pages (`#3482`, safe SWAR and AVX2-PSHUFB variants) | `src/open/out_tail_tour.rs`: −32% tail tape, locally bounded literal-run spelling | 0 (SWAR) / AVX2 `pshufb` |
| `r_settle` | **R**: Grant-free 8 KiB earned OSF page settlement (`#3473`/`#3489` `commit.rs`) via `InverseBwt::invert_runs_settled` | `src/open/commit.rs`, `src/open/out_tail_tour.rs`, `src/bwt.rs`, `src/lib.rs`, `src/open.rs`, `src/rle.rs`: L1/L2-hot RLE1 + CRC across ALL public routes | 0 (`#![forbid(unsafe_code)]`) |
| `c12` | `C1 + C2` | Full safe Open construction stack | 0 new blocks |
| `er_wide` | `E_wide + R` | Zero-copy 16-code wide-bitmask spelling + packed-`u16` evac + 8 KiB earned page settlement | 0 (`#![forbid(unsafe_code)]`) |
| `bc12_wide` | `B + C1 + C2 + E_wide` | Full safe CE + buffer lifetime (without page settlement) | 0 new blocks |
| `full_wide` | `B + C1 + C2 + E_wide + R` | Complete 4-stage safe CE + settlement + buffer lifetime | 0 new blocks |
| `full_pq4` | `B + C1 + C2 + E_pq4 + R` (if `e_pq4` beats `e_wide` in Tier 1/2) | Economical quantum pages composed with `B + C1 + C2 + R` | 0 (SWAR) / AVX2 |

## 3. Exactness, Safety, and Guard Contract (Gate 0 — mandatory before timing)

Every arm must pass **all** of the following with zero discrepancies:
1. **Wikidata exactness:** byte-exact output length (`209,700,196` ×1; `838,800,784` ×4) and exact streaming 64-bit hash identical to `stock` across all four public routes: `pool_mem` (`BzReader::parallel_in_memory`), `pool_read` (`BzReader::parallel`), `whole` (`decode_parallel`), and `seq` (`decode_into`).
2. **Off-Wikidata guard corpora (5 corpora):** `text`, `runs`, `records`, `pattern`, `random` — exact byte/hash parity against `libbzip2` and `stock` across `pool_mem`, `whole`, and `seq`.
3. **Malformed-input parity:** exact `ErrorKind` (and error occurrence) parity against `stock` on truncated stream, bad block CRC, bad stream CRC, invalid `orig_ptr`, trailing garbage / dangling RLE1 quartet at EOF, and empty/corrupt header.
4. **Full library unit test suite:** `cargo test --release --locked --lib` passes 100% on the staged winning candidate, including `#3489`'s exhaustive binary-input RLE1 seam check (all binary strings up to length 13 at every split, off-cycle rebuild, live tape collision, and 2n growth cap).
5. **No new `unsafe` regressions:** verify zero `vzeroupper` in hot loops and document the exact two safe-indexing lines inside existing `runs::front_avx2*` for independent B5 review.

## 4. Measurement Protocol and Decision Rules

Because the local environment is a shared 2-vCPU Xeon VM (where concurrent sibling peers cause wall-clock contention), measurements use two complementary tiers:

- **Tier 1 — Deterministic Callgrind (`valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes`):**
  - Corpus: `w00.bz2` (37 real Wikidata blocks, 19.80 MB decoded, pinned from `origin/bench-data`).
  - Routes: `pool_mem` (1W deterministic) and `whole` (1T deterministic).
  - Metrics: `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`.
  - Purpose: noise-free causal attribution of every constituent (`B`, `C1`, `C2`, `E_wide`, `E_pq4`, `R`) and exact additivity/synergy verification of compositions.

- **Tier 2 — Separate-Binary Full-LTO Paired Confirmation (`wikidata_x4.bz2`, 838.8 MB):**
  - Separate binaries compiled with `lto = "fat"` (zero runtime arm dispatch).
  - Reversed-order interleaved pairs (`[stock, cand]` / `[cand, stock]`, `N >= 6` rounds on ×4; `N >= 5` on guards).
  - Metrics via `os.wait4`: exact process CPU (`utime + stime`), wall time, peak RSS (`ru_maxrss`), and minor page faults (`ru_minflt`).
  - Routes: `pool_mem` (2W, ×4), `pool_read` (2W, ×4), `whole` (2T, ×4), `seq` (1T, ×1), plus 5 guard corpora (`pool_mem` 2W and `whole` 2T).
  - **Component keep/drop rule:** keep a constituent in the final physical i9 candidate only if it (a) improves or ties deterministic `Ir`/`Dw`/`DLmw` without regressing any guard corpus, and (b) contributes positive or neutral paired CPU/wall when added to the composed candidate on `pool_mem` ×4 or `whole` ×4. Any constituent that regresses or loses its gain under composition is dropped from the final candidate and recorded as a negative finding.
  - **Physical i9 readiness threshold:** if the winning composed candidate achieves `>= 5%` `Ir` reduction in Tier 1, paired CPU ratio `< 0.96` with 95% CI upper `< 1.0` on `pool_mem` ×4, non-regression (`<= 1.02` CPU/RSS) on `whole` ×4 and all 5 guard corpora, and passes Gate 0 100%, package a frozen schema-2 cooperative i9 comparison (`bench/cooperative/bench-flat-outq-wide-spell-lifetime-i9.json`) with `child.sh`, `score.py`, and `test_score.py` ready for independent review and workstation queue admission (never claiming VM timings as i9 throughput).

## 5. Finite Budget

- Active engineering & measurement cap: 80 minutes (completing well before custody deadline `2026-12-15T18:14:52Z`).
- Zero workstation queue edits or dispatch spend in this investigation PR (physical i9 recipe is staged and validated for independent review first).
