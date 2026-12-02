# Append-Only Investigation Log: `decoder-composition--open-runskip-selective-hybrid`

- **Frozen pre-data registration:** `registration.md` (commit `1e4e3e287cf1fe232e39b030e676af8821c5e5df`, SHA-256 `f92493f1117bf5235b8be5da8bfc3674203c7bd12b9746fbd1c858fd8a63d38f`)
- **Pinned corpus:** `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `233` Open blocks: `train = [0..117]`, `heldout = [117..233]`)

## Entry 1 — Stage 0 (Rule 0 Exactness) & Stage 1/2 Train Screen (`train = [0..117]`, `105,298,817` B)

- **Rule 0 Exactness (PASS, 0 failures):**
  - `invalid_rejections`: `3/3` PASS
  - `exhaustive_binary_ternary`: `2,283` cases (`n = 1..=6` binary, `n = 1..=5` ternary, all `orig_ptr`, multi-cycle & periodic), `34,245` checks, `0` failures; `min_assigned_reuse >= tau` verified on all `tau = 2` cases
  - `guards`: `24/24` blocks (`guard_runs`, `guard_random`, `guard_text`), `192` checks, `0` failures
  - `wikidata_open`: `233/233` blocks, `5,126` checks (BWT byte identity + `mibz2::rle::unrle` + `mibz2::crc::crc32 == expected_crc`), `0` mismatches, `0` `U_1` violations
- **Stage 1 Structural Census (`data/train_census.tsv`, `117` train blocks, `105.30 MB`):**
  - **Key Discovery — Repetition–Thin-Run Anti-Correlation:**
    - `ctrl_open_l16`: `13,042,101` visits (`8.07 B/visit`, `59.06 MB`)
    - `complete_top3_t1`: `2,866,668` visits (`36.73 B/visit`, `35.98 MB`)
    - `v1_open16_t2` (`tau = 2`, `U_1 = 0 B`): `2,516,143` shortcut hits cover `83.39%` of bytes (`34.90 B/hit`), leaving `16.61%` (`17.49 MB`) for Open fallback — **which requires `8,769,879` Open fallback visits (`mean_fb_B = 1.99 B/visit`, `4.06x` worse than the block average `8.07 B/visit`!)**, totalling `11,286,022` visits (`0.8654x` of `ctrl_open_l16`, NOT `~0.37x` as projected from block-average Open run length!) while inflating `m_base` from `13.04 M` to `15.76 M` (`71.43 MB`, `+20.9%`).
    - Why: `67.24%` (`8.77 M / 13.04 M`) of all Open thin-run anchors reside inside the `16.61%` high-entropy width-1 singleton tail, because selective `tau >= 2` contraction and Open thick-run elimination (`width > 16`) harvest the *same* `83%` repetitive BWT mass!
    - At `tau = 4, 8, 16`: `total_visits` rises to `12.12 M` (`0.930x`), `13.14 M` (`1.007x` — already *more* visits than `ctrl_open_l16`!), and `14.96 M` (`1.147x`).
  - **V2 Single-Pass Width-Gated Induction (`v2_l{0,1,2,3,7,16}_top3` vs `pure`):**
    - Retaining `I(top_3gram)` alongside `width <= L` adds `+2.7M..+2.8M` anchors at every `L >= 1` (`m` increases from `5.55 M -> 8.39 M` at `L=1`, `7.84 M -> 10.66 M` at `L=3`, `13.04 M -> 15.76 M` at `L=16`) because `I(top_3gram)` sits mostly inside thick runs.
    - At `L = 1` (`tau = 2`), `thick_strips` drops `-72.9%` vs `L = 0` (`7.58 M -> 2.05 M`), yet `m` jumps `2.93x` (`2.87 M -> 8.39 M`) and paid CPU stays `2.75x ctrl_open_prod` (`729 ms` vs `265 ms`).
  - **V3b Post-Open Short-Word 2-Hop Contraction (`v3b_open{16,32}_2hop`):**
    - Contracted `10.07 M / 13.04 M` (`77.2%`) of `L=16` anchors (`11.21 M / 16.58 M` at `L=32`), but required `13.04 M` serial 1-lane random edge lookups and minted `1.36 M` new dictionary entries (`+23.1 MB`), losing `1.93x` paid CPU (`511 ms` vs `265 ms`).
- **Stage 2 Train Benchmarks (`default` x86-64, `n = 5`, pinned CPU 0):**
  - **Q1 Prebuilt (`WARM` `ctrl_spread = 1.0447` VALID; `COLD64M` `1.0927` VALID):**
    - `ctrl_open16_4lane`: `163.53 ms` WARM / `160.01 ms` COLD64M (`1.0000x`)
    - `complete_top3_c32_1lane`: `49.38 ms` (`0.3020x`) WARM / `51.83 ms` (`0.3239x`) COLD64M
    - `v1_open16_t2_4lane`: **`180.95 ms` (`1.1065x`) WARM / `186.73 ms` (`1.1670x`) COLD64M** (SLOWER, zero overlap!)
    - `v1_open16_t2_1lane`: `229.36 ms` (`1.4026x`) WARM / `234.24 ms` (`1.4639x`) COLD64M
  - **Paid End-to-End (`WARM`, `ctrl_spread = 1.0626` VALID; COLD64M hit 10-min combined command timeout):**
    - `ctrl_open_prod` (verbatim `mibz2::bwt::OpenCells`): `265.38 ms` (`1.0000x`)
    - `ctrl_open_core_l16`: `323.55 ms` (`1.2192x`, excess from `open_core`'s 1.8 MiB lane buffers vs `lanes.rs`'s 16 KiB slabs)
    - `v2_sel_l7_top3`: `467.31 ms` (`1.7609x`); `v2_sel_l3_top3`: `526.99 ms` (`1.9858x`); `v2_sel_l1_top3`: `729.36 ms` (`2.7483x`); `v2_sel_l0_top3`: `1,094.46 ms` (`4.1241x`)
    - `v3a_open32_t8_4lane`: `801.07 ms` (`3.0186x`); `v3a_open32_t4_4lane`: `878.25 ms` (`3.3094x`); `v3a_open16_t4_4lane`: `898.23 ms` (`3.3847x`)
    - `v3b_open16_2hop`: `511.34 ms` (`1.9268x`); `v3b_open32_2hop`: `518.58 ms` (`1.9541x`)

## Entry 2 — Pre-Data Falsifier for V4a (`v4_compact_active`): Isolating Dead-Anchor Bloat vs Anti-Correlation Floor

- **Confound identified in Entry 1:** `v1_open16_t2_4lane` had `11.29 M` visits (`0.8654x` of `ctrl_open16_4lane`), yet ran `1.1065x–1.1670x` slower. Its edge table retained `4.47 M` bypassed/dead Open anchors (`m_base = 15.76 M`, `71.43 MB` vs `59.06 MB`).
- **Mechanism (`V4a` — `compact_active_hybrid`):** Offline oracle compaction of `HybridOpenMap` (`L = 16`, `tau in {2, 4}`) retaining ONLY the exact `m_active = total_visits` anchors reachable on the marked orbit (deleting all bypassed Open anchors and all unused dictionary entries, shrinking `rep_MB` *below* `ctrl_open16_4lane`'s `59.06 MB`).
- **Pre-data falsifier:** Run `v4_compact_t{2,4}_{1lane,4lane}` alongside `v1_open16_t{2,4}_4lane`, `ctrl_open16_4lane`, and `complete_top3_c32_1lane` in Stage 3 Q1 held-out confirmation (`default` and `JCC-32B`, `WARM` and `COLD64M`, `n = 7`).
  - If even oracle dead-anchor-compacted `v4_compact_t2_4lane` fails Rule 1 (`<= 0.85x ctrl_open16_4lane`), that proves the obstruction is intrinsic to the `0.865x` anti-correlation visit floor (`mean_fb_B ≈ 2.0 B/visit`) and long-word indirection, not dead-anchor bloat.
  - Also retain `v2_sel_l{1,3,7}_top3`, `v3a_open32_t{4,8}_4lane`, and `v3b_open16_2hop` in Stage 3 paid held-out confirmation (`default` and `JCC-32B`, `WARM` and `COLD64M`, `n = 7`) and `guards` (`n = 5`) to record complete, reproducible held-out evidence across every registered question (Q1, Q2, Q3).
