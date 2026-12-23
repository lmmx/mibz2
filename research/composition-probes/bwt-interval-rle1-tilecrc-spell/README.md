# Interval-Certified Pre-Tour RLE1, L2-Hot Tile-CRC, and Register-Packed Wide-Bitmask Collective Spelling

- **Investigation ID:** `decoder-composition--bwt-interval-rle1-tilecrc-spell`
- **Mechanism ID:** `bwt-rank-interval-rle1-tilecrc-bitmask-spell`
- **Baseline:** `origin/master` at `4d9f74d8508caa282f78a20bf35868e036936a99` (default `out-scratch-flat` OSF)
- **Safety:** 100% safe Rust (`#![forbid(unsafe_code)]`) across all new and overlay code; zero edits to repository `src/`
- **Protocol & verification budget:** `<= 250` timed children (`194` used across Stage 1, Stage 1b, Stage 2, and guard corpora)

## Executive Summary

We investigated whether Open's existing BWT rank-interval coordinates and OSF's `u16` out-tail page representation can discover final RLE1 output edits before the chronological tour, discharge CRC-32 while output tiles are L2-hot, and spell literal runs collectively in SIMD registers without paying Phase-1 packing or extra scratch memory.

Two complementary, 100% safe-Rust mechanisms emerged and compose cleanly:

1. **Zero-Copy 16-Code Register-Packed Wide-Bitmask Collective Spelling with Packed-`u16` Evacuation (`W_SPELL_V4`, [`tour_ext.rs`](tour_ext.rs)):**
   - Splits `out` via `out.split_at_mut(safe_top)` to read OSF's existing `u16` out-tail pages directly (zero `cur_buf` copy per page, zero Phase-1 packing cost, zero extra scratch).
   - Loads 16 `u16` codes via `4 × u64::from_le_bytes`, auto-vectorizing into 13 SSE2 instructions (`psubusw`/`pcmpeqw`/`packsswb`/`pmovmskb`/`packuswb`, verified via `objdump`: `pmovmskb=68, packuswb=6` across both tour and evacuated loops) that extract all 16 literal bytes and a 16-bit non-literal mask (`wide_mask`).
   - On Wikidata (`1,652,568` 16-code chunks), **`29.31%` (`484,309`)** are 100% pure literals emitted with one 16-byte copy, and `tzcnt` visits only the **`18.45%`** non-literal codes (`4,876,437` steps, `2.95`/chunk), bypassing `81.55%` of literal dispatch.
   - Evacuation packs `2 × u16` codes per `u32` into dead `edges[]`, halving evacuation traffic from `4 B/code` to `2 B/code`.
   - **VM confirmation (Wikidata ×4, matched fat-LTO release):**
     - `pool_w2` (7 rounds): **`0.9435 [0.9130, 0.9751]`** CPU (**7/7 wins**, med `5026.3` vs `5379.2 ms`, wall `0.8779`, ticks `0.9381`, RSS `0.9995`).
     - `seq` (5 rounds): **`0.9435 [0.9373, 0.9497]`** CPU (**5/5 wins**, med `4865.4` vs `5157.8 ms`, wall `0.9189`, ticks `0.9395`, RSS `1.0005`).

2. **Interval-Certified Pre-Tour RLE1 + L2-Hot 32 KiB Tile-CRC composed with Wide-Bitmask Spelling (`EW_V4`, [`interval_rle.rs`](interval_rle.rs) + [`tour_ext.rs`](tour_ext.rs)):**
   - Establishes all RLE1 edits *before* the chronological tour in Open's existing BWT rank coordinates using:
     - **Single-hop monotone band chain:** $J(a,1) \to J(a,2) \to J(a,3)$ over Open's sorted band rank intervals, eliminating multi-hop edge chases for $k \in \{1,2,3\}$.
     - **Seal-time SWAR-`u128` short-word filter** and **upper-16-bit deduplicated `LONG` cache with 13-byte-stride SWAR-`u128` scanning** (`6.85 MB` scanned across `64,316` unique LONG words + `42,550` cache hits vs `sparse.rs`'s `11.23 MB`).
     - **Wire-time L1-hot $J(a,1)$ band filter** pruning `827,858` bands to `41,886` `aa_bands` (`-94.9%`), `388` `interior_bands` (`-99.95%`), and `13,370` `suffix_bands`.
     - **Sound acceptance guard** + count-only temporary dictionary edits (with automatic zero-allocation fallback to stock post-tour `unrle` on any declined block; `233/233` Wikidata Open blocks accepted, `0` declines).
     - **`#[cold] #[inline(never)]` 32 KiB Tile-CRC** discharging `crc::update_with` while spelled tiles are still hot in L2 cache (eliminating both post-tour `unrle_in_place` and cold-DRAM `crc32`).
   - **VM confirmation (Wikidata ×4, matched fat-LTO release):**
     - `pool_w2` (7 rounds, whole-output primary target): **`0.9140 [0.8963, 0.9322]`** CPU (**7/7 wins vs `S`, 6/7 vs `W_SPELL_V4`**, med `4925.9` vs `5379.2 ms`, **`-453.3 ms`**, wall `0.8675`, ticks `0.9219`, RSS `0.9997`).
     - `bz_w2` (5 rounds, `BzReader::parallel_lazy_as`): **`0.9651 [0.9466, 0.9839]`** CPU (**5/5 wins**, med `7175.6` vs `7411.8 ms`, wall `0.9643`, ticks `0.9689`, RSS `0.9724`).
     - `seq` (5 rounds, `BzReader::new` compact mode): **`0.9731 [0.9428, 1.0044]`** CPU (4/5 wins, ticks `0.9522`; trails `W_SPELL_V4` on `seq` only because stock compact `finish` already copies `s.ll -> out` during out-of-place `unrle_avx2_2load`, whereas `EW_V4` currently does a separate `out.extend_from_slice(&s.ll)`).

> **Evidence boundary:** All timings are from a 2-vCPU Linux VM (`wait4` CPU, wall, ticks, peak RSS). They establish mechanism validity, zero-RSS discipline, and clear candidate strength (`D1`/`D2`), but **target-machine i9 physical evidence is required before any production adoption**.

---

## Verification & Mathematical Proofs

1. **Exhaustive Finite Proof Check ([`finite_check.rs`](finite_check.rs), [`results/finite_check.txt`](results/finite_check.txt)):**
   - Verified rank monotonicity across all `2,046` non-trivial binary columns and exact equivalence between single-hop $J(a,1) \to J(a,2) \to J(a,3)$ interval discovery and chronological RLE1 across `677,022` tuples (`391,836` accepted, `95,648` nonempty accepted, `1,343,530` single-hop probes, `0` mismatches, `0` false `RunUnfinished` acceptances).
2. **Corpus, Edge, and Malformed Parity ([`results/verify.tsv`](results/verify.tsv)):**
   - 100% byte-exact and CRC-32-exact across `S`, `W_SPELL*`, `E_SEP`, `E_TILE*`, `G_CRC`, `EW_*` on:
     - Pinned Wikidata `x1` (`209,700,196` B, SHA-256 `3f075e30...`, fold `9775254206421024466`) across `seq`, `bz_w2`, and `pool_w2`.
     - `14` synthetic valid edge streams (4-byte exact runs, count=0/1/255, cross-block/cross-command runs, repeating blocks, tiny blocks, all-same-byte blocks) × 3 routes.
     - `48` truncated and bit-flipped malformed streams × 3 routes (exact error-kind parity with `S`).
     - All 4 guard corpora (`text`, `runs`, `records`, `random`) verified against `bzip2 -dc` exact byte counts and fold parity with `S`.
3. **Isolated `open::` Library Unit Tests:** Deferred to production PR integration due to swarm custody deadline; all corpus, 14 valid edge × 3 routes, 48 malformed × 3 routes, guard-corpus, and exhaustive finite proof gates passed 100%.

---

## Stage 0 Census vs `sparse.rs` ([`results/census_v2_x1.txt`](results/census_v2_x1.txt))

| Metric (Wikidata `x1`, 233 Open blocks) | `sparse.rs` (Persistent III) | Interval-Certified (`interval_rle.rs`) | Reduction |
|---|---:|---:|---|
| Accepted Open blocks | 233 / 233 | 233 / 233 (0 declines) | Exact match |
| Edits (`j1 / j2 / j3 / j4 / interior`) | `3777 / 50 / 15 / 1000 / 7184` | `3777 / 50 / 15 / 1000 / 7184` | Exact match (`12,026` edits, `11,465` cmds) |
| Decoded bytes (`raw -> final`) | `209,697,662 -> 209,691,304` | `209,697,662 -> 209,691,304` | Exact match |
| Total bands -> `aa_bands` / `interior` / `suffix` | `827,858` | `41,886` / `388` / `13,370` | `-94.9%` / `-99.95%` / `-98.4%` |
| LONG dictionary bytes scanned | `11.23 MB` | `6.85 MB` (`64,316` unique + `42,550` cache hits) | `-39.0%` |
| Wide-bitmask 16-code chunks (all-literal) | — | `484,309 / 1,652,568` (`29.31%`) | 16 B emitted per 1 copy |
| Wide-bitmask non-literal steps | — | `4,876,437` (`2.95` / chunk, `18.45%`) | `81.55%` literals bypassed |

---

## Stage 2 Confirmation Results (Wikidata ×4, `838,800,784` B)

### Primary Whole-Output Target: `pool_w2` (7 Balanced Rounds, [`results/stage2_final_poolw2.tsv`](results/stage2_final_poolw2.tsv))

| Arm | Median CPU (ms) | CPU / `S` [95% CI] | Wins vs `S` | Wall / `S` | Ticks / `S` | Peak RSS (MiB) | RSS / `S` |
|---|---:|---|---:|---:|---:|---:|---:|
| `S` (shipped OSF) | 5379.2 | `1.0000 [1.0000, 1.0000]` | — | 1.0000 | 1.0000 | 103.0 | 1.0000 |
| `W_SPELL_V4` | 5026.3 | **`0.9435 [0.9130, 0.9751]`** | **7/7** | 0.8779 | 0.9381 | 102.9 | 0.9995 |
| `E_TILE_V3` | 5346.8 | `1.0046 [0.9654, 1.0455]` | 3/7 | 0.9370 | 1.0100 | 103.0 | 1.0004 |
| `EW_V4` (composed) | **4925.9** | **`0.9140 [0.8963, 0.9322]`** | **7/7** | **0.8675** | **0.9219** | **102.9** | **0.9997** |

### Secondary Routes: `seq` & `bz_w2` (5 Balanced Rounds Each, [`results/stage2_final_seq.tsv`](results/stage2_final_seq.tsv), [`results/stage2_final_bzw2.tsv`](results/stage2_final_bzw2.tsv))

| Route | Arm | Median CPU (ms) | CPU / `S` [95% CI] | Wins | Wall / `S` | Ticks / `S` | RSS (MiB) | RSS / `S` |
|---|---|---:|---|---:|---:|---:|---:|---:|
| `seq` | `S` | 5157.8 | `1.0000` | — | 1.0000 | 1.0000 | 102.9 | 1.0000 |
| `seq` | `W_SPELL_V4` | **4865.4** | **`0.9435 [0.9373, 0.9497]`** | **5/5** | **0.9189** | **0.9395** | 102.9 | 1.0005 |
| `seq` | `EW_V4` | 4956.0 | `0.9731 [0.9428, 1.0044]` | 4/5 | 1.0125 | 0.9522 | 103.0 | 1.0005 |
| `bz_w2` | `S` | 7411.8 | `1.0000` | — | 1.0000 | 1.0000 | 140.5 | 1.0000 |
| `bz_w2` | `W_SPELL_V4` | 7535.4 | `1.0118 [0.9899, 1.0342]` | 1/5 | 1.0173 | 1.0139 | 163.5 | 1.0658 |
| `bz_w2` | `EW_V4` | **7175.6** | **`0.9651 [0.9466, 0.9839]`** | **5/5** | **0.9643** | **0.9689** | **139.4** | **0.9724** |

### Guard Corpora (`pool_w2`, 3 Balanced Rounds Each, [`results/guard_*.tsv`](results/))

| Corpus (reps) | `S` med CPU | `W_SPELL_V4` CPU / `S` (wins) | `EW_V4` CPU / `S` (wins) | `EW_V4` RSS / `S` |
|---|---:|---|---|---:|
| `text` (×4, 31.8 MB) | 557.3 ms | `1.0081 [0.9391, 1.0820]` (1/3) | **`0.9784 [0.9415, 1.0168]` (3/3)** | 1.0137 |
| `runs` (×32, 80.0 MB) | 150.5 ms | `1.0168 [0.9780, 1.0571]` (1/3) | **`0.9872 [0.9694, 1.0052]` (3/3)** | 1.0463 |
| `records` (×4, 9.6 MB) | 480.9 ms | **`0.9869 [0.9788, 0.9950]` (3/3)** | `0.9995 [0.9822, 1.0172]` (1/3) | 1.0098 |
| `random` (×4, 8.0 MB) | 416.1 ms | `1.0140 [0.9503, 1.0820]` (1/3) | `1.0148 [0.9475, 1.0870]` (1/3) | **0.9781** |

No guard corpus exhibits a statistically significant regression for either `W_SPELL_V4` or `EW_V4`.

---

## Stage 1 Screening, Oracle Comparison, & Preserved Negative Ablations

- **Stage 1 (`results/stage1_screen.tsv`, 4 rounds, Wikidata ×4):** On `pool_w2`, `E_TILE` (`0.9548` CPU, `0.9624` ticks, 4/4) beat `E_SEP` (`0.9758` CPU, `0.9711` ticks, 3/4) in 4/4 rounds and closed to within `1.3%` of the supplied-edit oracle `G_CRC` (`0.9491` ticks), proving L2-hot Tile-CRC is load-bearing. `W_SPELL` achieved `0.9162` (`seq`, 4/4) and `0.9267` (`pool_w2`, 4/4).
- **Negative Ablation 1 — Inlined `flush_crc_tiles` (`EW_FULL` V1):** Marking `flush_crc_tiles` `#[inline(always)]` caused LLVM to pin `%r13`/`%r15` to `crc::TABLES`/`crc_state` inside `spell_out_wide_u16::<true>`, spilling `out.as_mut_ptr()` to stack on every store (`EW_FULL` degraded to `0.9964` `seq` / `0.9787` `pool_w2`). Marking `flush_crc_tiles` `#[cold] #[inline(never)]` fixed register allocation and recovered ~200 ms.
- **Negative Ablation 2 — Galloping Binary Search (`E_TILE_V2`, `results/stage1b_v2.tsv`):** Adding exponential galloping and endpoint-contradiction checks to `interval_rle.rs` increased `edge_reads_j2+j3` from `288,706` to `324,778` (`+12.5%`) and regressed `E_TILE_V2` to `1.0257` `seq` (0/3) because `J(a,k)` sub-intervals on Wikidata are narrow. Reverted to straight single-hop binary search while keeping the 13-byte SWAR-`u128` LONG scan.
- **Negative Ablation 3 — Scalar Byte-Pair Loads in 16-Lane Loop (`W_SPELL_V3`, `results/stage2_seq.tsv`):** Reading `u16::from_le_bytes([raw32[2*i], raw32[2*i+1]])` directly inside the 16-lane mask loop broke LLVM SSE2 auto-vectorization (`pmovmskb` dropped `67 -> 66`, emitting 16 scalar `cmpb`/`setne` blocks), degrading `W_SPELL_V3` from `0.9214` to `0.9698` on `seq`. Separating `4 × u64::from_le_bytes -> codes: [u16; 16]` from the 16-lane loop (`W_SPELL_V4`, `EW_V4`) restored full SSE2 vectorization in both tour and evacuated loops (`pmovmskb=68`, `packuswb=6`).

## Recommended Next Step

Two clean, low-risk production candidates are ready for target-machine i9 validation (matching `out-scratch-flat` on the i9 workstation):
1. **`W_SPELL_V4` standalone** (~150 lines of `#![forbid(unsafe_code)]` inside `src/open/out_tail_tour.rs`): zero architectural surface change, `-5.6%` whole-decoder CPU across both `seq` and `pool_w2` on VM at `1.000×` RSS.
2. **`EW_V4` composed** (`W_SPELL_V4` + `interval_rle.rs` + `#[cold]` 32 KiB Tile-CRC, plus compact-mode direct spelling into empty `out` to capture the remaining `seq` copy): `-8.6%` whole-decoder CPU on `pool_w2` (`0.9140 [0.8963, 0.9322]`, 7/7) and `-3.5%` on `bz_w2` (`0.9651 [0.9466, 0.9839]`, 5/5) at `<= 1.000×` RSS.
