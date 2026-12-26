# Scratch Materialization Ledger (`Plan` → `Finish` Intermediate Footprint)

Investigation: `decoder-composition` / `scratch-materialization-ledger` (`plan-finish-intermediate-materialization`)  
Base commit: `d870a2a5` (`v0.5.38`, `worker-kernel-stack` default)  
Calibration anchors: PR #4114 (A2 i9 readback), `54b17ed5` (`claude/loving-goodall-dg1hv3`), `43e0349e` (wave 3 ranking), PR #4111 (`b2v9`), PR #4113 (SMT lifecycle).

## Executive Summary

We audited every active `Plan` → `Finish` intermediate buffer (`>= 32 KiB`) on `wikidata` (233 Open blocks), `wikidata-x4` (932 Open blocks), `distinct-c00` (342 Open blocks), and five guard corpora (`text-x8`, `random`, `records`, `runs`, `pattern`), independent of the 2 KiB shared frame pool (`43e0349e`), A2, `ClaimDead`, `clflush`, huge pages, and SMT finisher work.

**Bottom line:** Using constructor-first price ceilings calibrated to the i9's measured ten-worker physical ledger (`22 [12, 32]` cycles per DRAM line saved, net of L3 hit; `1 ms` wall = `52,468` cycles/Open-block), **only redundant-state elimination (`P3_clean`) clears the price ceiling as a viable survivor**. Two large byte-reduction mechanisms exist in `d870a2a5` (`Program` short-word duplication and `T1_mask16` page-tape compression), and both shrink real working-set or frame bytes sharply, **yet every tested constructor/speller implementation exceeds its CPU or branch-misprediction price ceiling** on `wikidata-x4` and `distinct-c00`.

This matches the physics of the ten-worker L3 cliff (`54b17ed5` `arena-replay.txt`): after the 2 KiB shared frame pool removes `~4,361` random-victim DRAM lines/blk, `dictionary` is only `~771` lines/blk and `tape` is `~1,755–1,945` lines/blk. Any representation change that pays more than `~15–25k Ir/blk` or `~300 Bcm/blk` for dictionary dedup, or `~1–2k Bcm/blk` for tape compression, loses net wall time on the i9.

## Joint Ranking (Frozen Whole-Call Forecasts, `wikidata-x4`, 10T, Fresh = `125.77 ms`)

Sign convention: **negative ms = faster (saved)**, **positive ms = slower (added)**. Every interval combines `P_LINE = 22 [12, 32]` cyc/line, `P_FAULT = 0.13 [0.11, 0.16]` ms/1k pages, `P_IR = 0.33 [0.20, 0.45]` cyc/Ir, and `P_BCM = 12 [8, 18]` cyc/Bcm (`data/forecast.py`, `data/forecast.txt`).

| Rank | Mechanism | `dIr/blk` | `dBcm/blk` | Break-Even Lines/blk | `minflt` Saved (med x4) | Solo Forecast (ms) | +2 KiB Arena (ms) | Verdict |
|---:|---|---:|---:|---:|---:|---:|---:|---|
| **1** | **`P3_clean`** (`D1` direct `&r.strips` via `rank.map` + `D2` lazy `cuts` + `D3` stop `mtf_fallback` swap) | `+31,005` | `-721` | **`+72 [+14, +81]`** | `24` (noise) | **`-0.05 [-0.24, +0.11]`** | **`-0.02 [-0.21, +0.13]`** | **Viable survivor** (`patches/p3-redundant-state.patch`, 115 lines, `0 unsafe`) |
| 2 | `P3_red` (earlier `if let Some` variant) | `+42,710` | `-774` | `+218 [+73, +441]` | `24` (noise) | `+0.01 [-0.22, +0.20]` | `+0.04 [-0.18, +0.22]` | Superseded by `P3_clean` |
| 3 | `P1_b2` (`dm1k` short-word dedup in dead `header[1024..2048]`, `INLINE=16`) | `+77,289` | `+532` | `+1,450 [+616, +3,696]` | **`351` (0-overlap)** | `+0.44 [+0.14, +0.74]` | `+0.50 [+0.22, +0.77]` | **STOP** (CPU ceiling vs `~167–300` dict DRAM lines/blk; `-1.51 MiB` RSS) |
| 4 | `P2_t1_fast_v2` (`T1_mask16`, 12-lane AVX2 + branchless literals + `bl64`) | `+15,155` | `+9,808` | `+5,577 [+2,547, +15,280]` | `111` (still zero-fills `max_pages*512`) | `+2.07 [+1.17, +3.35]` | `+2.15 [+1.29, +3.39]` | **STOP** (`while mask!=0` `Bcm` ceiling; `-21.1%` / `-24.6%` 2 KiB frames if solved) |
| 5 | `P1_b2 + b3_lit8` (`INLINE=8`, keep `0..256` literals) | `+280,924` | `+7,092` | `+8,082 [+3,529, +21,173]` | `574` | `+3.15 [+1.82, +4.69]` | `+3.22 [+1.93, +4.73]` | **STOP** (`9..16B` spill → `bl64` `Bcm`/`Ir` ceiling) |
| 6 | `P1_b2 + b3_strip` (`INLINE=8`, strip `0..256` literals) | `+67,760` | `+25,118` | `+14,717 [+6,703, +40,218]` | **`683` (0-overlap)** | `+5.89 [+3.70, +9.02]` | `+5.98 [+3.83, +9.07]` | **STOP** (`if c<256` `Bcm` ceiling) |
| 7 | `P2_t1_avx2` (8-lane `mask16`, safe spell) | `+454,615` | `+10,943` | `> +12,000` | — | — | — | **STOP** (libc `memcpy` `Bcm`/`Bi`) |
| 8 | `P2_t1` (scalar `T1_mask16`) | `+1,349,880` | `+43,327` | `> +42,000` | — | — | — | **STOP** (30× over ceiling) |

**Sensitivity on `distinct-c00` (scaled to 932 Open blocks):** `P3_red` `-0.06 [-0.39, +0.21] ms` solo / `-0.04 [-0.35, +0.22] ms` `+arena`; `P1_b2` `+0.68 [+0.10, +1.26] ms`; `P2_t1_fast_v2` `+6.19 [+3.69, +9.38] ms`; `P1_b2 + b3_strip` `+15.44 [+9.76, +23.35] ms`.

**Upside note on `P3_clean`:** `__memcpy_avx_unaligned_erms` alone dropped **`-9.02M Ir` (`-38,715 Ir/blk`)** and **`-9.04M Dw`**, `-145.6k D1mr`, `-144.4k D1mw` on `wikidata`. Exclusive Callgrind diff showed the remaining `+7.22M Ir` net delta came from LLVM register/inlining shift in unmodified `eliminate_narrow_bm8_avx2` (same class as the `#3747` layout sensitivity noted in `out_tail_tour.rs`). If that layout drift is eliminated on an i9 build, `P3_clean` improves to **`-0.50 [-0.71, -0.31] ms`** (`-1,003` break-even lines/blk — a net win even at zero DRAM savings).

## Key Engineering Insights

1. **Why `P1_b2b3` lost despite `-1.05M` to `-3.80M D1mr` and `-683` zero-overlap pages:**
   - Stripping literals `0..256` (`P1_b2b3_strip`) adds an unpredictable `if c < 256` branch on every code (`+25.1k Bcm/blk` `wiki`, `+60.6k Bcm/blk` `c00`).
   - Keeping literals in `slots8` (`P1_b2b3_lit8`) removed `4.2M Bcm` (`wiki`) / `16.4M Bcm` (`c00`), proving the branch diagnosis — yet spilling `9..=16B` words (`18.3%` of unique short words) into `long` turned 1-instruction `movdqu` copies into `len == LONG` + `copy_long_avx2_bl64` calls (`+281k Ir/blk`, `+7.1k Bcm/blk`).
   - Keeping `INLINE = 16` (`P1_b2`) preserves `spell_inline_long_avx2` completely untouched (`Bi` unchanged: `338,826` vs `338,818`), capturing `-17.6% / -41.9%` `emit()` dict lines and `-351` zero-overlap pages (`-1.51 MiB` RSS) with zero `unsafe` — yet its `+77.3k Ir/blk` (`~69 Ir/short-word`) still exceeds the small `~771–1,000` line/blk dictionary DRAM budget.

2. **Why `P2_t1_fast_v2` (`T1_mask16`) hit a subtle double trap:**
   - Eliminating `if mask == 0`, `if prev < i`, `if nlit <= 8`, and the libc `memcpy` tail brought `Ir` all the way down to **`+0.12%` (`+15.2k Ir/blk`)**, `Dr` down **`-20.8M`**, `D1mw` down **`-309k`**, and `Bi` down `-862k` (`1.30M → 439k`).
   - Source annotation traced **92% of the remaining `+2.29M Bcm` delta** (`+2.10M / +2.29M`) to `while mask != 0` (`1.77M`, trip-count misprediction across `1.67M` 16-code groups) and `if prev < 16` (`325k`).
   - Furthermore, because `program.rs:115` still allocates and zero-fills `max_pages * U16_PAGE_BYTES`, solo `wikidata-x4` `minflt` dropped only `-111` pages (`220,778 → 220,667`). Its `-21.1%` / `-24.6%` frame reduction only materializes **on top of** the 2 KiB shared frame pool (`43e0349e`). A 64-code `mask64` grouping (4× fewer trip-count exits) or an i9 PMU test (real Raptor Cove TAGE vs Callgrind's simple predictor) is the only justified follow-up.

3. **Why `P3_clean` survives honestly:**
   - Eliminates the redundant `copy_from_slice` of `r.strips` (`38.9 KiB/blk`) into `o.edges` (`D1`), stops re-zeroing unused `cuts` epochs (`D2`, verified safe against `src/runs/ranks.rs:421–426`), and stops `contiguous.rs:226` from swapping tiny `mtf_fallback` `s.ll` (`max 45 B`) into `buf.pre` (`D3`, removing ~`8.5–12 MiB` reserved capacity).
   - Zero `unsafe`, `115` diff lines, **zero code conflict with `b2v9` (PR #4111)**, and **cleanly orthogonal to the 2 KiB shared frame pool (`43e0349e`) and SMT lifecycle (PR #4113)**.

## Overlap With `b2v9` (#4111) and Shared Frame Pool (`43e0349e`)

- **`b2v9` (PR #4111):** modifies `src/open.rs`, `src/open/endpoint.rs`, `src/open/endpoint/out_scratch_flat.rs`, `src/open/endpoint/out_scratch_flat/retained.rs`, `src/open/interval_rle.rs`, `src/open/out_tail_tour/program.rs` (+3/-2 lines), and `src/open/outq.rs`. `P3_clean` touches none of `retained.rs`, `interval_rle.rs`, or `program.rs`; its hunks in `open.rs`, `out_scratch_flat.rs`, and `outq.rs` are disjoint from `b2v9` (`PrefixQueues::visit` reads only `cuts[0..cuts_used]`, which `D2` preserves).
- **2 KiB shared frame pool (`54b17ed5` / `43e0349e`):** owns `outq` chunks (`s.rle[0..tape]`) and `buf.pre` tape pages. `P3_clean` removes non-pooled redundant copies (`D1`), unused `cuts` writes (`D2`), and spurious 900 KiB `buf.pre` promotions (`D3`). We do **not** sum DRAM savings linearly across overlapping arms; the `+arena` column discounts direct savings to match `arena`/`arenaS` unit shares.
- **No i9 dispatch or production edits:** Per scope, no `src/` edits were made on this branch, no heavy CI was run, and no i9 job was queued.

## Verification Receipts

- **Exact parity (10T):** All prototypes passed all 8 corpora (`fb=false`, exact FNV-1a hashes matching `stock` `d870a2a5`), `dmg` (180 corrupted/truncated cases: `ok=0 err=180 fb=0 sig=d301284e610e1a50`), and `multiepoch` (`len=209700196 fb1=false fb2=true fnv=7e03818a3b10adaa`). Final `P3_clean` receipt: `data/p3-clean-parity.txt`.
- **5-run 10T `minflt`/`maxrss_kb`:** `data/minflt-5run.txt` (zero-overlap `-351` pages for `P1_b2` and `-683` for `P1_b2b3_strip` on `wikidata-x4`).
- **Patch check:** `git apply --check research/composition-probes/scratch-materialization-ledger/patches/p3-redundant-state.patch` exited 0 against `d870a2a5`.
- **Exact data files:** `LEDGER.md`, `data/census.txt`, `data/callgrind-summary.tsv`, `data/minflt-5run.txt`, `data/forecast.py`, `data/forecast.txt`, `data/p3-clean-parity.txt`, `patches/p3-redundant-state.patch`.

## Limitations & Next Step

- **No wall-time benchmark on this shared 4-vCPU VM:** All CPU/memory comparisons use deterministic 1T Callgrind, exact census counts, and 5-run `minflt`/`maxrss_kb`, calibrated to PR #4114's i9 physical ledger.
- **Recommended next action (if promoted):** Rebase `patches/p3-redundant-state.patch` onto current `master` (or stack cleanly on `b2v9` once settled), isolate `eliminate_narrow_bm8_avx2` layout drift (so `-9.02M Ir` `__memcpy` lands cleanly without `+16M Ir` register spill), and verify on i9 with `perf stat` alongside the fresh-output 2 KiB frame pool campaign. Do **not** pursue `P1_b2` or `T1_mask16` (16-code loop) without a verified sub-ceiling constructor (`<20k Ir/blk` for `dm1k`, or `mask64`/i9-TAGE confirmation for tape compression).
