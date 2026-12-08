# Constructor Receipt: L2-Resident SoA Endpoint Induction & Open-Precontracted 4-Lane First-Return Construction for `top_3gram_flat_c32_1lane` (`v5a`–`v5e`)

- **Date:** 2026-12-02
- **Investigation:** `permutation-constructor-golf--top3gram-l2-hybrid-induction` (programme `permutation-constructor-golf`, mechanisms `soa-l2-endpoint-induction` and `open-precontracted-first-return`)
- **Target product:** Exact `top_3gram_flat_c32_1lane` (`FlatSpanMap`: `4 B/anchor` packed `edges`, `8 B/word` packed `(len, start)` `spans`, 32-byte zero-padded `spelling`, verbatim `consume_flat_c32_1lane` consumer, gated to `Open`-regime blocks with `m * 200 >= n`). Prior online records: `v2_back_trie_mlp4` ([PR #2132](2026-12-01-top3gram-flat-c32-online-baseline.md)) and `v4d_endpoint_direct7` ([`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md)).
- **Kind:** `online` (unpriced constructor receipt; **not** a price-linked `frontier/atlas/catalog.json` row — `permutation-atlas-valuation` owns catalogue import and matched pricing).
- **Pre-data frozen registration:** commit `2aca52e7a8d3e699c51ff60641eda1a86e8f3a2c`, [`registration.md`](../../../research/permutation-constructor-probes/top3gram-l2-hybrid-induction/registration.md) (SHA-256 `6c5299412eec35493dc098592fbcba3eedd832c202f32c9c59ed28c6671cfad9`).
- **Frozen Stage 2 implementation:** commit `f6da5c2c6bb8526b6fb5698d425bb4ad9bfb6374` (root baseline `bedd226927d226f72a11e72ee682587fc01ef352`), [`research/permutation-constructor-probes/top3gram-l2-hybrid-induction/`](../../../research/permutation-constructor-probes/top3gram-l2-hybrid-induction/) (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings` 0 warnings/errors, `cargo test --release` 4/4 passed; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`).
  - Baseline x86-64 binary SHA-256: `5263d6fafdec56b16d09a0ad3c32634c08e67f8918640cf6dce06fc4845a5b1a`
  - JCC-32B binary SHA-256: `d0a2fd3f7c46e029607b6ce0b6646fdd0fe21eeeb7c1ca8e1914f2e20e31907a`
  - Native (`-C target-cpu=native`) binary SHA-256: `5544cdcebb018a8c716cf19d250f0347346e622819a0e56f42cc3fa531dd30d5`
- **Raw evidence & SHA-256 manifest:** `research/permutation-constructor-probes/top3gram-l2-hybrid-induction/data/` (`MANIFEST.sha256`, 25 files verified 0 mismatches; `environment.txt`, `binaries.sha256`, `exact_{base,jcc32,native}.txt`, `dev_stage1_*`, `census_heldout_base.txt`, `heldout_{base,jcc32,native}.{tsv,txt}`, `guards_{base,jcc32,native}.{tsv,txt}`).

## 1. Strict Disposition Summary (Evaluated Against Frozen Pre-Data Rules)

- **Rule 0 (Exactness & Safety): PASS (100% across all 3 frozen binaries, 18,462/18,462 checks, 0 failures).**
  - On every frozen binary (`base`, `jcc32`, `native`): `3/3` invalid-input rejections per mechanism, `5,039/5,039` exhaustive permutations ($n = 1..=6$), `642/642` binary BWT strings ($n = 1..=6$), `15/15` synthetic/multicycle/spiral/edge-case blocks (including `wide_nodes_70k` with $> 65{,}535$ maximal runs exercising Wide SoA), `24/24` guard blocks, and `431/431` canonical `wikidata.bz2` blocks (`82f65ace...`, `233` Open-admitted + `198` forced non-admitted) with 100% per-anchor `(next_anchor, word_slice)` parity against `v4d_endpoint_direct7`, identical `enforce_guard = true` decline decisions, and byte-identical `consume_flat_c32_1lane` replay vs `mibz2::bwt::walk`.
- **Rule A (Strict `<= 0.80x v4d` + zero repeat overlap across all `VALID` cells + `pk_KiB <= 1.05x v4d`): PARTIAL / STRICT FAIL (`3/6 <= 0.80x`), NEW ONLINE CONSTRUCTOR RECORD (`6/6 VALID`, `6/6 ZERO REPEAT OVERLAP`, `-17.0%..-25.9%` faster `C`, `3.29x` lower scratch, `4.99x` lower max cap).**
  - All `6/6` held-out confirmation cells (`{base, jcc32, native} x {WARM, EVICT64}`) are **`VALID`** (`ctrl_open_fwd_4lane` thread-CPU `max/min = 1.0513–1.1297 <= 1.25` despite shared-VM `loadavg 8.0–8.9`).
  - **`v5c_open_pre_l24`** (Mechanism 2 finalist) beats `v4d_endpoint_direct7` in **6/6 VALID cells with zero repeat overlap** (`36.95–132.13 ms` disjoint gaps!) by **`-17.0%` to `-25.9%`** (`0.7413–0.8302x v4d`; **`0.6013–0.6442x v2`**, `-35.6%` to `-39.9%` vs `v2`), passing the `<= 0.80x` bar in `3/6` cells (`jcc32 WARM 0.7413x`, `jcc32 EVICT64 0.7594x`, `base WARM 0.7901x`) and missing strictly in `base EVICT64` (`0.8056x`), `native EVICT64` (`0.8234x`), and `native WARM` (`0.8302x`) due to Haswell-EP's unaligned branch-alignment shift on `native` (`+64 ms` vs `jcc32`).
  - **Massive memory win:** `v5c_open_pre_l24` slashes length-based peak scratch **`3.29x`** (`2,439.7 -> 742.3 KiB/blk` avg; `6,707.7 -> 1,162.2 KiB` max len) and cuts max allocated capacity **`4.99x`** (`10,570.0 -> 2,116.7 KiB`) while producing the exact `36.83 MB` persistent representation (`422,683` words, `2,832,044` visits, `U_1/n = 16.97%`).
  - **`v5a_soa_l2_direct7`** (Mechanism 1 finalist) beats `v4d` in `6/6` cells by `-2.2%..-7.0%` (`0.9299–0.9781x v4d`, `0/6` zero overlap, `pk_KiB = 2,330.6`), failing Rule A (`> 0.80x`) and establishing that pure global endpoint induction is bound by its `12.00M` linked-list steps and `4.47M` rule writes rather than AoS struct padding alone.
- **Rule B (Paid End-to-End Break-Even `<= 0.95x ctrl_open_fwd_4lane`): FAIL (`0/6` VALID cells) + SCOPED STRUCTURAL OBSTRUCTION.**
  - `v5c_open_pre_l24` slashes `C+E / ctrl_open_fwd_4lane` from `2.88–3.04x` (`v2`) and `2.24–2.41x` (`v4d`) down to **`1.7416–1.8900x`** (`489.03–573.60 ms` vs `270.05–311.19 ms`), closing ~40% of the remaining gap while preserving the `4.2–5.9x` faster consumer walk (`19.91–35.75 ms` vs `114.01–143.16 ms`).
  - Structural lower bound exposed: because Stage A runs `OpenCore` thick-strip contraction (`C_A >= C_open`) and Stage B visits every retained row in `[0, m1)` to assemble and intern anchor words (`C_B >= E_open`), a two-stage `OpenCore` + full-row chase constructor cannot drop below `C_open + E_open` (`~1.5–1.7x ctrl4`) without either avoiding Stage A `edges` materialisation or contracting in band space without per-step row-chase overhead.
- **Rule C (Guards):**
  - `guard_runs` (`8 x 200k`): `8/8` declined (`0` Phase-2 work, `0%` transcript blowup) on all 3 builds. Sub-12 ms CPU timing hits Linux's `4 ms` `schedstat` tick quantum (`VOID` on `base`/`native`; `VALID` on `jcc32` where `ctrl4` quantized to `8.00 ms` vs `v5c 11.97 ms`, a single `4 ms` tick).
  - `guard_random` (`8 x 100k`, forced Open): `8/8` declined (`0` Phase-2 work, `0%` transcript blowup) on all 3 builds; `VALID` on `base` (`1.2004x` vs `v4d 1.2014x`) and `native` (`1.1824x <= 1.20x` PASS); `VOID` on `jcc32` (`1.6712`).
  - `guard_text` (`8 x 40k`, synthetic JSON-like BWT): `0/8` declined (prior `U_1/n = 80.99%` guard failure preserved honestly; `VOID` on `schedstat` because `ctrl4 < 4 ms` quantizes to `0.00 ms`), while `v5c_open_pre_l24` cuts Stage-2/prop wall time **`12.8x–18.8x`** (`15.3–22.5 -> 1.1–1.2 ms`) and peak scratch **`2.67x`** (`324.0 -> 121.3 KiB`).

## 2. Stage 1 Dev-Screen Progression (`wikidata[0..117]`, `117` Train Blocks, `105.30 MB`)

All four variants were developed and evaluated strictly on train `wikidata[0..117]` before freezing commit `f6da5c2c` (`dev_stage1_base.tsv`, `dev_stage1_v5d_base.tsv`, `dev_stage1_v5e_base.tsv`, all `VALID`, `ctrl4_cpu_spread = 1.0343–1.1026`):

1. **`v5a_soa_l2_direct7` (Mechanism 1 — L2-resident 4-array SoA):** Replaces `v4d`'s `24 B` AoS `NarrowNode` (`1.56 MiB`) with `links0: Vec<u32>` (`256 KiB`), `links1: Vec<u32>` (`256 KiB`), `width: Vec<u32>`, `word: Vec<u64>`, register `tail0`/`tail1`, direct `aw == bw` replacement, bulk sequential `links1` init, and direct-to-`rep.spelling` `u64`-hashed interning + `inline_cache`. Train screen: `591.98–599.92 ms` vs `v4d` `615.85–657.51 ms` (`0.900–0.974x v4d`, `pk = 2,303.8 KiB`). Selected as Mechanism 1 finalist.
2. **`v5c_open_pre_l{8,16,24}` (Mechanism 2 — Open-precontracted 4-lane MLP chase):** Runs `OpenCore` thick-strip (`w > L`) elimination strictly on `B = [0, n) \ A` (splitting at the `<= 4` anchor cuts `l3, r3, orig_ptr, orig_ptr + 1` so `A` becomes a contiguous retained rank range `[a_lo, a_hi)` plus optional `a_orig`), then chases all `m` anchors in 4-lane MLP over flat `core.edges[0..m1]` with direct `u64`-hashed interning. Train screen (`dev_stage1_base.tsv` / `dev_stage1_v5e_base.tsv`): `v5c_l24` `478.54 / 484.62 ms` (`0.737–0.777x v4d`, zero overlap), beating `v5c_l16` (`484.88 / 496.10 ms`) and `v5c_l8` (`488.08 ms`) while cutting scratch `3.34x` (`725.0` vs `2,423.6 KiB`).
3. **`v5d_open_band_l{16,24,32,48,64}` (Band-coherent 4-lane chase, rejected on train):** Proved exact band-coherent co-traversal (`edges[cur + k] == e + k` with overflow and anchor-set clamping) and cut Stage B steps **`-31%`** (`15.76M -> 10.89M` at `L=16`), but per-step coherence clamping ALU/branch overhead outweighed the step savings (`512.28–574.29 ms` vs `v5c_l16` `476.90 ms` on train `dev_stage1_v5d_base.tsv`) due to heavy-tailed surviving band widths.
4. **`v5e_open_pre8_l{16,24,32}` (8-lane MLP + `inline_cache`, rejected on train):** `488.50–506.33 ms` vs `v5c_l24` `484.62 ms` (`dev_stage1_v5e_base.tsv`); 8 lanes spills x86-64 GPRs and adds `32 KiB` lane buffers without beating 4 lanes on Haswell.

## 3. Stage 2 Held-Out Confirmation (`wikidata[117..233]`, `116` Blocks, `104,398,845` B)

- **Machine & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI1/BMI2, 32 KiB L1d, 256 KiB L2), `rustc 1.100.0 (0ef1bc386 2026-11-09)`, pinned CPU 0 (`taskset -c 0`), `n = 7` rotating interleaved repeats, thread CPU time (`/proc/thread-self/schedstat` field 0) primary clock (wall-clock spreads also archived in `data/heldout_*.tsv`). All ratios independently verified by `summarize.py`.

| Cell (`ctrl4` CPU spread) | Arm | `C_cpu` ms (`[min..max]`) | `E_cpu` ms | `CE_cpu` ms | `C / v4d` | `zo_v4` (`gap` ms) | `C / v2` | `CE / ctrl4` | `totMB` | `pkKiB` | `capKiB` |
|---|---|---:|---:|---:|---:|:---:|---:|---:|---:|---:|---:|
| `base WARM` (`1.0814` **VALID**) | `ctrl_open_fwd_4lane` | 174.59 `[159.9..193.5]` | 131.98 | 307.39 | 0.2654 | True | 0.2035 | 1.0000 | 61.53 | 484.4 | — |
| `base WARM` | `v2_back_trie_mlp4` | 857.84 `[841.3..1038.1]` | 47.89 | 909.46 | 1.3039 | False | 1.0000 | 2.9586 | 36.83 | 653.0 | — |
| `base WARM` | `v4d_endpoint_direct7` | 657.89 `[619.1..837.8]` | 44.09 | 701.98 | 1.0000 | False | 0.7669 | 2.2837 | 36.83 | 2439.7 | 10570.0 |
| `base WARM` | `v5a_soa_l2_direct7` | 630.71 `[612.7..648.4]` | 43.66 | 668.39 | 0.9587 | False | 0.7352 | 2.1744 | 36.83 | 2330.6 | 10442.6 |
| `base WARM` | **`v5c_open_pre_l24`** | **519.80 `[502.1..546.1]`** | **32.03** | **563.23** | **0.7901** | **True (`+73.0`)** | **0.6059** | **1.8323** | **36.83** | **742.3** | **2116.7** |
| `base EVICT64` (`1.0513` **VALID**) | `ctrl_open_fwd_4lane` | 164.03 `[143.8..182.0]` | 143.16 | 311.19 | 0.2526 | True | 0.1879 | 1.0000 | 61.53 | 484.4 | — |
| `base EVICT64` | `v2_back_trie_mlp4` | 872.76 `[844.6..886.4]` | 44.07 | 901.82 | 1.3441 | False | 1.0000 | 2.8979 | 36.83 | 653.0 | — |
| `base EVICT64` | `v4d_endpoint_direct7` | 649.34 `[607.7..694.2]` | 45.90 | 697.95 | 1.0000 | False | 0.7440 | 2.2428 | 36.83 | 2439.7 | 10570.0 |
| `base EVICT64` | `v5a_soa_l2_direct7` | 621.92 `[614.8..665.5]` | 33.81 | 662.13 | 0.9578 | False | 0.7126 | 2.1277 | 36.83 | 2330.6 | 10442.6 |
| `base EVICT64` | **`v5c_open_pre_l24`** | **523.08 `[508.1..535.0]`** | **31.48** | **554.90** | **0.8056** | **True (`+72.7`)** | **0.5993** | **1.7831** | **36.83** | **742.3** | **2116.7** |
| `jcc32 WARM` (`1.1297` **VALID**) | `ctrl_open_fwd_4lane` | 154.39 `[109.3..187.8]` | 114.01 | 283.81 | 0.2430 | True | 0.1987 | 1.0000 | 61.53 | 484.4 | — |
| `jcc32 WARM` | `v2_back_trie_mlp4` | 776.80 `[752.2..1054.5]` | 43.44 | 816.89 | 1.2226 | False | 1.0000 | 2.8783 | 36.83 | 653.0 | — |
| `jcc32 WARM` | `v4d_endpoint_direct7` | 635.34 `[621.6..697.2]` | 30.04 | 669.98 | 1.0000 | False | 0.8179 | 2.3607 | 36.83 | 2439.7 | 10570.0 |
| `jcc32 WARM` | `v5a_soa_l2_direct7` | 590.81 `[578.6..622.3]` | 24.03 | 615.69 | 0.9299 | False | 0.7606 | 2.1694 | 36.83 | 2330.6 | 10442.6 |
| `jcc32 WARM` | **`v5c_open_pre_l24`** | **471.01 `[413.1..489.5]`** | **25.26** | **494.29** | **0.7413** | **True (`+132.1`)** | **0.6063** | **1.7416** | **36.83** | **742.3** | **2116.7** |
| `jcc32 EVICT64` (`1.0533` **VALID**) | `ctrl_open_fwd_4lane` | 154.98 `[139.5..171.9]` | 117.63 | 270.05 | 0.2533 | True | 0.2006 | 1.0000 | 61.53 | 484.4 | — |
| `jcc32 EVICT64` | `v2_back_trie_mlp4` | 772.71 `[766.2..836.1]` | 40.52 | 820.57 | 1.2630 | False | 1.0000 | 3.0386 | 36.83 | 653.0 | — |
| `jcc32 EVICT64` | `v4d_endpoint_direct7` | 611.82 `[559.6..636.4]` | 43.99 | 650.19 | 1.0000 | False | 0.7918 | 2.4077 | 36.83 | 2439.7 | 10570.0 |
| `jcc32 EVICT64` | `v5a_soa_l2_direct7` | 585.00 `[563.1..608.0]` | 27.48 | 612.47 | 0.9562 | False | 0.7571 | 2.2680 | 36.83 | 2330.6 | 10442.6 |
| `jcc32 EVICT64` | **`v5c_open_pre_l24`** | **464.63 `[457.7..496.2]`** | **19.91** | **489.03** | **0.7594** | **True (`+63.5`)** | **0.6013** | **1.8109** | **36.83** | **742.3** | **2116.7** |
| `native WARM` (`1.0846` **VALID**) | `ctrl_open_fwd_4lane` | 169.62 `[145.7..198.4]` | 138.69 | 308.31 | 0.2635 | True | 0.1989 | 1.0000 | 61.53 | 484.4 | — |
| `native WARM` | `v2_back_trie_mlp4` | 852.84 `[818.9..866.0]` | 47.87 | 887.68 | 1.3248 | False | 1.0000 | 2.8792 | 36.83 | 653.0 | — |
| `native WARM` | `v4d_endpoint_direct7` | 643.73 `[601.4..829.7]` | 55.95 | 699.69 | 1.0000 | False | 0.7548 | 2.2694 | 36.83 | 2439.7 | 10570.0 |
| `native WARM` | `v5a_soa_l2_direct7` | 629.61 `[605.4..683.8]` | 45.00 | 669.58 | 0.9781 | False | 0.7383 | 2.1718 | 36.83 | 2330.6 | 10442.6 |
| `native WARM` | **`v5c_open_pre_l24`** | **534.43 `[500.4..564.4]`** | **35.75** | **568.48** | **0.8302** | **True (`+37.0`)** | **0.6266** | **1.8439** | **36.83** | **742.3** | **2116.7** |
| `native EVICT64` (`1.0824` **VALID**) | `ctrl_open_fwd_4lane` | 159.84 `[135.8..187.6]` | 137.31 | 303.49 | 0.2458 | True | 0.1923 | 1.0000 | 61.53 | 484.4 | — |
| `native EVICT64` | `v2_back_trie_mlp4` | 831.14 `[815.1..856.9]` | 52.73 | 874.92 | 1.2782 | False | 1.0000 | 2.8829 | 36.83 | 653.0 | — |
| `native EVICT64` | `v4d_endpoint_direct7` | 650.24 `[633.3..675.6]` | 30.57 | 680.95 | 1.0000 | False | 0.7824 | 2.2437 | 36.83 | 2439.7 | 10570.0 |
| `native EVICT64` | `v5a_soa_l2_direct7` | 632.82 `[620.8..649.7]` | 36.93 | 668.75 | 0.9732 | False | 0.7614 | 2.2036 | 36.83 | 2330.6 | 10442.6 |
| `native EVICT64` | **`v5c_open_pre_l24`** | **535.39 `[517.1..570.1]`** | **27.96** | **573.60** | **0.8234** | **True (`+63.2`)** | **0.6442** | **1.8900** | **36.83** | **742.3** | **2116.7** |

## 4. Honest Caveats & Next Distinct Levers

- **Scope:** Standalone 2-vCPU Haswell VM online constructor receipt only; unpriced (`frontier/atlas/catalog.json` untouched), not an i9-10900K measurement or decoder adoption claim. Sub-12 ms guard cells (`guard_runs`, `guard_text`) suffer Linux `4 ms` `schedstat` tick quantization (all decline counts and output exactness verified 100%).
- **Why paid break-even (`<= 0.95x ctrl_open_fwd_4lane`) remains open:** `v5c_open_pre_l24` establishes a sharp new online record (`-17%..-26%` vs `v4d`, `-36%..-40%` vs `v2`, `3.29x` lower scratch, `4.99x` lower max cap, `1.74–1.89x ctrl4`) by avoiding global thin-run linked-list elimination and DAG materialisation, **and** reveals the structural floor of two-stage row-chasing (`C_stageA + C_stageB >= C_open + E_open`). Closing the remaining `1.74x -> 1.0x` gap requires a **single-stage band-space or demand-driven/lazy consumer** that eliminates Stage B's full-domain materialisation and word-dedup pass (e.g. walking/expanding `OpenCore` bands directly without building `FlatSpanMap`, or pairing `v5c` with multi-pass / persistent reuse where `top_3gram`'s `4.2–5.9x` faster consumer amortises `C`).
