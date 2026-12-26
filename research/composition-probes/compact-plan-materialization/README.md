# Compact `Plan`/`Finish` Materialization (`decoder-composition--compact-plan-materialization`)

Base: `master` at `d870a2a507eedc3171ce3de4f20aa15831b74179`.
No edits to production `src/`. All patches, census data, simulations, and Callgrind profiles live under this directory.

## Executive Summary

We investigated orthogonal representations to shrink mibz2's active ten-worker scratch footprint across the `Plan`/`Finish` boundary—without rebuilding the 2 KiB shared frame pool (`claude/loving-goodall-dg1hv3@54b17ed5`), reopening A2 (PR `#4114`, `daae1146a249690f725be8097e7dd93dae6b7bb3`), filling dead scratch, using `clflush`, or proposing huge pages.

**Main findings:**
1. **Materialization census (`LEDGER.md`, `data/census.tsv`):**
   - 7-bit ASCII literals (`< 128`) are **81.56%** of Wikidata Open visits (26.57M) and **75.99%** of distinct Open visits (71.52M); `128..=255` literals are **0.00%**, codes `>= 4,096` are **0.00% / 0.06%**.
   - Byte-aligned `tag128-biased` (256 B pages, 2-bit `pad` in top bits of `next_page: u16`) cuts live tape size from **222.7 → 131.9 KiB/blk (-40.8%)** on Wikidata and **408.4 → 253.3 KiB/blk (-38.0%)** on distinct (~**-41.8% / -38.6%** paged). It beats both `mask8` (145.8 / 278.8 KiB) and fixed-width bit packing (155.6 / 306.4 KiB).
   - `Program` dictionary (`slots[16] + widths + long`) is **63.4 KiB** (Wikidata) / **71.4 KiB** (distinct). `D1+D2` (elide constant `0..256` + `[u8; 8]` inline slots) shrinks it to **50.4 KiB** on both (**-20.6% / -29.4%**).
   - `mtf.ll` (`mtf.rs:934`) reserves 900 KB on 198 Wikidata non-Open blocks whose median output is **22 B** (max 1,183 B): capacity bloat, not hot active lines.
2. **Calibrated 10-worker shared-L3 simulation (`FORECAST.md`, `scripts/sim_l3_fast.c`):**
   - Shared 20 MiB 16-way inclusive L3 matches PR `#4114`'s A2 readback (`+2,578` LRU / `+2,743` Random / `+2,982` QLRU DRAM_R lines/blk vs measured `+2,690` = `+160 MB`).
   - `tag128_d2` cuts DRAM traffic by **-221 to -294 MB** on Wikidata x4 (R-stall budget **-0.84 ms mid `[-1.46, -0.36] ms`**, i.e., **0.39 cyc/visit**).
   - **Overlap:** ~**0%** with `b2v9` (PR `#4111`); **72.5%–86.9% R / 80.9%–90.2% W** with the 2 KiB shared frame pool (`54b17ed5`, leaving dictionary savings as the residual). **Bonus:** `tag128_d2` cuts the frame pool's **peak live 2 KiB frames by 36.5–38.0% (`1,790 → 1,110` frames, -1.33 MiB RSS)**.
3. **Verdict: `STOP` on all tested implementation arms.**
   - Deterministic Callgrind (`--branch-sim=yes`, `scripts/analyze_cg_exact.py`) proves **`p6` (`tag128-biased` + `inline8`, scalar `chase` encoder)** adds **+875.3M Ir (+17.11% ex-main) and +8.69M Bcm** on Wikidata x1 (2× pass) and `p5` adds **+2,920.9M Ir (+23.14%) and +30.07M Bcm** on `distinct-c00`—over **10×** past the `0.39 cyc/visit` DRAM R-stall price ceiling.
   - Root cause (line-level Callgrind): (a) scalar `chase` encoding adds **+1,012M Ir** and **3.16M Bcm** (`while i < take`), and (b) **`D2` (`inline8`)** pushes `>INLINE` word visits to **46.67%** (Wikidata) / **33.3%** (distinct), causing **3.47M / 11.16M Bcm** on `if len != LONG`. Meanwhile `spell_tag128_d2_avx2` *did* cut `spell` instructions by **-179.1M Ir (-22.9%)** on Wikidata.
   - Exactness verified: `p5` passed `EXACT_OK` + `MALFORMED_OK` on all 8 corpora (`w=1, 4`); `p6` passed `EXACT_OK` + `MALFORMED_OK` on Wikidata + distinct, the adversarial unit test `tag128_d2_adversarial_edges` (0xFE/0xFF escapes, `k=15` boundary at `len=18`, `len=0/8/9/72`, short-dst `None`, 70k-code roundtrip), and 28-epoch `wiki-x4-w4` (`vmhwm_kb` `938,644 → 938,136 KB`, **1.316× slower** on VM confirming Callgrind).
   - **All other arms stopped:** `M5` (+40.7M Ir, 0 L3 lines), `D2` (`inline8` Bcm), `D3` (0.26/0.11 KiB), `D4` (dependent load for 3.8/6.3 KiB), `strips` 12→8 B (overflow `>4,095`), `mask8` & `fixed-b` (dominated by `tag128`).
   - **Only viable reopen lever:** `tag128-biased` with a **SIMD/table-driven `chase` encoder** (`<= 2 Ir/code`, zero loop Bcm) **keeping `inline16`** (no `D2`), clearing `<= 0.39 cyc/visit` solo (`<= 0.08` stacked on the 2 KiB frame pool).

## Contents

- `LEDGER.md` — full scratch-materialization ledger (live vs capacity, code-ID skew, dictionary, `mtf.rs:934`).
- `FORECAST.md` — calibrated 10-worker inclusive-L3 results, PR `#4114` & `#4111` & frame-pool overlap, Callgrind X-ray, frozen whole-call forecast, joint ranking.
- `patches/` — reproducible diffs against `d870a2a5` `src/` (production `src/` on branch stays untouched):
  - `m1-m2-m3-tag128-d2-tight.patch` (`p6`, stopped research prototype; note `program/checks.rs` is legacy `u16`/`INLINE16` test code gated off only in scratch for running `tag128_d2_adversarial_edges`).
  - `d1d2-inline8-only.patch` (`p2`, ablation arm).
  - `m5-nostrips-copy.patch` (`p1`, stopped arm).
- `data/` — `census.tsv`, `sim_l3_results.txt`, `vm_timing_v1.txt`, `vm_timing_p6.txt`, and `callgrind/*.out`.
- `scripts/` — `analyze_census.py`, `sim_l3_fast.c`, `sim_l3_cal.c`, `analyze_cg.py`, `analyze_cg_exact.py`, `model_forecast.py`.

## Reproducing Key Checks

```sh
python3 research/composition-probes/compact-plan-materialization/scripts/model_forecast.py
python3 research/composition-probes/compact-plan-materialization/scripts/analyze_cg_exact.py \
  research/composition-probes/compact-plan-materialization/data/callgrind/p0-base.out \
  research/composition-probes/compact-plan-materialization/data/callgrind/p4-tag128-d2-12l-avx2.out \
  research/composition-probes/compact-plan-materialization/data/callgrind/p5-tag128-d2-branchless.out \
  research/composition-probes/compact-plan-materialization/data/callgrind/p6-tag128-d2-tight.out
```

Note on provenance: `p6` changes `src/open/out_tail_tour.rs` (B5-guarded AVX2 `spell_tag128_d2_avx2` with `p + 18 <= p_end` and `d + 24 <= d_end`) and `src/open/out_tail_tour/program.rs` (remains `#![forbid(unsafe_code)]`). No i9 dispatch was requested or performed.
