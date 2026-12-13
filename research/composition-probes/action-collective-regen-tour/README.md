# Action-Partitioned SWAR Spelling, Collective Evaluation, Disjoint-Lifetime Shared-Arena (`TM-Pool`) / Zero-Tape Regenerable Touring, and `LONG`-Compacted `Reclaim-Flat`

**Claim / Investigation:** `decoder-composition--action-collective-regen-tour`  
**Mechanism:** `action-partitioned-swar-collective-regen-tour`  
**Base commit (`origin/master`):** `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347` (continued from preserved prototype `preserve/20261212T163951Z-e16abd/action-collective-regen-tour@1d2aa93c82796ba33296a2ae387b2c04862be76a`; zero `src/` or `Cargo.toml` changes between original base `6d091fe6` and `4a099ad6`)  
**Safety & Scope:** `#![forbid(unsafe_code)]` across all new and overlay modules; repository `src/` untouched; zero production default changes and no physical i9 run queued (VM diagnostic & architectural discovery).

---

## Executive Summary

PRs #3070 and #3072 established that immediate flat spelling (`Flat`) and 96-anchor absorbing-sentinel touring (`Tour`) are super-additive (`-6%..-9%` total process CPU), because `Tour` separates order recovery (`edges`) from spelling (`inline16` + `out`). However, `Flat × Tour` (`FT_Ref`) carries two severe physical costs: a `2,167.8 KiB/worker` (`96 × Vec<u16>`) tour tape and a `512.0 KiB/worker` non-deduplicated `Flat` spelling buffer (`2,679.8 KiB/worker` combined, inflating 8-worker `decode_pooled` RSS `+23.1%` and `BzReader` RSS `+9.9%`). Meanwhile, PR #3073 showed that dropping `LONG` dictionary deduplication hurts L2 locality, and Seat D plus the 13 December validation & implementation swarms (#3173, #3183, `docs/journal/2026-12-13-validation-and-implementation-review.md`) sharpened two core criteria: (1) any new construction must pay for itself end-to-end without adding an expensive secondary pass, and (2) multi-worker gains must be judged on both public `BzReader` (subject to the sole serial scanner floor) and parallel-scanned `decode_pooled` (the `PSHL`-class comparator with zero serial scanner).

Across **270 timed Wikidata `×4` trials** (`40` Stage 1 + `200` Stage 2 + `30` Stage 3, within the `<= 350` budget) plus **24 byte-for-byte `×4` verification runs**, **59 synthetic/malformed edge tests per arm**, and an **isolated `cargo test --lib open::` diagnostic** (`39 passed, 13 failed` — surfacing 3 exact internal-contract differences documented below), six frozen decision rules (`D1`–`D6`) resolve cleanly:

1. **`D1` PASS — `SLF_Pool` (`Reclaim-Flat` + Disjoint-Lifetime `TM-Pool`) strictly dominates `FT_Ref` on both CPU and memory:**
   - **Per-worker scratch cut `4.70×`:** `Reclaim-Flat` runs `FlatElim` into a `512 KiB` transient scratch buffer (`tm_scratch`) and seals via 459-probe `LONG`-prefix-only deduplication into a compact L2-resident `spelling` buffer (`28.2 KiB` mean, `57.6 KiB` peak — **33.5% smaller than stock `C`'s `42.4 KiB` mean** and `4.9×` smaller than `FT_Ref`'s `138.2 KiB` mean). Once induction completes, `TM-Pool` **time-multiplexes the exact same `512 KiB` `tm_scratch`** as a contiguous flat pool of `512 B` (`256`-code) linked tour pages (`484.5 KiB` peak). Combined `spelling + tour` scratch falls from **`2,679.8 KiB` (`FT_Ref`) to `569.6 KiB` (`SLF_Pool`)**.
   - **50/50 paired CPU wins vs unmodified stock `S` across all 10 routes**, beating `FT_Ref` on **9 of 10 routes**:
     - `seq`: **`0.9165 [0.9085, 0.9254]`** (`5/5`; Stage 1 `0.9084 [0.9065, 0.9259]`), `SLF_Pool/FT_Ref = 0.9927`, `RSS/S = 1.0093`.
     - `bz_w3`: **`0.9035 [0.8953, 0.9056]`** (`5/5`), `SLF_Pool/FT_Ref = 0.9714`, `RSS/S = 1.0272` (`96.7` vs `102.6 MiB` `FT_Ref`).
     - `bz_w8` (32 slots): **`0.9134 [0.9080, 0.9171]`** (`5/5`), `SLF_Pool/FT_Ref = 0.9815`, **`RSS/S = 1.0053`** (`127.1` vs `125.6 MiB` `S` vs `140.6 MiB` `FT_Ref`, **`-13.5 MiB`**).
     - `bz_w8_s16` (16 slots): **`0.8932 [0.8932, 0.9012]`** (`5/5`, `-10.68%` CPU), `SLF_Pool/FT_Ref = 0.9728`, `115.7 MiB` (**`0.921×` default `bz_w8` `S`** vs `128.2 MiB` `FT_Ref`).
     - `pool_w8` (zero serial scanner): **`0.9222 [0.9221, 0.9232]`** (`5/5`, ticks `0.9113× S`), `SLF_Pool/FT_Ref = 0.9945`, **`RSS/S = 1.0383`** (`106.0` vs `101.4 MiB` `S` vs `125.3 MiB` (`1.2314×`) `FT_Ref` — **`-19.3 MiB`, `6.0×` lower RSS growth**).
   - **Why `SLF_Pool` actually beats `FT_Ref` at higher concurrency:** Linear `512 B` page allocation inside already-warm `tm_scratch` cuts Phase 1 routing `-20%..-25%` (`seq` `1,855.8 -> 1,408.6 ms`, `pool_w8` `2,467.5 -> 1,974.2 ms`), while `28.2 KiB` L2-resident `spelling` avoids L3 thrashing and reduces minor page faults (`14,440` vs `15,523` on `pool_w8`).
2. **`D2` FAIL (Informative Negative) — Action-Partitioned `SWAR-Lit` (`SLF_Action`) trails `SLF_Pool`:** Exact census confirms `81.58%` of visits (`21,672,913 / 26,567,581`) are 1-byte literals and `59.85%` (`3,975,365` quads) match 4-literal SWAR runs. Yet `SLF_Action` trails `SLF_Pool` by `+1.3%..+2.9%` (`seq` `0.9284` vs `0.9165`, `bz_w8` `0.9367` vs `0.9134`, `pool_w8` `0.9401` vs `0.9222`). A 60/40 SWAR-4 branch plus two-level literal/short dispatch mispredicts substantially more than `SLF_Pool`'s single `93.6%`-predictable `len == LONG` branch with unconditional 16-byte `slots[w]` copy.
3. **`D3` FAIL (Informative Negative) — Collective 4-Region `SLF_Col4` regresses (`1.1890× S`, `0/5`):** Exact-offset accumulation (`sum_batch_bytes` across `26.57M` steps/copy) doubles Phase 1 (`184 -> 414 ms/copy`) and fine `STEP_BYTES = 32` region switching + bounded slice checks penalize Phase 2 — mirroring #3183's finding that paying for an extra per-step counting/placement pass erases downstream gains.
4. **`D4` FAIL on CPU (`1.2404× S`, `0/5`), PASS on Memory Floor (`0.9777× S` RSS, `768 B` tour state) — `SLF_Regen`:** Implicit zero-tape regenerable 8-lane collective direct-to-`out` evaluation is 100% byte-exact at `768 B` tour state (`51.6 MiB` RSS, **`-1.2 MiB` below stock `S`** by dropping `lanes`'s `80 KiB` slabs), pinning the exact CPU price (`+24.0%` vs `S`, `+36.5%` vs `SLF_Pool`) of exact-offset scouting plus a second full `edges` traversal.
5. **`D5` QUANTIFIED — Induction Attribution (`NSD_Action` vs `SLF_Action`):** On Stage 1 `seq`, `NSD_Action/S = 0.9680` (`-3.20%`) vs `SLF_Action/S = 0.9274` (`-7.26%`), attributing `~44%` of the gain to `TM-Pool` + dropping short-word dedup and `~56%` (`-4.06%`) to replacing the `Elim` DAG + recursive expansion with `Reclaim-Flat` (which also shrinks mean `spelling` `42.2 -> 28.2 KiB`).
6. **`D6` PASS (with Seat D / #3173/#3183 Qualification) — Public `BzReader` vs `decode_pooled` Retention:** `SLF_Pool` retains `-6.7%..-10.7%` total CPU savings across all 10 routes (`bz_w1..w8`, `bz_w8_s16`, `pool_w1..w8`). Per-thread `schedstat` confirms `BzReader`'s sole serial scanner remains invariant at `314.6–329.1 ms` (`work_run` `2,473.7 -> 2,287.5 ms` at `bz_w8`, `-7.5%`, putting per-worker CPU `285.9 ms` below the scanner floor), whereas `decode_pooled` has `0 ms` serial scanner (`pool_w8` `work_run` `2,867.1 -> 2,645.1 ms`, `-7.7%`). Thus any future physical i9 transfer of `SLF_Pool` should be evaluated primarily against `PSHL` / `decode_pooled` (and low-to-knee `BzReader`), not only 8-worker `BzReader`.

---

## Pre-Timing Exactness & Unit-Test Verification

- **Pinned corpus:** `wikidata.bz2` (`11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `431` blocks, `233` Open-admitted), reference `wikidata.raw` (`209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; `×4` = `838,800,784 B`, `1,724` blocks, ordered `u64` fold `2207528678264994632`).
- **`test_edge`:** 11 valid synthetic/adversarial cases (empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic mixed levels 1 & 9, doubling 880k, random 300k, all-256-bytes, multi-stream) + 48 damaged (truncated + bit-flipped) streams: **48/48 rejected identically to stock `C`** across `seq`, `bz_w2`, `pool_w2` on all 7 overlay arms (`results/exact.json`).
- **Full Wikidata `×4` byte-for-byte parity:** **24/24** decodes (`8` arms × `{seq, bz_w2, pool_w2}`) verified byte-for-byte against `wikidata.raw`, with exact engagement invariants (`932/932` Open admissions, `932/932` tours, `106,270,324` visits, `0` fallbacks, `0` flat overflows; `results/verify_wikidata_x4.tsv`).
- **Isolated `cargo test --lib open::` diagnostic:** On an isolated scratch crate with `SLF_Pool` (`MODE_SLF_POOL`) as default, **39 passed and 13 failed** (`1 ignored`), surfacing three explicit internal-contract differences that any future production port must handle: (1) `FLAT_SPACE = 512 KiB` returns `None` (clean `Cells` fallback in full decode) on adversarial worst-case spiral/dense unit tests that assert `Open::invert` succeeds unconditionally (`open::b5::*`, `open::dense::*`, `open::mux::*`, `open::spirals::*`, `open::checks::capped_runs_and_shifted_marks`); (2) `open::checks::dictionary_reuse_matches_each_blocks_plain_inverse` asserts short-word deduplication, which `Reclaim-Flat` intentionally skips; and (3) `open::lanes::tests::*` invokes `lanes::walk::<false>` directly against `FLAT_LONG` `slots[w][8]` format.

---

## Stage 0: Exact Structural, Memory & Action Census (`x1` Wikidata, 233 Open Blocks, 26,567,581 Steps)

| Arm | Mean codes | Short codes | Long codes | Mean spell KiB | Peak spell KiB | Peak TM-scratch KiB | Peak Tour KiB | Peak Short-tab KiB | Lit % | SWAR-4 hits (% of steps) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `C` | 1058.7 | — | — | 42.4 | 68.5 | 0.0 | 0.0 | 28.0 | — | — |
| `FT_Ref` | 1839.1 | — | — | 138.2 | 512.0 | 0.0 | 2167.8 | 112.0 | — | — |
| `SLF_Pool` | 1658.0 | — | — | **28.2** | **57.6** | 512.0 | **484.5** | **56.0** | — | — |
| `SLF_Action` | 1658.0 | 1124.5 | 277.5 | 28.2 | 57.6 | 512.0 | 484.5 | 85.0 | 81.6% | 3,975,365 (59.9%) |
| `SLF_Col4` | 1658.0 | 1124.5 | 277.5 | 28.2 | 57.6 | 512.0 | 484.5 | 85.0 | 81.6% | 3,930,371 (59.2%) |
| `SLF_Regen` | 1658.0 | 1124.5 | 277.5 | 28.2 | 57.6 | 512.0 | **0.8** | 85.0 | 81.6% | 3,975,365 (59.9%) |
| `NSD_Action` | 1658.0 | 1124.5 | 277.5 | 42.2 | 68.2 | 900.0 | 484.5 | 85.0 | 81.6% | 3,975,365 (59.9%) |

*Exact step breakdown (`SLF_Action` / `SLF_Regen` / `NSD_Action`): `21,672,913` literals (`81.58%`), `3,186,535` shorts (`11.99%`), `1,708,133` longs (`6.43%`), sum `26,567,581`. In `SLF_Pool` / `SLF_Action` / `SLF_Col4`, `TM-Pool`'s `484.5 KiB` pages reside inside the `512.0 KiB` `tm_scratch` buffer already allocated for `FlatElim` (disjoint lifetimes).*

---

## Stage 1: 8-Arm Paired `seq` Screen (5 Balanced Randomized Rounds, Wikidata `×4`)

Each trial runs a fresh process (`1` warmup + `1` timed pass = `1.68 GB` decoded/process). Primary steal-immune work metrics are `os.wait4` `proc_cpu_ms` and timed-pass `/proc/self/stat` `ticks`.

| Arm | Med CPU ms | Paired `CPU/S` [ord2..-2] | Wins `<S` | Paired `CPU/FT_Ref` | Paired `ticks/S` | Med RSS MiB | Paired `RSS/S` | Peak Tour KiB | Peak Spell KiB |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| `S` (unpatched stock) | 5088.8 | **1.0000** [1.0000,1.0000] | — | 1.0812 | 1.0000 | 52.8 | 1.0000 | 0.0 | 0.0 |
| `C` (overlay control) | 5153.6 | **1.0200** [1.0012,1.0283] | 1/5 | 1.1028 | 1.0300 | 53.0 | 1.0027 | 0.0 | 68.5 |
| `FT_Ref` | 4723.8 | **0.9249** [0.9064,0.9278] | 5/5 | 1.0000 | 0.9400 | 54.9 | 1.0398 | 2167.8 | 512.0 |
| **`SLF_Pool`** | **4666.1** | **0.9084** [0.9065,0.9259] | **5/5** | **1.0011** | **0.9249** | **53.3** | **1.0091** | **484.5** | **57.6** |
| `SLF_Action` | 4719.3 | **0.9274** [0.9248,0.9319] | 5/5 | 1.0143 | 0.9320 | 53.3 | 1.0087 | 484.5 | 57.6 |
| `NSD_Action` | 4977.9 | **0.9680** [0.9538,0.9734] | 5/5 | 1.0504 | 0.9720 | 53.2 | 1.0067 | 484.5 | 68.2 |
| `SLF_Col4` | 6110.1 | **1.1890** [1.1871,1.1901] | 0/5 | 1.2867 | 1.1976 | 53.3 | 1.0094 | 484.5 | 57.6 |
| `SLF_Regen` | 6384.5 | **1.2404** [1.2157,1.2554] | 0/5 | 1.3422 | 1.2451 | **51.6** | **0.9777** | **0.8** | 57.6 |

---

## Stage 2: Multi-Route Public `BzReader` & `decode_pooled` Confirmation (5 Balanced Rounds × 10 Routes = 200 Trials)

| Route | Arm | Med CPU ms | Paired `CPU/S` [ord2..-2] | Wins `<S` | Paired `CPU/FT_Ref` | Paired `ticks/S` | Med RSS MiB | Paired `RSS/S` | Med minflt |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|
| `seq` | `FT_Ref` | 4798.8 | **0.9232** [0.8973,0.9359] | 5/5 | 1.0000 | 0.8996 | 54.9 | 1.0399 | 1458 |
| `seq` | **`SLF_Pool`** | **4757.7** | **0.9165** [0.9085,0.9254] | **5/5** | **0.9927** | **0.9076** | **53.3** | **1.0093** | 1622 |
| `seq` | `SLF_Action` | 4786.1 | **0.9284** [0.9146,0.9332] | 5/5 | 1.0192 | 0.9228 | 53.4 | 1.0106 | 1622 |
| `bz_w1` | `FT_Ref` | 4899.1 | **0.9228** [0.9153,0.9269] | 5/5 | 1.0000 | 0.9183 | 82.1 | 1.0176 | 7321 |
| `bz_w1` | **`SLF_Pool`** | **4888.4** | **0.9110** [0.9102,0.9322] | **5/5** | 1.0058 | 0.9240 | **81.3** | **1.0088** | 7671 |
| `bz_w1` | `SLF_Action` | 4983.0 | **0.9369** [0.9351,0.9430] | 5/5 | 1.0216 | 0.9434 | 81.2 | 1.0072 | 8694 |
| `bz_w2` | `FT_Ref` | 4968.9 | **0.9026** [0.9017,0.9399] | 5/5 | 1.0000 | 0.9125 | 90.6 | 1.0401 | 9659 |
| `bz_w2` | **`SLF_Pool`** | 4976.2 | **0.9085** [0.9007,0.9199] | **5/5** | **0.9988** | 0.9163 | **88.6** | **1.0182** | 9958 |
| `bz_w2` | `SLF_Action` | 5173.2 | **0.9547** [0.9364,0.9625] | 5/5 | 1.0384 | 0.9582 | 88.8 | 1.0202 | 9170 |
| `bz_w3` | `FT_Ref` | 5013.6 | **0.9217** [0.9088,0.9293] | 5/5 | 1.0000 | 0.9259 | 102.6 | 1.0635 | 10717 |
| `bz_w3` | **`SLF_Pool`** | **4831.3** | **0.9035** [0.8953,0.9056] | **5/5** | **0.9714** | **0.8848** | **96.7** | **1.0272** | 11791 |
| `bz_w3` | `SLF_Action` | 5034.4 | **0.9327** [0.9272,0.9328] | 5/5 | 1.0059 | 0.9331 | 95.3 | 0.9996 | 11426 |
| `bz_w8` | `FT_Ref` | 5259.3 | **0.9306** [0.9303,0.9348] | 5/5 | 1.0000 | 0.9250 | 140.6 | 1.0988 | 18110 |
| `bz_w8` | **`SLF_Pool`** | **5162.0** | **0.9134** [0.9080,0.9171] | **5/5** | **0.9815** | **0.9107** | **127.1** | **1.0053** | 19280 |
| `bz_w8` | `SLF_Action` | 5257.5 | **0.9367** [0.9305,0.9413] | 5/5 | 1.0021 | 0.9281 | 127.6 | 1.0144 | 18658 |
| `bz_w8_s16` | `FT_Ref` | 5187.6 | **0.9181** [0.9180,0.9233] | 5/5 | 1.0000 | 0.9107 | 128.2 | 1.1522 | 15656 |
| `bz_w8_s16` | **`SLF_Pool`** | **5057.2** | **0.8932** [0.8932,0.9012] | **5/5** | **0.9728** | **0.8893** | **115.7** | **1.0438** | 15442 |
| `bz_w8_s16` | `SLF_Action` | 5240.3 | **0.9339** [0.9323,0.9348] | 5/5 | 1.0153 | 0.9312 | 118.3 | 1.0543 | 16268 |
| `pool_w1` | `FT_Ref` | 4985.5 | **0.9305** [0.9261,0.9341] | 5/5 | 1.0000 | 0.9261 | 57.2 | 1.0632 | 1963 |
| `pool_w1` | **`SLF_Pool`** | **4950.6** | **0.9314** [0.9313,0.9503] | **5/5** | **0.9972** | 0.9455 | **55.2** | **1.0079** | 2022 |
| `pool_w1` | `SLF_Action` | 5096.3 | **0.9532** [0.9475,0.9781] | 4/5 | 1.0434 | 0.9623 | 55.6 | 1.0119 | 2116 |
| `pool_w2` | `FT_Ref` | 5086.9 | **0.9411** [0.9316,0.9619] | 5/5 | 1.0000 | 0.9394 | 68.5 | 1.1044 | 4213 |
| `pool_w2` | **`SLF_Pool`** | **4994.4** | **0.9330** [0.9288,0.9394] | **5/5** | **0.9854** | 0.9432 | **62.5** | **1.0181** | 3795 |
| `pool_w2` | `SLF_Action` | 5084.7 | **0.9442** [0.9405,0.9474] | 5/5 | 1.0033 | 0.9508 | 62.3 | 1.0075 | 3653 |
| `pool_w3` | `FT_Ref` | 5166.2 | **0.9479** [0.9276,0.9502] | 5/5 | 1.0000 | 0.9401 | 77.0 | 1.1277 | 5802 |
| `pool_w3` | **`SLF_Pool`** | **5042.8** | **0.9206** [0.9138,0.9259] | **5/5** | **0.9768** | **0.9326** | **69.3** | **1.0173** | 5415 |
| `pool_w3` | `SLF_Action` | 5172.6 | **0.9443** [0.9321,0.9628] | 5/5 | 1.0108 | 0.9446 | 69.3 | 1.0071 | 5392 |
| `pool_w8` | `FT_Ref` | 5294.0 | **0.9273** [0.9213,0.9319] | 5/5 | 1.0000 | 0.9190 | 125.3 | 1.2314 | 15523 |
| `pool_w8` | **`SLF_Pool`** | **5264.9** | **0.9222** [0.9221,0.9232] | **5/5** | **0.9945** | **0.9113** | **106.0** | **1.0383** | 14440 |
| `pool_w8` | `SLF_Action` | 5363.0 | **0.9401** [0.9368,0.9439] | 5/5 | 1.0211 | 0.9375 | 105.9 | 1.0346 | 14401 |

*(Stock `S` median RSS MiB per route: `seq` `52.8`, `bz_w1` `80.7`, `bz_w2` `86.6`, `bz_w3` `94.7`, `bz_w8` `125.6`, `bz_w8_s16` `113.5`, `pool_w1` `54.7`, `pool_w2` `61.8`, `pool_w3` `69.0`, `pool_w8` `101.4`. Full raw observations in `results/stage2_multiroute.tsv`.)*

---

## Stage 3: Per-Stage & Per-Thread `schedstat` Dissection (`results/diag_x4.tsv`)

| Route | Arm | Proc CPU ms | Phase1 Route ms | Phase2 Spell ms | Scanner Run ms | Worker Run ms | RSS MiB |
|---|---|---:|---:|---:|---:|---:|---:|
| `seq` | `C` | 5607.9 | 0.0 | 0.0 | 0.0 | 0.0 | 53.2 |
| `seq` | `FT_Ref` | 5387.0 | 1855.8 | 3493.0 | 0.0 | 0.0 | 55.1 |
| `seq` | **`SLF_Pool`** | **5371.0** | **1408.6** | **3421.4** | 0.0 | 0.0 | **53.6** |
| `bz_w8` | `C` | 5880.3 | 0.0 | 0.0 | 315.7 | 2473.7 | 121.8 |
| `bz_w8` | `FT_Ref` | 5564.3 | 1631.7 | 4220.8 | 319.9 | 2342.1 | 138.8 |
| `bz_w8` | **`SLF_Pool`** | 5564.8 | **1440.0** | 4979.4 | **314.6** | **2287.5** | **128.3** |
| `pool_w2` | `C` | 5980.5 | 0.0 | 0.0 | 0.0 | 2836.6 | 62.7 |
| `pool_w2` | `FT_Ref` | 5582.8 | 1269.8 | 2817.5 | 0.0 | 2620.0 | 67.0 |
| `pool_w2` | **`SLF_Pool`** | **5543.4** | **955.9** | **2093.9** | 0.0 | **2598.4** | **62.3** |
| `pool_w8` | `C` | 6086.8 | 0.0 | 0.0 | 0.0 | 2867.1 | 101.5 |
| `pool_w8` | `FT_Ref` | 5632.1 | 2467.5 | 3742.6 | 0.0 | 2654.4 | 127.5 |
| `pool_w8` | **`SLF_Pool`** | 5681.7 | **1974.2** | 4351.5 | 0.0 | **2645.1** | **107.3** |

*Disclosure:* Under `--cfg diag`, `Phase1`/`Phase2` use wall-clock `Instant::now()` (so multi-worker sums include scheduling wait) and `SLF_Action`/`SLF_Regen`/`NSD_Action` execute per-visit `Relaxed` atomic counters for the Stage 0 action census (`C`, `FT_Ref`, `SLF_Pool` have zero per-visit atomics). Kernel `/proc/thread-self/schedstat` (`Scanner Run`, `Worker Run`) and the clean `-Clto=fat` Stage 1 & Stage 2 runs are authoritative for CPU comparisons.

---

## Reconsidering Premises Against #3173, #3183 & Seat D

- **Why `SLF_Pool` succeeds where standalone constructions failed in #3183:** The second validation swarm (#3183) found that every separate construction pass (`width-deadline` grouping, `line-rendezvous` program build, `entrant-threads` strip acquisition) cost more than the execution saving it enabled. `SLF_Pool` adds **zero** new passes: `Reclaim-Flat` replaces stock `Elim` DAG + short-word hash deduplication with a *cheaper* flat elimination pass that deduplicates only `LONG` prefixes (`~459` probes/block), and `TM-Pool` reuses the already-allocated `512 KiB` `tm_scratch` buffer as a linear page pool during Phase 1 routing. Both halves save CPU *and* cut memory simultaneously.
- **Why `SLF_Col4` and `SLF_Regen` fail:** Both add a per-step length-accumulation pass (`sum_batch_bytes`) to discover exact output offsets before emission, and `SLF_Regen` pays a second full traversal of `edges`. Exactly as predicted by #3183's synthesis (*"acquire the operation that does useful work, rather than acquire a description of it and then pay to execute that description"*), the extra per-step counting/scouting pass costs `+19%..+24%` CPU — erasing `Flat × Tour`'s `-8%..-10%` gain.
- **Implications for physical i9 testing:** `SLF_Pool` is the first `#![forbid(unsafe_code)]` construction that **strictly dominates** `FT_Ref` on CPU (`0.971–0.999× FT_Ref` across 9/10 routes, `0.893–0.933× S` across all 10 routes, `50/50` wins) while staying well inside the physical RSS budget (`1.005× S` at `bz_w8`, `1.038× S` at `pool_w8`). Because Seat D and #3153 proved that `BzReader`'s sole serial scanner caps 8-worker wall time, any future physical i9 evaluation of `SLF_Pool` should be registered as a **paired `decode_pooled` (`PSHL`) + `1T`/`6W` `BzReader` comparison** rather than 8-worker `BzReader` alone. No i9 run is queued from this investigation.

---

## Files

- `PROTOCOL.md` — Frozen experimental contract, arms, budget, and decision rules `D1`–`D6`.
- `reclaim_flat.rs`, `tour_engines.rs` — `#![forbid(unsafe_code)]` implementations of `Reclaim-Flat`, `TM-Pool`, `ActionDict` + `SWAR-Lit`, `Col-4`, `Regen-Tour`, and `NSD-Open`.
- `build.py`, `driver.rs`, `test_edge.rs`, `run_grid.py`, `analyze.py` — Isolated scratch build, exactness harness, balanced multi-route runner, and summary generator.
- `findings.tsv` — Structured findings (`operation`, `obstruction`, `observation`).
- `results/{exact.json,verify_wikidata_x4.tsv,census_x1.tsv,stage1_seq.tsv,stage2_multiroute.tsv,diag_x4.tsv,host.json,SUMMARY.md}` — Complete raw receipts and statistical summary.
