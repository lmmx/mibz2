# Output-Hosted Links & the 2 MiB L3 Cliff (`0.5.38` Wikidata x4)

Claim: `decoder-composition--output-hosted-links-cliff`  
Branch: `research/output-hosted-links-cliff` (base `origin/master` `8e2cd550`)  
Draws on:
- `396adb69` (`research/composition-probes/fresh-output-pay-once/`)
- `e1a43808` (`research/explorations/compressed-front-end/`)
- `b95d013c` (`research/uc-intermediate/`)
- `14d8ed5d` (`research/composition-probes/whole-call-pricing-0538/`)
- Controls: PR `#4109` (`A2`, `dc6f1141`), PR `#4111` (`b2v9` + `LB64`, `00710292`), PR `#4105` (`H81` + `LB64`, `b12a6570`), PR `#4100` (`S_sparse`, `df265e07`).

> **Scope & evidence boundary:** No `src/` change on `master`, no production merge, no heavy CI, no i9 dispatch, no held huge-page reopening, no release-policy change. Every cache measurement below is deterministic Valgrind Cachegrind `3.22.0` on exact `wikidata.bz2` (`82f65ace...9915`, 431 blocks, 209,700,196 B, FNV-1a `7e03818a3b10adaa`), `wikidata-x4.bz2` (`0b820d14...c08e`, 1,724 blocks, 838,800,784 B, FNV-1a `f55c7b77f4962d85`), and held-out distinct `h06.bz2` (`0b33ed22...7ee69`, 142 blocks, 122,400,000 B, FNV-1a `b979f4c3cf71e48b`) via `placed::contiguous::decode_whole(data, 1, 1)` (all `direct=false`, zero fallback). Cloud wall timings are never cited as i9 evidence.

---

## 1. Executive Verdict

**Hosting Open's `self.edges` (`455 KiB` median on `b2v9`) inside the block's own fresh `dst` output buffer is the first non-held, same-contract stage-interface change measured to break the 2 MiB 10-worker L3 cliff on `0.5.38`:**

- **`host-a2-b2v9` vs `a2-b2v9` (`wikidata.bz2`, `2 MiB` 16-way L3):** cuts **`-2,062,950` `LLd` misses (`-528.1 MB` x4; `-579.9 MB` x4 vs `stock`)**, collapsing the `2 MiB -> 16 MiB` L3 write-miss cliff by **57.1%** (`3,456,708 -> 1,484,005` wr).
- **Held-out distinct `h06.bz2` (`2 MiB` 16-way L3):** cuts **`-2,103,067` `LLd` misses (`-134.6 MB` on `122.4 MB` = `-1.10 B/B`, `-18.8%` of all L3 misses)** over `a2-b2v9` (vs `-1.9 MB` for `a2-b2v9` alone!).
- **Non-additive surprise — `LB64` breaks the hosting synergy:** without hosting, `a2-lb64` adds `+124.6k` `LLd` (`+31.9 MB` x4) over `a2-b2v9` at `2 MiB`; **with** hosting, `host-a2-lb64` adds **`+234.6k` `LLd` (`+60.1 MB` x4)** on Wikidata and **`+65.3k` (`+4.2 MB`)** on `h06` (double!), because `LB64`'s `sq_packed`/`sq_heads` tables evict the warm hosted `dst` lines before `settled::group::page` finishes writing them.
- **No non-held composition reaches `83.88 ms` (`10 GB/s`) alone:** `host-a2-b2v9` pulls the `E2@3.45` DDR4 bandwidth cap from `119.8 ms` down to **`99.7 ms`** (`73.6 ms` at `2.70 GB`) and lowers the ceiling wall forecast to **`118.38 ms [114.51, 120.87]`** (or **`112.44 ms [108.57, 114.93]`** with unbuilt `A1_late_labels`), leaving **`28.6–34.5 ms`** that must come from front-end/inverse-BWT/fresh-output cost reductions.

---

## 2. Five Cross-Model Contradictions Resolved (`audit_models.py`, `results/audit.json`)

| ID | Contradiction | Root cause & proof | Resolution / impact |
|---|---|---|---|
| **C1** | `whole-call-pricing-0538` charged `LB64` with `+481k DLmr` x1 (`+123 MB` x4 DRAM reads) from PR `#4105`/`#4111` | PR `#4111/lab/count.sh` ran Callgrind with **`--LL=262144,8,64` (256 KiB per-core L2)**, NOT `2 MiB` L3 | Measured directly across 3 scales (`lb64 - b2v9`): **`256K` `+291.9k`** (`+382.8k rd, -90.9k wr`), **`2M` `+138.5k`** (`+51.1k rd, +87.4k wr` = **`+35.5 MB` x4**), **`16M` `-332.9k`** (`-85.2 MB` x4). A **`471.4k`-line (`120.7 MB` x4) cliff sign reversal**. |
| **C2** | `fresh-output-pay-once` R4 predicted `10w - 8w = +0.25 GB` reads; archived `0.5.35` `first-touch` showed `insitu-10 - insitu-8 = -0.388 GB` | `src/parallel.rs:3974` (`whole_output_workers`) requires `threads >= t.phys` (`10` on i9-10900K) | `decode_parallel(8)` fell back to `StreamDecoder`, not `placed::contiguous`. `insitu-8` vs `insitu-10` compares two different architectures. `#4104`'s 8T cell must verify its executed route (`decode_whole(8, 8)` vs `decode_parallel(8)`). |
| **C3** | `pool-1.txt` priced `links-hosted` at `~0.9 ms` (`17 cyc/line`), while `twm-LEDGER.md` reports DDR4 bus at `75%` of `33.9 GB/s` | `pool-1.txt` saves `0.331 GB` (`links-hosted`) to `0.429 GB` (`links-hosted-early`) = **`13.0–16.8 ms`** at `25.45 GB/s`, ignored by uncontended `17 cyc/line` | Directly measured on compiled Rust: `host-a2-b2v9` eliminates **`-528.1 MB` x4** of `2 MiB` L3 misses over `a2-b2v9` (`-57.1%` cliff) and **`-1.10 B/B`** on `h06`. |
| **C4** | PR `#4111` uses `60%` conversion of `U_ratio` to `api_s`; `#3940` measured `0.0978–0.1008 ms/core-ms` (`~100%`) | `PR #4111` `plan+finish` `U` is `722.7 core-ms` = **`57.5%`** of `1,257.7 api core-ms`; `CFE` cycles = `634.1 core-ms` (`50.4%`) | Both are consistent once denominator (`plan+finish` vs full-call `core-ms`) is explicit. `uc-intermediate` `x1 = 308.41 ms` implies `0.4078` to `125.77 ms` (vs `0.385`). |
| **C5** | `links-hosted` assumes `edges` fits in `dst` on Open blocks | `uc-intermediate` census over `base-x1-all.tsv` (233 blocks) and `base-distinct-all.tsv` (119 blocks) | `4*m <= n` holds on **`231/233` (99.1%)** x1 (max over `25.8 KiB`), **`104/119` (87.4%)** distinct (max over `62.5 KiB`). `4*m + tape <= n` drops from `83.3%` (x1) to **`1.7%`** (distinct). Safe fallback to `self.edges` is mandatory. |

Also note **A2's hidden write-allocate shift** uncovered in `analyze_cg.py`:
- `A2` (`#4109`) removes `-498.0k` `DLmw` (`-127.5 MB` x4) and `-50.3M` `Ir` from `__memset_avx2_unaligned_erms`, **but** `run_out_u16_const_bits::<17,12>+<18,12>` absorbs **`+288.0k` `DLmw` (`+73.7 MB` x4)** because `memset` no longer pre-warms `self.tape`. Net `A2` at `2 MiB` is **`-280.6k` `DL` (`-71.8 MB` x4)** — matching `uc-intermediate`'s `-69 MB` estimate rather than `-134 MB`.

---

## 3. Complete 8-Arm Cachegrind Matrix (`wikidata.bz2`, exact `I1=32K/8, D1=32K/8`)

From `analyze_cg.py` (`results/cachegrind_matrix.json`). `d2M_MBx4 = dDL_2M * 256 B / 1e6` (conservative 1× write-allocate; inclusive L3 eviction writebacks add up to 1.5–2× on dirty lines):

| Arm | `Ir (2M)` | `D1 (2M)` | `2M LLd rd` | `2M LLd wr` | `16M LLd rd` | `16M LLd wr` | `Cliff (2M-16M) wr` | `Δ2M MB (x4)` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `stock` (`master`) | 3,290,660,898 | 56,513,025 | 3,744,333 | 10,886,342 | 3,681,191 | 7,274,852 | 3,611,490 | +0.0 |
| `a2` (`#4109`) | 3,239,689,770 | 55,746,014 | 3,743,098 | 10,606,982 | 3,681,602 | 7,218,104 | 3,388,878 | **-71.8** |
| `b2v9` (`#4111`) | 3,224,361,127 | 56,191,528 | 3,742,879 | 10,954,599 | 3,681,634 | 7,280,819 | 3,673,780 | +17.1 |
| `lb64` (`#4111`) | 3,162,821,581 | 55,582,411 | 3,793,984 | 11,042,043 | 3,687,569 | 6,941,959 | 4,100,084 | +52.6 |
| `a2-b2v9` | 3,174,017,918 | 55,374,966 | 3,733,562 | 10,694,921 | 3,681,641 | 7,238,213 | 3,456,708 | **-51.8** |
| `a2-lb64` | 3,112,481,960 | 54,868,453 | 3,789,434 | 10,763,605 | 3,687,638 | 6,888,566 | 3,875,039 | -19.9 |
| **`host-a2-b2v9`** | 3,173,696,321 | 55,335,577 | **3,704,556** | **8,660,977** | 3,681,236 | 7,176,972 | **1,484,005** | **`-579.9`** |
| **`host-a2-lb64`** | 3,112,163,405 | 54,831,260 | 3,749,905 | 8,850,217 | 3,687,691 | 7,008,675 | 1,841,542 | **`-519.8`** |

**Three-scale C1 proof (`lb64 - b2v9`):**
- `256 KiB` L2 (`PR #4111` geometry): `dDLmr = +382,772`, `dDLmw = -90,858`, net **`+291,914` (`+74.7 MB` x4)**
- `2 MiB` L3 (`10W` share): `dDLmr = +51,105`, `dDLmw = +87,444`, net **`+138,549` (`+35.5 MB` x4)**
- `16 MiB` L3 (roomy): `dDLmr = +5,935`, `dDLmw = -338,860`, net **`-332,925` (`-85.2 MB` x4)**

**Held-out distinct `h06.bz2` (`2 MiB` L3, 142 blocks, `122.4 MB`, `results/h06_matrix.json`):**

| Arm | `Ir` | `DLmr` | `DLmw` | `dDL vs stock` | `ΔMB (h06)` | `ΔB/B` |
|---|---:|---:|---:|---:|---:|---:|
| `stock` | 2,689,189,865 | 2,490,951 | 8,702,667 | +0 | +0.0 | +0.000 |
| `a2-b2v9` | 2,645,112,727 | 2,495,135 | 8,668,283 | -30,200 | -1.9 | -0.016 |
| `a2-lb64` | 2,646,619,494 | 2,508,670 | 8,688,293 | +3,345 | +0.2 | +0.002 |
| **`host-a2-b2v9`** | 2,644,786,103 | **2,401,043** | **6,659,308** | **-2,133,267** | **`-136.5`** | **`-1.115`** |
| **`host-a2-lb64`** | 2,648,311,577 | 2,410,695 | 6,714,935 | -2,067,988 | -132.4 | -1.081 |

**Where `host-a2-b2v9`'s `-2,062,950` `LLd` saving over `a2-b2v9` (`wikidata.bz2`) comes from:**
- `dst`/`edges` merge: `spell_inline_long_avx2` `-1,654.3k` (`97.5%` of hosted `455 KiB` hits warm in L3!), offset by only `+474.7k` moving into `domain_nodes` (`+263.9k`) + `wire_fwd_edges_plain_avx2` (`+82.4k`) + `merge_gaps` (`+78.0k`) + `wire_fwd_slow` (`+50.3k`) -> net **`-1,179.6k` (`-302.0 MB` x4)** on `edges + dst` alone.
- Secondary cliff collapse (because `self.edges` no longer evicts the worker's `2 MiB` slice!): `ranks::front` (`OutQ16`) **`-379.8k`**, `__memcpy_avx_unaligned_erms` **`-218.2k`**, `put_cold_bm8` **`-86.3k`**, `induced` **`-27.9k`**.

---

## 4. Whole-Call Pricing & Quantitative Pareto Frontier (`price_cliff.py`, `results/pareto_cliff.json`)

Blind calibration against archived i9 experiments (using `conv = 0.099 ms/core-ms` from `#3940`): **11/11 train** and **4/5 held-out** sign/class exact (the 1 miss is `prefault_block_mmap_lock`: `-1.27 ms` predicted vs `+5.00 ms` observed due to unmodeled `mmap_lock` tail serialization).

| Candidate | `api_ms` | `[lo, hi]` | GB/s | `ΔDL 2M (k)` | `ΔDRAM (GB, 1×)` | `E2@2.70` | `E2@3.45` | `h06%` | B5? |
|---|---:|---|---:|---:|---:|---:|---:|---:|---|
| `0.5.38 (stock)` | 125.77 | — | 6.67 | +0.0 | +0.000 | 93.7 | 119.8 | +0.00 | n |
| `#4109 A2` (note: ERMS `memset` est. 0.9–1.3 ms) | 124.00 | [123.30, 124.52] | 6.76 | -280.6 | -0.072 | 91.2 | 117.3 | +0.00 | n |
| `#4100 S_sparse` | 124.54 | [124.25, 124.84] | 6.74 | +35.0 | +0.009 | 94.0 | 120.1 | -1.32 | n |
| `#4105 H81` | 122.26 | [121.18, 123.13] | 6.86 | -254.9 | -0.065 | 91.4 | 117.6 | -2.19 | n |
| `#4111 b2v9` | 121.81 | [120.86, 122.73] | 6.89 | +66.8 | +0.017 | 94.3 | 120.4 | -2.42 | n |
| `#4111 b2v9+LB64` | 120.34 | [118.94, 121.77] | 6.97 | +205.4 | +0.053 | 95.5 | 121.7 | -1.86 | Y |
| `A2 + b2v9` (100% safe) | 120.06 | [118.54, 121.38] | 6.99 | -202.2 | -0.052 | 91.9 | 118.0 | -2.42 | n |
| `A2 + b2v9 + LB64` | 118.59 | [116.86, 120.18] | 7.07 | -77.6 | -0.020 | 93.0 | 119.1 | -1.86 | Y |
| **`host-a2-b2v9` (1w/early-len ceiling)** | **118.38** | **[114.51, 120.87]** | **7.09** | **-2,265.1** | **`-0.580`** | **73.6** | **99.7** | **-2.42** | Y |
| `host-a2-b2v9` (50% 10w disc., +10 core-ms) | 119.21 | [116.51, 121.12] | 7.04 | -1,233.7 | -0.316 | 82.7 | 108.9 | -2.42 | Y |
| **`host-a2-lb64` (1w/early-len ceiling)** | **117.01** | **[113.06, 119.71]** | **7.17** | -2,030.6 | -0.520 | 75.7 | 101.8 | -1.86 | Y |
| `host-a2-b2v9 + A1` (CFE draft) | 112.44 | [108.57, 114.93] | 7.46 | -2,265.1 | -0.580 | 73.6 | 99.7 | -2.42 | Y |
| *CF: + 2 MiB pages (OWNER-HELD)* | *102.04* | *[98.18, 104.53]* | *8.22* | *-2,265.1* | *-0.580* | *73.6* | *99.7* | *-2.42* | *Y* |
| *CF: + reuse API (contract change)* | *90.84* | *[86.97, 93.33]* | *9.23* | *-2,265.1* | *-0.580* | *73.6* | *99.7* | *-2.42* | *Y* |

*(Note: `E2` uses `85%` of `33.9 GB/s` = `28.815 GB/s`. Also, `cpi_ir = 0.35` slightly over-prices `A2`'s vectorized `memset` instruction drop; `#4109`'s own range is `0.9–1.3 ms`. Non-hosted `A2 + b2v9` remains the top **zero-new-`unsafe`** control.)*

---

## 5. Multi-Worker Feasibility Gap & Preregistered Forecasts

Our `host-a2-b2v9` prototype (`patches/host-edges-on-a2-b2v9.patch`) ran **exact** in `decode_whole(1, 1)` where `next == front`, so `&mut st.tail` is immediately the block's own fresh `dst` slice. In a **10-worker pool (`decode_parallel(10)`)**, `st.tail` offsets are unknown until blocks `0..i-1` publish `Plan.len`.

**Therefore, capturing this `-528 MB` x4 (`-1.10 B/B` distinct) cliff collapse on 10 workers requires a concrete stage-interface change — specifically:**
1. Computing `edited_length` **before** `wire` (or bounding/staging `dst` reservation without holes), **or**
2. Moving `wire + chase` into `Finish` (post-`Plan.len`) — trading a `~211 KiB` `OutQ16` handoff (still less than `edges` `455 KiB` + `tape` `248 KiB`!) so `edges` writes straight into the block's final `dst` pages on all 10 workers with zero `self.edges` buffer, plus B5 review of the single `align_to_mut::<u32>()` conversion in `src/open.rs`.

**Preregistered forecasts & reopen triggers:**
- **`#4104` (`A2` i9 IMC):** `A2 - base` will save **`-60` to `-110 MB`** total DRAM traffic (NOT `-134 MB`, because `run_out_u16_const_bits` absorbs `+74 MB` write-allocate misses), and `wall` `0.988–0.993`. Verify whether `#4104`'s 8T cell actually enters `placed::contiguous` (**C2**).
- **`#4111` (`b2v9` vs `LB64` on i9):** `b2v9` wins cleanly over `stock` (`~121.8 ms`); `LB64` faces a real **`+35.5 MB` x4 `2 MiB` L3 spill** over `b2v9` (NOT `+126 MB` of DRAM reads as misread from `256 KiB` L2). Reopen `LB64` on top of `host-a2-b2v9` **only if** `sq_packed`/`sq_heads` shrink enough to stop evicting hosted `dst` lines (`h06 <= 1.005`).
- **Remaining gap to `83.88 ms`:** Even `host-a2-b2v9 + A1` leaves **`28.6 ms`** (`112.44 -> 83.88 ms`). Reaching `83.88 ms` requires **both** a working-set/DRAM break (`host-a2-b2v9` moves `E2@3.45` to `99.7 ms`!) **and** large cuts in fresh-output faults (`~23.4 ms`, owner-held `2 MiB` or reuse API), compressed front-end (`A1` + multi-stream Huffman `E`), or inverse-BWT representation (`uc-intermediate`).

---

## 6. Reproduce

- `harness/src/bin/build_wiki.rs`: builds exact `wikidata.bz2` and `wikidata-x4.bz2` from `origin/bench-data` windows (no `lbzip2`).
- `harness/src/bin/bench_cg.rs`: runs `placed::contiguous::decode_whole(data, 1, 1)` for deterministic Cachegrind profiling and digest verification.
- `audit_models.py`: reproduces `results/audit.json` (C1–C5).
- `analyze_cg.py`: reproduces `results/cachegrind_matrix.json` and function-level `2 MiB` diffs.
- `price_cliff.py`: reproduces `results/pareto_cliff.json`.
- `patches/`: `a2-on-b2v9.patch`, `host-edges-on-a2-b2v9.patch`, `host-edges-on-a2-lb64.patch`.

**Malformed & boundary parity:** 10/10 cases (`empty`, `bad_hdr`, `trunc_hdr`, `trunc_1k`, `trunc_half`, `trunc_minus1`, `flip_crc`, `flip_mid`, `empty_bz2`, `garbage_tail`) × 7 binaries (`stock`, `a2`, `b2v9`, `a2-b2v9`, `a2-lb64`, `host-a2-b2v9`, `host-a2-lb64`) = **70/70 identical outcomes**.
