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

## Entry 3 — Stage 3 Held-Out Confirmation (`wikidata[117..233]`, `116` blocks, `104,398,845` B) & Final Verdicts

- **Frozen implementation commit:** `8f39b55da4968549d6825b498444529fc4dba3a8` (`cargo fmt --check` clean, `cargo clippy --release --all-targets -- -D warnings` clean, `#![forbid(unsafe_code)]`; CLI-only `--cache` flag added afterwards without changing any kernel code; all four binary SHA-256 hashes recorded append-only in `data/binaries.sha256`).
- **Rule 0 (Exactness, including V4a `compact_active`):** **PASS** (`3/3` invalid rejections, `34,245/34,245` exhaustive checks, `192/192` guard checks, `6,058/6,058` Wikidata checks including `mibz2::rle::unrle` + `crc32`, `0` `U_1` violations).
- **Held-Out Structural Census (`data/heldout_census.tsv`):**
  - `ctrl_open_l16`: `13,525,480` visits (`7.72 B/visit`, `61.53 MB`).
  - `complete_top3_t1`: `2,832,044` visits (`36.86 B/visit`, `36.83 MB`).
  - `v1_open16_t2`: `2,490,926` shortcut hits (`83.03%` bytes, `34.80 B/hit`, `U_1 = 0 B`) + **`8,712,963` Open fallback visits** (`16.97%` bytes, **`mean_fb_B = 2.03 B/visit`**, `3.80x` worse than `7.72 B/visit`, trapping `64.4%` of all Open thin-run anchors in the `16.97%` pruned tail) = `11,203,889` total visits (`0.8284x` of `ctrl_open_l16`), `m_base = 16.22 M` (`74.47 MB`).
  - `v4_compact_t2` (oracle active-only compaction): `11,203,889` anchors, **`52.12 MB`** (`-15.3%` smaller than `ctrl_open_l16`'s `61.53 MB`).
- **Rule 1 (Q1 Prebuilt Rescue of `#2257`, `data/heldout_q1_{default,jcc,jcc_warm_retry}.tsv`):** **SCOPED OBSTRUCTION (0/3 VALID cells pass `<= 0.85x`; JCC WARM UNRESOLVED `VOID x 2` at `1.2682`/`1.2713` under shared-VM `loadavg ~9.1`):**
  - `Default WARM` (`VALID 1.1257`, `n=7`): `ctrl_open16_4lane 175.13 ms` (`1.000x`), `complete_top3_c32_1lane 48.00 ms` (`0.2741x`), `v1_open16_t2_4lane 189.90 ms` (`1.0844x`), **`v4_compact_t2_4lane 168.26 ms` (`0.9608x`, overlap)**, `v4_compact_t4_4lane 176.01 ms` (`1.0050x`).
  - `Default COLD64M` (`VALID 1.0825`, `n=7`): `ctrl_open16_4lane 179.04 ms` (`1.000x`), `complete_top3_c32_1lane 51.73 ms` (`0.2889x`), `v1_open16_t2_4lane 194.63 ms` (`1.0871x`), **`v4_compact_t2_4lane 165.68 ms` (`0.9254x`, overlap)**, `v4_compact_t4_4lane 179.58 ms` (`1.0030x`).
  - `JCC COLD64M` (`VALID 1.1134`, `n=7`): `ctrl_open16_4lane 168.02 ms` (`1.000x`), `complete_top3_c32_1lane 51.81 ms` (`0.3083x`), `v1_open16_t2_4lane 188.18 ms` (`1.1200x`), **`v4_compact_t2_4lane 157.08 ms` (`0.9349x`, overlap)**, `v4_compact_t4_4lane 170.47 ms` (`1.0146x`).
  - `JCC WARM` (`UNRESOLVED VOID x 2`: `1.2682` / `1.2713`, `n=7`, retained verbatim): `v1_open16_t2_4lane 1.1123x / 1.1077x`, `v4_compact_t2_4lane 0.9268x / 0.9367x`.
- **Rule 2 (Q2/Q3 Paid End-to-End Composition, `data/heldout_paid_{default_warm,jcc_cold}.tsv`):** **SCOPED OBSTRUCTION (0/2 VALID held-out cells pass `<= 0.95x ctrl_open_prod`; all challengers `DISJOINT_SLOWER`):**
  - `Default WARM` (`VALID 1.1272`, `n=7`): `ctrl_open_prod 293.30 ms` (`1.0000x`), `ctrl_open_core_l16 360.81 ms` (`1.2302x`), `v2_sel_l7_top3 505.94 ms` (`1.7250x`), `v2_sel_l3_top3 557.44 ms` (`1.9006x`), `v2_sel_l1_top3 781.99 ms` (`2.6661x`), `v2_sel_l0_top3 1178.43 ms` (`4.0178x`), `v3a_open32_t8_4lane 857.38 ms` (`2.9232x`), `v3a_open32_t4_4lane 936.13 ms` (`3.1917x`), `v3a_open16_t4_4lane 971.91 ms` (`3.3137x`), `v3b_open16_2hop 528.53 ms` (`1.8020x`), `v3b_open32_2hop 552.15 ms` (`1.8825x`).
  - `JCC COLD64M` (`VALID 1.1937`, `n=5` under custody window): `ctrl_open_prod 280.15 ms` (`1.0000x`), `ctrl_open_core_l16 312.91 ms` (`1.1169x`), `v2_sel_l7_top3 463.47 ms` (`1.6544x`), `v2_sel_l3_top3 515.42 ms` (`1.8398x`), `v2_sel_l1_top3 730.53 ms` (`2.6077x`), `v2_sel_l0_top3 1150.65 ms` (`4.1073x`), `v3a_open32_t8_4lane 812.48 ms` (`2.9002x`), `v3a_open32_t4_4lane 896.63 ms` (`3.2006x`), `v3a_open16_t4_4lane 895.55 ms` (`3.1967x`), `v3b_open16_2hop 487.23 ms` (`1.7392x`), `v3b_open32_2hop 502.74 ms` (`1.7945x`).
  - Remaining 2 paid matrix cells (`Default COLD64M`, `JCC WARM`) omitted under the `16:52Z` custody deadline once both `Default WARM` and `JCC COLD64M` showed `1.65x–4.11x` disjoint regressions across every challenger.
- **Guards (`data/guards_{default,jcc}.txt`, `n=5`):**
  - `guard_random` (`VALID` both builds: `1.1731` Default, `1.2203` JCC): `8/8` blocks cleanly declined (`aux = 0`, zero extra peak memory on `V3a`), discovery overhead `+16.7%..+19.9%` (`> +5%` bar); `v3b_2hop` regresses `+66%..+84%`.
  - `guard_runs` and `guard_text`: sub-4 ms `schedstat` quantum (`VOID`, preserved honestly).

