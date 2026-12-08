# Open-Run-Skipping Selective Partial Contraction (`decoder-composition--open-runskip-selective-hybrid`)

**Investigation ID:** `decoder-composition--open-runskip-selective-hybrid` (programme `decoder-composition`, mechanism `open-runskip-selective-hybrid`, `#![forbid(unsafe_code)]`, zero edits to `src/`, root `Cargo.toml`, or `frontier/atlas/catalog.json`).

## Executive Summary & Frozen Verdicts

This investigation tested whether composing an **Open-run-skipping (`OpenCells`, `width > L`) base** with **selective partial contraction** can:
1. **(Q1 — Prebuilt rescue of `#2257` Q1):** compress `#2257`'s `17.72 M` single-byte fallback steps on the `16.97%` pruned singleton tail of selective `top_3gram` ($\tau \ge 2$, `U_1 = 0%`) into multi-byte Open hops and beat `ctrl_open16_4lane` (`<= 0.85x`);
2. **(Q2 — Single-pass selective width-gated induction, `V2`):** slash `v4d`'s `7.51 M`-run elimination cost by keeping width-$<\tau$ thin runs as uniform Open anchors alongside $I(\text{top\_3gram})$;
3. **(Q3 — Two-stage post-Open selective contraction, `V3a` / `V3b`):** pay for selective contraction on top of `Open(L = 16, 32)` end-to-end (`C + E + RLE1 + CRC32`) against verbatim `mibz2::bwt::OpenCells`.

| Gate | Verdict | Evidence Summary (Held-Out `wikidata[117..233]`, `116` blocks, `104.40 MB`) |
|---|---|---|
| **Rule 0 (Exactness)** | **PASS (`0` failures)** | `3/3` invalid rejections, `34,245/34,245` exhaustive binary/ternary checks (`n = 1..=6`), `192/192` guard checks, `6,058/6,058` Wikidata checks (BWT byte identity + `mibz2::rle::unrle` + `crc32 == expected_crc`), `0` `U_1` violations |
| **Rule 1 (Q1 Prebuilt Rescue)** | **SCOPED OBSTRUCTION (`0/3` VALID cells)** | Uncompacted `v1_open16_t2_4lane` runs **`1.084x–1.120x`** slower than `ctrl_open16_4lane` (`74.47` vs `61.53 MB`). Even **oracle dead-anchor-compacted `v4_compact_t2_4lane`** (`52.12 MB`, `-15.3%` smaller) reaches only **`0.925x–0.961x`** (overlapping repeats, failing `<= 0.85x`, still `3.0x–3.5x` slower than `complete_top3_c32_1lane`) |
| **Rule 2 (Q2/Q3 Paid End-to-End)** | **SCOPED OBSTRUCTION (`0/2` VALID cells)** | Every paid challenger is `DISJOINT_SLOWER` vs verbatim `mibz2::OpenCells + RLE1 + CRC32`: `V2` (`1.65x–4.11x`), `V3a` (`2.90x–3.31x`), `V3b` (`1.74x–1.88x`) across both `Default WARM` (`n=7`) and `JCC-32B COLD64M` (`n=5`); `guard_random` discovery adds `+16.7%..+19.9%` (`> +5%`) |

## Core Discovery: The Repetition–Thin-Run Anti-Correlation

Why did `#2257`'s Open-run-skipping fallback rescue fail even **prebuilt** and even after **oracle dead-anchor compaction**?

| Arm (`heldout`, `116` blocks, `104.40 MB`) | `m_base` | `short_hits` | `short_cov` | `open_fb_steps` | `total_visits` (`vs Open16`) | **`mean_fb_B`** | `rep_MB` |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_l16` | `13,525,480` | `0` | `0.00%` | `13,525,480` | `13,525,480` (`1.000x`) | **`7.72 B`** | `61.53` |
| `complete_top3_t1` | `2,832,044` | `2,832,044` | `100.00%` | `0` | `2,832,044` (`0.209x`) | — | `36.83` |
| `v1_open16_t2` (`U_1 = 0 B`) | `16,215,756` | `2,490,926` | `83.03%` | **`8,712,963`** | `11,203,889` (`0.828x`) | **`2.03 B`** | `74.47` |
| `v4_compact_t2` (oracle active-only) | `11,203,889` | `2,490,926` | `83.03%` | **`8,712,963`** | `11,203,889` (`0.828x`) | **`2.03 B`** | **`52.12`** |
| `v1_open16_t4` (`U_1 = 0 B`) | `16,215,756` | `2,419,405` | `78.82%` | `9,868,560` | `12,287,965` (`0.909x`) | `2.24 B` | `72.07` |
| `v1_open16_t8` (`U_1 = 0 B`) | `16,215,756` | `2,336,036` | `74.27%` | `11,048,220` | `13,384,256` (`0.990x`) | `2.43 B` | `70.91` |

The `#2257` rescue hypothesis assumed Open-run-skipping would compress the `17.72 MB` (`16.97%`) pruned singleton tail at the block average (`7.72 B/visit`, yielding `~2.3 M` fallback hops and `~4.8 M` total visits). In reality:
- Selective `top_3gram` ($\tau \ge 2$) and Open thick-run elimination (`width > 16`) harvest the **same `83%` repetitive BWT mass**.
- The `16.97%` pruned width-1 singleton tail concentrates **`64.4%` (`8.71 M / 13.53 M`; `67.2%` on train) of ALL OpenCells thin-run anchors**, collapsing Open fallback yield by **`3.80x`** (`7.72 -> 2.03 B/visit`; `4.06x` on train `8.07 -> 1.99 B/visit`).
- Thus **`77.8%` of all visits** (`8.71 M / 11.20 M`) in `v1_open16_t2` are spent traversing just `341,118` skipped `top_3gram` anchors (`~25.5` Open hops per skipped anchor), creating an intrinsic **`0.828x` visit floor** that even oracle dead-anchor compaction (`v4_compact_t2_4lane`, `52.12 MB`) cannot turn into a `<= 0.85x` prebuilt speedup.

## Q1 Prebuilt Held-Out Timings (`116` blocks, thread CPU median ms, `n = 7`)

| Arm | `rep_MB` | Default WARM (`VALID 1.126`) | Default COLD64M (`VALID 1.083`) | JCC COLD64M (`VALID 1.113`) | JCC WARM (`VOID x 2`)* |
|---|---:|---:|---:|---:|---:|
| `ctrl_open16_4lane` | `61.53` | `175.13` (`1.000x`) | `179.04` (`1.000x`) | `168.02` (`1.000x`) | `168.10 / 168.49` |
| `complete_top3_c32_1lane` | `36.83` | `48.00` (`0.274x`) | `51.73` (`0.289x`) | `51.81` (`0.308x`) | `51.37 / 51.67` |
| `v1_open16_t2_1lane` | `74.47` | `240.93` (`1.376x`) | `248.08` (`1.386x`) | `251.81` (`1.499x`) | `243.21 / 245.44` |
| `v1_open16_t2_4lane` | `74.47` | `189.90` (`1.084x`) | `194.63` (`1.087x`) | `188.18` (`1.120x`) | `186.97 / 186.65` |
| `v4_compact_t2_1lane` | `52.12` | `194.41` (`1.110x`) | `198.79` (`1.110x`) | `198.71` (`1.183x`) | `194.18 / 200.00` |
| **`v4_compact_t2_4lane`** | **`52.12`** | **`168.26` (`0.961x`)** | **`165.68` (`0.925x`)** | **`157.08` (`0.935x`)** | `155.79 / 157.84` |
| `v1_open16_t4_4lane` | `72.07` | `194.30` (`1.110x`) | `201.06` (`1.123x`) | `191.29` (`1.139x`) | `203.64 / 191.50` |
| `v4_compact_t4_4lane` | `54.23` | `176.01` (`1.005x`) | `179.58` (`1.003x`) | `170.47` (`1.015x`) | `171.19 / 168.21` |
| `v1_open16_t8_4lane` | `70.91` | `215.90` (`1.233x`) | `212.14` (`1.185x`) | `207.13` (`1.233x`) | `203.18 / 203.33` |
| `v1_open32_t2_4lane` | `87.82` | `207.35` (`1.184x`) | `210.98` (`1.178x`) | `207.60` (`1.236x`) | `210.07 / 203.77` |

*\*JCC WARM recorded a single-repeat spike (`spread = 1.2682` / `1.2713` under shared-VM `loadavg ~9.1`) and is reported as `UNRESOLVED (VOID x 2)` per the frozen single-retry rule.*

## Q2/Q3 Paid End-to-End Held-Out Timings (`C + E + RLE1 + CRC32`, thread CPU median ms)

| Arm | `peak_KiB` | Default WARM (`n=7`, `VALID 1.127`) | JCC COLD64M (`n=5`, `VALID 1.194`) | Primary Cost Mechanism |
|---|---:|---:|---:|---|
| `ctrl_open_prod` (verbatim `mibz2`) | `~1050` | **`293.30` (`1.000x`)** | **`280.15` (`1.000x`)** | Shipped `OpenCells` (`4 KiB` bounded slabs + `unrle` + `crc32`) |
| `ctrl_open_core_l16` | `894` | `360.81` (`1.230x`) | `312.91` (`1.117x`) | Standalone `open_core` (`1.8 MiB` lane bufs vs `16 KiB` slabs) |
| `v2_sel_l7_top3` | `2,394` | `505.94` (`1.725x`) | `463.47` (`1.654x`) | Keeping `I(top_3gram)` adds `+2.77 M` anchors + `1.88x` thick strips |
| `v2_sel_l3_top3` | `2,398` | `557.44` (`1.901x`) | `515.42` (`1.840x`) | `2.94x` thick strips (`1.11 M` vs `379k`), `10.49 M` anchors |
| `v2_sel_l1_top3` | `2,585` | `781.99` (`2.666x`) | `730.53` (`2.608x`) | `5.74x` thick strips (`2.18 M`), `8.11 M` anchors (`5.30 M` width-1) |
| `v2_sel_l0_top3` | `2,130` | `1,178.43` (`4.018x`) | `1,150.65` (`4.107x`) | Complete `top_3gram` via `endpoint::induced` (`7.46 M` strips) |
| `v3a_open32_t8_4lane` | `3,649` | `857.38` (`2.923x`) | `812.48` (`2.900x`) | Double construction (`disc + Open + pruned trie`) + slower consumer |
| `v3a_open32_t4_4lane` | `3,649` | `936.13` (`3.192x`) | `896.63` (`3.201x`) | Double construction + `13.43 M` visits (`2.01 B/fb-visit`) |
| `v3a_open16_t4_4lane` | `3,640` | `971.91` (`3.314x`) | `895.55` (`3.197x`) | Double construction + `12.29 M` visits (`2.24 B/fb-visit`) |
| `v3b_open16_2hop` | `1,049` | `528.53` (`1.802x`) | `487.23` (`1.739x`) | `13.5 M` serial 1-lane random edge loads + `1.38 M` new dict words (`+23.4 MB`) |
| `v3b_open32_2hop` | `1,221` | `552.15` (`1.883x`) | `502.74` (`1.795x`) | Same serial 1-lane contraction tax (`17.3 M` anchors, `+17.6 MB`) |

## Scope Boundaries, Caveats, and Smallest Next Openings

- **Caveats:** Local 2-vCPU Haswell VM diagnostic (`rustc 1.100.0`, pinned CPU 0, `/proc/thread-self/schedstat` thread CPU ns), not physical i9-10900K. `JCC WARM` Q1 was `VOID x 2` under shared-VM contention (`loadavg ~9.1`), and `Default COLD64M` / `JCC WARM` paid cells were omitted under the `16:52Z` custody deadline once `Default WARM` (`n=7`) and `JCC COLD64M` (`n=5`) showed `1.65x–4.11x` disjoint regressions. `guard_runs` and `guard_text` hit the `4 ms` `schedstat` tick floor (`VOID`).
- **What this rules out vs leaves open:**
  1. **Ruled out (scoped):** Using Open-run-skipping (`L = 16, 32`) as the fallback for selective `top_3gram` ($\tau \ge 2$), single-pass `width <= L` + `I(top_3gram)` union retention, and serial per-anchor 2-hop post-Open contraction on Wikidata Open blocks.
  2. **Sharpened next opening:** To achieve `complete_top3`'s `48–52 ms` (`0.27x–0.31x`) consumer without paying `12 M` elimination steps, a constructor must contract the `~341k` skipped singleton anchors **directly** (avoiding both `8.71 M` Open fallback visits and `17.72 M` 1-byte `FL` steps) — or eliminate `Open`'s `Pass1` (`37.5%` of Open `Ir`, `5.01 Ir/B`) via MTF-to-construction fusion (`mtf-fold-streaming-admission` / `default-a5a6a-fast-build`).

## Reproducibility & Pins

- **Pre-data registration:** `registration.md` (commit `1e4e3e28`, SHA-256 `f92493f1117bf5235b8be5da8bfc3674203c7bd12b9746fbd1c858fd8a63d38f`)
- **Frozen implementation:** `8f39b55da4968549d6825b498444529fc4dba3a8` (plus CLI-only `--cache` split)
- **Corpus:** `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`)
- **Raw data & manifest:** `data/MANIFEST.sha256`
