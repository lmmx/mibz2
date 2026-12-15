# Two-Stack Writer Economics and Idealised Evaluation Headroom Bound

- **Investigation:** `decoder-composition--two-stack-writer-economics` (`two-stack-writer-economics-2x2-bound`)
- **Base commit:** `bc8fb453e4a722569ada73b38088a68fde6bdd95` (`origin/master`)
- **Pinned sources drawn on (reused, not duplicated):**
  - `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (two-stack reference constructor and `Reader<8>`)
  - `1229a0eb3b7adf805937b685d409694a4788d917:research/composition-probes/two-stack-direct-output/` (direct paired-span output evaluation)
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md)
- **Data receipts:** [`wikidata_431_economics.csv`](wikidata_431_economics.csv), [`wikidata_431_open.csv`](wikidata_431_open.csv), [`w00_economics.csv`](w00_economics.csv), [`w00_open.csv`](w00_open.csv), [`findings.tsv`](findings.tsv)
- **Host / clock:** 2-vCPU Xeon 2.30 GHz VM (AVX2 + BMI1 + PCLMULQDQ), 1T `CLOCK_THREAD_CPUTIME_ID` (immune to concurrent VM sibling preemption; VM diagnostic only, never a production claim). Production i9 reference: `158.8 ms` shipped 0.5.24 on Wikidata ×4 (`838.80 MB`, target `83.88 ms`).

## Executive Summary & Headline Verdict

We crossed **Real vs Supplied two-stack grammar** against **Existing (`Reader<8>`) vs Direct-Span (working, reused from `1229a0eb`) vs Idealised Direct-Span (strictly labelled BOUNDS, not working decoders)** plus **Matched Fully Paid Open** (`mibz2` 1T `OpenCells`) across all **431 pinned Wikidata blocks** (`209,700,196` decoded bytes, `233` large blocks, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and the `w00` slice (`37` blocks, `19,800,013` decoded bytes, SHA-256 `010e1c5f1099537ae7b989fd2d73280fb21b2f6d443ea909dd699c6eda809b24`), with every arm linked against `mibz2`'s **exact production AVX2+BMI1 RLE1 and PCLMULQDQ CRC-32** (`libmibz2_rle_crc.a`) and verified **100% byte-exact and CRC-32 exact**.

**Five structural conclusions for the synthesis lane and companion peers:**

1. **Scalar delivery confounded earlier writer comparisons by `~1.30 s` on 431 blocks.** Replacing `1229a0eb`'s scalar C++ RLE1+CRC (`1,344–1,364 ms`) with `mibz2`'s production AVX2 RLE1 + PCLMUL CRC (`56.2–57.5 ms` cold / `47.1–48.9 ms` warm, `3.7 GB/s` 1T) removes `24×` of artificial harness overhead and exposes the true grammar-evaluation bill.
2. **At `t = 16` (Open-equivalent), writer engineering has ZERO headroom over Open's walk.** Even after eliminating `1229a0eb`'s redundant 3rd dependent load (`rev_terminal[y]`, `106.3 MB`), bit-packing `PortStep` from 8 B to 4 B (`106.3 MB`, matching Open's `edges[..m]`), and adding idealised 4-lane MLP with free anchors (`BOUND_packed4b_4lane`), cold supplied evaluation is **`334.2 ms`** (`286.8 ms` emit + `47.3 ms` RLE1/CRC; warm 1-lane emit inside `S_direct_report_inline16_fused` is `248.2 + 48.6 = 296.8 ms`) vs matched 1T Open eval-only **`279.7 ms`** (`222.8 ms` warm 4-lane walk + `56.9 ms` RLE1/CRC). Both execute the **exact same `26,576,381` external port visits** (`7.89 B/visit`). Meanwhile `t = 16` real construction+prep (`684.7 + 499.1 + 136.4 = 1,320.2 ms`) is **`4.13×`** Open's `319.8 ms` construction (`1,619.8 ms` vs `637.9 ms` Open post-MTF = **`2.54×` slower**).
3. **Genuine evaluation headroom exists in TWO distinct mechanisms — and BOTH hit a clear mathematical wall without shared spelling or walk elimination:**
   - **Mechanism A — Deeper contraction (`t = 16 -> 4 -> 1`, fewer dependent port visits):** Cutting visits from `26.58M` (`t=16`) to `17.07M` (`t=4`) lowers `BOUND_packed4b_4lane` to **`259.2 ms`** cold (`211.6 ms` emit, `-22.4%` vs `t=16`) and warm 1-lane emit to **`173.8 + 48.6 = 222.4 ms`** (`-20.5%` vs Open eval-only). Going further to `t = 1` (`10.86M` visits, **`2.45×` fewer visits than Open**, `19.32 B/visit`) drops warm 1-lane emit to **`141.7 + 54.1 = 195.8 ms`** (`-30.0%` vs Open eval-only), **BUT cold `BOUND_packed4b_4lane` stalls at `263.8 ms`** because expanding `t = 1`'s `3.74M` unique Reports without sharing blows the phrase store up to **`215.8 MB` (`926 KiB/large block` — larger than the `209.7 MB` decoded output!)**, saturating L3/DRAM and costing **`1,420.7 ms`** (`156.5M` wire hops) in `prep`!
   - **Mechanism B — Eliminating dependent port lookups (`BOUND_ordered_phrases`, idealised bound):** Replacing the dependent pointer chase with a sequential ordered `u32` phrase-ID stream (`68–106 MB`) + phrase gathers + AVX2 RLE1/PCLMUL CRC cuts evaluation to **`122.9 ms`** (`t=4`, `75.8 + 47.1 ms`) — **`0.44×` Open eval-only** (saving **`156.8 ms` / `-56.1%`** of Open's evaluation!). Eliminating phrase gathers as well hits the **`56.2 ms`** (`BOUND_ordered_flat_rle`) AVX2 RLE1 + PCLMUL CRC floor (**`0.20×` Open eval-only**).
4. **At `t = 0` (single-row full grammar), the grammar's delivery footprint AND wire-hop count defeat every writer:** Even streaming the `479.9 MB` `Book` footprint once with zero pointer chasing (`BOUND_footprint_stream`) costs **`100.8 ms`** (`42.8 ms` DRAM bandwidth + `58.1 ms` RLE1/CRC). Working supplied evaluation costs **`2,002.4 ms`** (`S_direct_fwd_lazy16`, `90.0M` hops) to **`4,230.8 ms`** (`S_ref_packed`, `2,927 ms` prep + `1,238 ms` emit, `1.28 GB` tables) — **`7.2×–15.1×` slower than Open eval-only**.
5. **No i9 run is justified today; a sharp discriminating i9 question is identified for the next phase.** Once shared spelling compresses `t = 1`'s `215.8 MB` phrase store to `<= ~60 KiB/block`, its `46.0 MB` 4B edge table (`197 KiB/large block`) fits inside the i9-10900K's private **256 KiB L2** (unlike Open's `~456 KiB/block`), directly testing whether deeper contraction breaks Open's `+92.6 core-ms` L3-miss contention stall under 8-worker concurrency.

---

## 1. Matched Fully Paid Open Baseline (`wikidata.bz2`: 431 blocks, `209.70 MB` decoded, 1T `CLOCK_THREAD_CPUTIME_ID`)

All Open rows run on the exact same VM, corpus, and `CLOCK_THREAD_CPUTIME_ID` clock (`wikidata_431_open.csv`, median of 5 warm rounds, byte- and CRC-exact). Open's `OpenCells` admits all `233/233` large blocks (`120,613,698 B = 120.61 MB` total built tables = **`517.7 KiB/large block`**; `233/233` 4-lane walks, `0` fallbacks).

| Matched Open Arm | Clock | Median (ms) | `scan` | `mtf` | `construct` | `walk` | `rle+crc` | Built Footprint | Role in 2×2 Comparison |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `mibz2_decode_cells_1t` (`EagerCells`) | thread CPU | **889.39** | — | — | — | — | — | — | Shipped 1T `decode` reference |
| `mibz2_open_1t_full` (`OpenCells`) | thread CPU | **798.99** | 67.28 | 93.85 | 319.79 | 222.77 | 56.89 | 120.61 MB | Full end-to-end 1T Open (`262.5 MB/s`; ~38.4 ms output grow/small blocks) |
| **`mibz2_open_1t_post_mtf_cpu`** | thread CPU | **637.86** | — | — | 319.79 | 222.77 | 56.89 | 120.61 MB | **Matched control for Real-grammar two-stack arms** |
| **`mibz2_open_1t_eval_only_est`** | thread CPU | **279.66** | — | — | — | 222.77 | 56.89 | 120.61 MB | **Matched control for Supplied-grammar & BOUND arms** (`8.38 ns/visit` walk) |
| `mibz2_open_1t_rle_crc_only` | thread CPU | **56.89** | — | — | — | — | 56.89 | 0 MB | Production AVX2+BMI1 RLE1 + PCLMULQDQ CRC-32 + fold (`3.69 GB/s`) |
| `mibz2_decode_par2_all_real` (2T) | wall | 971.62 | — | — | — | — | — | — | 2-vCPU VM wall context (subject to sibling contention) |

*(On `w00`, 37 blocks / `19.80 MB`: `mibz2_open_1t_full` = `58.29 ms`, `scan` = `5.67 ms`, `mtf_runs` = `7.57 ms`, `rle_crc` = `5.26 ms`, `post_mtf_cpu` = `45.05 ms`, `open_built` = `10.13 MB` across 22 large blocks.)*

---

## 2. Stage 0 (Headroom First): Supplied-Grammar Idealised Bounds (`431` Wikidata blocks, `209.70 MB`)

> **BOUND LABEL:** Every `BOUND_*` row below is an **IDEALISED BOUND, NOT A WORKING DECODER**. Offline pre-computation supplies pre-expanded phrases, fused port tables, exact 4-lane split anchors, or exact visit order outside the clock. Every bound still charges **actual table delivery footprint** (cold streaming across all 431 blocks + 64 MiB cache eviction sweep between rounds), **final ordering/placement** into `pre_rle`, **matched production AVX2 RLE1**, **matched PCLMULQDQ CRC-32**, and **8-byte word fold**.

| `t` | Visits (`M`) | B/Visit | Arm (**IDEALISED BOUND**) | `emit` (ms) | `rle+crc` (ms) | **Total (ms)** | **vs Open Eval (`279.7 ms`)** | Grammar/Edge (MB) | Phrase/Aux (MB) | Total Eval Footprint (MB) | `ns/visit` (emit) |
|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| — | 0 | — | `BOUND_ordered_flat_rle` | 0.00 | 56.23 | **56.23** | **0.20×** | 0.0 | 0.0 | 0.0 | — |
| 0 | 431 | 486 KB | `BOUND_footprint_stream` | 42.81 | 58.08 | **100.79** | **0.36×** | 479.9 | 0.0 | **479.9** | — |
| 1 | 10.86 | 19.32 | `BOUND_footprint_stream` | 29.15 | 58.54 | **87.70** | **0.31×** | 374.9 | 0.0 | 374.9 | — |
| 1 | 10.86 | 19.32 | `BOUND_ordered_phrases` | 93.22 | 47.75 | **140.66** | **0.50×** | 43.4 | **215.8** | 259.3 | 8.59 |
| 1 | 10.86 | 19.32 | `BOUND_fused2load_1lane` | 298.99 | 48.38 | **346.39** | 1.24× | 86.9 | 215.8 | 302.7 | 27.54 |
| 1 | 10.86 | 19.32 | `BOUND_packed4b_1lane` | 212.46 | 48.89 | **260.46** | **0.93×** | 46.0 | 215.8 | 261.8 | 19.57 |
| 1 | 10.86 | 19.32 | `BOUND_packed4b_4lane` | 215.35 | 48.40 | **263.75** | **0.94×** | 46.0 | 215.8 | 261.8 | 19.84 |
| 4 | 17.07 | 12.29 | `BOUND_footprint_stream` | 12.97 | 57.42 | **70.39** | **0.25×** | 161.7 | 0.0 | 161.7 | — |
| 4 | 17.07 | 12.29 | `BOUND_ordered_phrases` | 75.81 | 47.08 | **122.89** | **0.44×** | 68.3 | 78.9 | 147.2 | 4.44 |
| 4 | 17.07 | 12.29 | `BOUND_fused2load_1lane` | 431.95 | 48.26 | **480.00** | 1.72× | 136.5 | 78.9 | 215.5 | 25.31 |
| 4 | 17.07 | 12.29 | `BOUND_packed4b_1lane` | 259.13 | 48.13 | **307.26** | 1.10× | 68.3 | 78.9 | 147.2 | 15.18 |
| 4 | 17.07 | 12.29 | `BOUND_packed4b_4lane` | 211.57 | 47.67 | **259.24** | **0.93×** | 68.3 | 78.9 | 147.2 | 12.40 |
| 8 | 20.40 | 10.28 | `BOUND_footprint_stream` | 9.59 | 56.85 | **66.50** | **0.24×** | 115.4 | 0.0 | 115.4 | — |
| 8 | 20.40 | 10.28 | `BOUND_ordered_phrases` | 78.68 | 47.16 | **126.33** | **0.45×** | 81.6 | 51.9 | 133.5 | 3.86 |
| 8 | 20.40 | 10.28 | `BOUND_fused2load_1lane` | 503.46 | 47.64 | **551.09** | 1.97× | 163.2 | 51.9 | 215.1 | 24.68 |
| 8 | 20.40 | 10.28 | `BOUND_packed4b_1lane` | 297.08 | 47.32 | **344.40** | 1.23× | 81.6 | 51.9 | 133.5 | 14.56 |
| 8 | 20.40 | 10.28 | `BOUND_packed4b_4lane` | 229.92 | 46.55 | **277.20** | **0.99×** | 81.6 | 51.9 | 133.5 | 11.27 |
| 16 | 26.58 | 7.89 | `BOUND_footprint_stream` | 6.55 | 57.50 | **64.04** | **0.23×** | 73.3 | 0.0 | 73.3 | — |
| 16 | 26.58 | 7.89 | `BOUND_ordered_phrases` | 88.27 | 47.53 | **135.80** | **0.49×** | 106.3 | **31.0** | 137.3 | 3.32 |
| 16 | 26.58 | 7.89 | `BOUND_fused2load_1lane` | 671.69 | 49.10 | **720.79** | 2.58× | 212.6 | 31.0 | 243.6 | 25.27 |
| 16 | 26.58 | 7.89 | `BOUND_packed4b_1lane` | 377.74 | 48.29 | **425.40** | 1.52× | 106.3 | 31.0 | 137.3 | 14.21 |
| 16 | 26.58 | 7.89 | `BOUND_packed4b_4lane` | 286.84 | 47.32 | **334.16** | **1.19×** | 106.3 | 31.0 | 137.3 | 10.79 |

*(Note: on `w00` where `BOUND_ref_packed_prepped` fits in RAM, even pre-building `Reader<8>`'s 104 MB / 33 MB tables outside the clock still leaves `117.4 ms` at `t=0` and `169.7 ms` at `t=16` vs Open's `~21–34 ms` eval-only, confirming `Reader<8>`'s emit loop itself is `~5×` too slow even if its prep were free.)*

---

## 3. Complete 2×2 Working Matrix (`Real` vs `Supplied` × `Existing` vs `Direct-Span`, `431` Wikidata blocks)

All working arms pay every step of their own preparation (`Reader<8>` build or `rev_step` / `Report` expansion), emission, ordering/placement, and matched production AVX2 RLE1 + PCLMUL CRC + fold (`wikidata_431_economics.csv`, median of 3 warm rounds, `CLOCK_THREAD_CPUTIME_ID`).

| `t` | Grammar | Class | Working Arm | `setup` | `constr` | `prep` | `emit` | `deliv` | **Total (ms)** | **vs Matched Open** | Grammar Core (MB) | Aux Tables (MB) | Wire Hops (`M`) | Rule Calls (`M`) |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **0** | Supplied | Existing | `S_ref_packed` | — | — | 2927.1 | 1238.1 | 65.6 | **4230.8** | 15.13× eval | 479.9 | 1279.5 | 48.45 | 11.35 |
| **0** | Supplied | Direct | `S_direct_fwd_flat` | — | — | 0.5 | 2433.0 | 61.1 | **2494.6** | 8.92× eval | 479.9 | 0.0 | 257.50 | 47.79 |
| **0** | Supplied | Direct | `S_direct_fwd_lazy16` | — | — | 17.5 | 1926.8 | 57.8 | **2002.4** | 7.16× eval | 479.9 | 90.3 | 89.98 | 44.92 |
| **0** | Real | Existing | `R_ref_packed` | 448.8 | 4118.2 | 2687.3 | 1185.9 | 65.5 | **8505.1** | 13.33× post-MTF | 479.9 | 1279.5 | 48.45 | 11.35 |
| **0** | Real | Direct | `R_direct_fwd_flat` | 449.8 | 4091.1 | 1.1 | 2162.8 | 69.6 | **6775.1** | 10.62× post-MTF | 479.9 | 0.0 | 257.50 | 47.79 |
| **0** | Real | Bridge | `R_ref_packed_scalar_deliv` | 455.3 | 4147.6 | 2653.9 | 1129.7 | **1364.1** | **9750.5** | *(scalar RLE/CRC bridge)* | 479.9 | 1279.5 | 48.45 | 11.35 |
| **1** | Supplied | Existing | `S_ref_packed` | — | — | 1673.5 | 1579.4 | 62.6 | **3315.5** | 11.86× eval | 418.4 | 927.0 | 45.07 | 21.26 |
| **1** | Supplied | Direct | `S_direct_fwd_flat` | — | — | 58.6 | 2324.7 | 59.4 | **2442.7** | 8.73× eval | 418.4 | 86.9 | 248.65 | 49.81 |
| **1** | Supplied | Direct | `S_direct_fwd_lazy16` | — | — | 63.8 | 1769.9 | 56.2 | **1890.0** | 6.76× eval | 418.4 | 160.4 | 70.63 | 45.72 |
| **1** | Supplied | Direct | `S_direct_report_inline16_fused` | — | — | 1420.7 | **141.7** | 54.1 | **1616.5** | 5.78× eval | 418.4 | 261.8 | 156.50 | 31.52 |
| **1** | Real | Existing | `R_ref_packed` | 593.5 | 2958.1 | 1582.2 | 1579.8 | 64.8 | **6778.5** | 10.63× post-MTF | 418.4 | 927.0 | 45.07 | 21.26 |
| **1** | Real | Direct | `R_direct_report_inline16_fused` | 578.7 | 2894.5 | 1246.8 | **144.3** | 63.1 | **4923.8** | 7.72× post-MTF | 418.4 | 261.8 | 156.50 | 31.52 |
| **4** | Supplied | Existing | `S_ref_packed` | — | — | 715.1 | 1501.1 | 56.6 | **2270.0** | 8.12× eval | 230.0 | 497.5 | 43.33 | 26.86 |
| **4** | Supplied | Direct | `S_direct_report_inline16_fused` | — | — | 445.3 | **173.8** | 48.6 | **667.5** | 2.39× eval | 230.0 | 147.2 | 49.69 | 10.21 |
| **4** | Real | Existing | `R_ref_packed` | 629.5 | 1160.6 | 658.0 | 1458.7 | 61.9 | **3969.2** | 6.22× post-MTF | 230.0 | 497.5 | 43.33 | 26.86 |
| **4** | Real | Direct | `R_direct_report_inline16_fused` | 612.6 | 1136.9 | 378.6 | **172.8** | 54.9 | **2355.8** | 3.69× post-MTF | 230.0 | 147.2 | 49.69 | 10.21 |
| **8** | Supplied | Direct | `S_direct_report_inline16_fused` | — | — | 271.7 | **196.2** | 48.0 | **516.3** | 1.85× eval | 197.0 | 133.5 | 28.15 | 5.86 |
| **8** | Real | Direct | `R_direct_report_inline16_fused` | 656.3 | 812.6 | 234.0 | **198.8** | 56.3 | **1955.5** | 3.07× post-MTF | 197.0 | 133.5 | 28.15 | 5.86 |
| **16** | Supplied | Existing | `S_ref_packed` | — | — | 327.4 | 1737.5 | 57.5 | **2122.4** | 7.59× eval | 179.7 | 372.7 | 39.96 | 35.18 |
| **16** | Supplied | Direct | `S_direct_fwd_flat` | — | — | 49.9 | 1920.8 | 60.4 | **2031.1** | 7.26× eval | 179.7 | 212.6 | 231.62 | 48.49 |
| **16** | Supplied | Direct | `S_direct_fwd_lazy16` | — | — | 50.0 | 1250.7 | 54.5 | **1354.6** | 4.84× eval | 179.7 | 227.1 | 49.26 | 41.13 |
| **16** | Supplied | Direct | `S_direct_report_inline16_fused` | — | — | 161.2 | **248.2** | 48.6 | **457.7** | **1.64× eval** | 179.7 | 137.3 | 14.31 | 3.07 |
| **16** | Real | Existing | `R_ref_packed` | 712.9 | 516.7 | 319.8 | 1672.4 | 61.8 | **3282.2** | 5.15× post-MTF | 179.7 | 372.7 | 39.96 | 35.18 |
| **16** | Real | Direct | `R_direct_fwd_flat` | 700.7 | 504.5 | 52.7 | 1840.6 | 58.8 | **3156.1** | 4.95× post-MTF | 179.7 | 212.6 | 231.62 | 48.49 |
| **16** | Real | Direct | `R_direct_report_inline16_fused` | 684.7 | 499.1 | 136.4 | **246.8** | 51.1 | **1619.8** | **2.54× post-MTF** | 179.7 | 137.3 | 14.31 | 3.07 |
| **16** | Real | Bridge | `R_ref_packed_scalar_deliv` | 699.0 | 508.0 | 313.4 | 1546.0 | **1344.0** | **4410.4** | *(scalar RLE/CRC bridge)* | 179.7 | 372.7 | 39.96 | 35.18 |

*(Why is warm 1-lane `emit` inside `S_direct_report_inline16_fused` (`248.2 ms` at `t=16`, `173.8 ms` at `t=4`, `141.7 ms` at `t=1`) faster than cold `BOUND_packed4b_1lane` (`377.7`, `259.1`, `212.5 ms`)? Because `prep` builds `packed[m]` and `inline16` per block immediately before `emit` walks them — leaving each block's `~450–630 KiB` working set L2/L3-warm, just as Open's `construct` warms `edges[m]` before `walk`, whereas `BOUND_*` deliberately streams across all 431 pre-built blocks + a 64 MiB eviction sweep to charge the cold delivery footprint.)*

---

## 4. Operation-Elimination Audit (Eliminated vs Moved vs Deferred vs Shared)

| Transformation | Operation / Pass / Representation Affected | Classification | Measured Effect (431 Wikidata blocks, 1T CPU) |
|---|---|---|---|
| `R_ref_packed_scalar_deliv` -> `R_ref_packed` | Scalar bytewise RLE1 + 1-table CRC -> `mibz2` AVX2 RLE1 + PCLMUL CRC | **Harness correction** (matching Open's SIMD delivery) | `-1,282 to -1,299 ms` (`1,344–1,364 ms -> 61.8–65.5 ms`); exposes true grammar/eval bill |
| `ref_packed` -> `direct_fwd_flat` | `Reader<8>` tables (`373–1,280 MB`) + `reverse(s)` (`210 MB`) eliminated | **MOVED** (not eliminated) into scalar grammar traversal | Prep drops `2,927 -> 0.5 ms` (`t=0`) / `327 -> 50 ms` (`t=16`), but wire hops explode `48.4M -> 257.5M` (`t=0`) / `40.0M -> 231.6M` (`t=16`); total `S` stays `2,495 ms` (`t=0`) / `2,031 ms` (`t=16`) |
| `direct_fwd_flat` -> `report_inline16` | Repeated per-visit grammar expansion of identical external `Report`s | **SHARED** across visits at `t=16`; **MOVED** to prep+footprint at `t=1` | At `t=16`: hops `-93.8%` (`231.6M -> 14.3M`), `emit` `-87%`. At `t=1`: expands `3.74M` Reports into **`215.8 MB` unshared spelling** (`1,421 ms` prep), blowing L2/L3 |
| `report_inline16_slab` (`1229a0eb`) -> `report_inline16_fused` / `BOUND_packed4b` | Redundant `rev_terminal[y]` indirection (`106.3 MB`) + 8 B -> 4 B edge packing | **ELIMINATED** (1 dependent load/visit + 50% edge traffic removed) | `t=16` cold 1-lane emit drops `~814 ms` (3-load 8B in `1229a0eb`) -> `671.7 ms` (2-load 8B) -> **`377.7 ms`** (2-load 4B, `-53.6%`), warm 1-lane **`248.2 ms`** |
| `BOUND_packed4b_1lane` -> `BOUND_packed4b_4lane` | Single-lane serial dependency latency on `ed[x]` | **HIDDEN (latency overlap)**, not eliminated | `t=16`: `377.7 -> 286.8 ms` (`-24.1%`); `t=4`: `259.1 -> 211.6 ms` (`-18.4%`); **`t=1`: `212.5 -> 215.4 ms` (0% gain — phrase-store bandwidth/L3 bound!)** |
| `BOUND_packed4b_4lane` -> `BOUND_ordered_phrases` | `17.1–26.6M` dependent pointer-chasing port loads `ed[x]` | **ELIMINATED** (replaced by sequential `u32` ID stream) | `t=16`: `286.8 -> 88.3 ms` (`-69.2%`); `t=4`: `211.6 -> 75.8 ms` (`-64.2%`); total eval **`122.9–135.8 ms`** (`0.44–0.49×` Open eval-only) |
| `BOUND_ordered_phrases` -> `BOUND_ordered_flat_rle` | Phrase-ID stream (`68–106 MB`) + phrase-table gathers (`31–79 MB`) + `pre_rle` write | **ELIMINATED** | `75.8–88.3 ms -> 0 ms`; hits **`56.2–57.5 ms`** AVX2 RLE1 + PCLMUL CRC floor (`0.20×` Open eval-only) |

---

## 5. Measured Break-Even Targets for the Synthesis Lane

All targets below are measured on the same 431-block Wikidata corpus (`209.70 MB` decoded, `233` large blocks, 1T thread CPU) against matched 1T `OpenCells` (**`637.9 ms` post-MTF** = `319.8 ms` construct + `222.8 ms` walk + `56.9 ms` RLE1/CRC + ~`38.4 ms` misc; **`279.7 ms` eval-only**):

1. **Target for any `t = 16`-like dependent-walk representation:** Evaluation cannot beat Open (`~280 ms` warm / `~313–334 ms` cold) because the visit count (`26.58M`) and 4-byte edge footprint (`106.3 MB`) are identical. Any net win at `t = 16` must come **entirely from beating Open's `319.8 ms` construction** (`1.52 ns/decoded byte`; two-stack `t = 16` is currently `1,320.2 ms` = `4.13×` Open construct).
2. **Target for deeper-contraction dependent-walk representations (`t = 4` or `t = 1`, e.g., paired with shared spelling):**
   - **Evaluation ceiling (warm):** `~222 ms` (`t = 4`, `-57 ms` vs Open) or `~196 ms` (`t = 1`, `-84 ms` vs Open — and potentially `~160–180 ms` with 4-lane MLP **only if** shared spelling shrinks `t = 1`'s `215.8 MB` phrase store below `~30–50 MB`!).
   - **Break-even construction+prep budget** to match Open post-MTF (`637.9 ms`): **`<= 415 ms`** at `t = 4` (`1.98 ns/byte`; currently `2,128 ms`, **`5.1×` over budget**) or **`<= 442 ms`** at `t = 1` (`2.11 ns/byte`; currently `4,720 ms`, **`10.7×` over budget**).
   - **Shared-spelling footprint requirement at `t = 1`:** Must compress the `215.8 MB` (`926 KiB/large block`) expanded Report spelling by **`>= 4–7×`** (`<= 30–50 MB` = `130–215 KiB/large block`) WITHOUT forcing per-byte rule-tree re-traversal (`248.7M` hops).
3. **Target for walk-eliminating / ordered-span representations (e.g., whole-span reverse emission / direct-order emission):**
   - **Evaluation ceiling:** **`122.9–135.8 ms`** (`0.59–0.65 ns/byte`, `0.44–0.49×` Open eval-only) if emitting via phrase gathers, or **`56.2 ms`** (`0.27 ns/byte`) if emitting flat spans directly into RLE1+CRC.
   - **Break-even construction+ordering budget** to match Open post-MTF (`637.9 ms`): **`<= 502 ms`** (`2.39 ns/byte`); to achieve a **`2×` post-MTF speedup (`<= 319 ms`)**: **`<= 183–196 ms`** (`0.87–0.93 ns/byte`, i.e., `~0.6×` Open's own construction!).
   - **Delivery footprint budget:** Streaming `480 MB` (`t = 0` `Book`) already burns `42.8 ms` (`0.20 ns/byte`) before a single computation; any compact representation aiming near the `100–135 ms` evaluation band should keep its total delivery footprint **`<= ~100–150 MB`** (`<= 0.5–0.7 B/decoded byte`, `<= 430–640 KiB/large block`).

---

## 6. Physical i9 Research Gate

- **Decision: NO i9 run queued from this investigation.** Every working two-stack arm trails matched Open post-MTF by `2.54×–10.6×` on the same host, and supplied `t = 16` sits at `1.19–1.64×` Open eval-only. No VM-to-i9 cache reversal can overturn that gap.
- **Discriminating i9 question for a future joint representation:** On the physical i9-10900K (256 KiB private L2, 20 MiB shared L3 across 8–9 active decoders, where `pool-thread-counters` put `+92.6 core-ms` on Open's `~456 KiB/block` edge-table L3 demand misses), **does a `t = 1` representation whose `46.0 MB` 4-byte edge table (`197 KiB/large block`) fits inside private L2 — once shared spelling compresses its `215.8 MB` phrase store to `<= ~60 KiB/block` — break Open's concurrency contention slope (`+29.7 core-ms/active decoder`)?** That question earns a normal reviewed i9 recipe only when a shared-spelling representation meets the `<= ~60 KiB/block` phrase-store precondition.

---

## 7. Reproduction

See [`reproduce.sh`](reproduce.sh). Summary:

```sh
# 1. Build production-matched AVX2 RLE1 + PCLMUL CRC staticlib and Open stage bench
cargo build --release --manifest-path research/composition-probes/two-stack-writer-economics/open_bench/Cargo.toml \
  --target-dir "$SCRATCH/open_bench_target"

# 2. Compile economics.cpp linked against libmibz2_rle_crc.a
g++ -std=c++20 -O3 -Wall -Wextra -Wno-unused-parameter \
  research/composition-probes/two-stack-writer-economics/economics.cpp \
  "$SCRATCH/open_bench_target/release/libmibz2_rle_crc.a" \
  -lpthread -ldl -lm -o "$SCRATCH/economics"

# 3. Run matched Open + 2x2 writer economics on w00 (5 rounds) and 431-block wikidata (3 rounds)
"$SCRATCH/open_bench_target/release/open_stage_bench" "$W00_BZ2" "$W00_PLAIN" 5
"$SCRATCH/open_bench_target/release/open_stage_bench" "$WIKI_BZ2" "$WIKI_PLAIN" 5
"$SCRATCH/economics" "$W00_OBS" "$W00_PLAIN" 5 "0,1,4,8,16" 1
"$SCRATCH/economics" "$WIKI_OBS" "$WIKI_PLAIN" 3 "0,1,4,8,16" 0
```
