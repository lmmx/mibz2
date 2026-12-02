# Constructor Receipt: Fused Surgical Endpoint Induction & Multi-Sentinel Evaluation for `top_3gram_flat_c32_1lane` (`v5a`–`v5h`)

- **Date:** 2026-12-02
- **Claim:** `permutation-constructor-golf--top3gram-multisentinel-induction` (programme `permutation-constructor-golf`)
- **Draws on:** [`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md) (`v4d_endpoint_direct7`), [`research/permutation-constructor-probes/top3gram-flat-c32/`](../../../research/permutation-constructor-probes/top3gram-flat-c32/)
- **Target product:** exact `top_3gram_flat_c32_1lane` (`4 B/anchor` packed `edges`, `8 B/word` packed `(len, start)` `spans`, 32-byte padded `spelling`, 1-lane zero-`memcpy` `consume_flat_c32_1lane` consumer, gated to `Open`-regime `r/n < 0.21` blocks with `m * 200 >= n`).
- **Kind:** `online` (unpriced standalone constructor receipt; **not** a price-linked `frontier/atlas/catalog.json` row — `permutation-atlas-valuation` owns catalogue import and matched pricing).
- **Pre-data frozen registration:** commit `ba08a8618e9f8e88783a39660015926167b7f5d2`, [`research/permutation-constructor-probes/top3gram-multisentinel-induction/registration.md`](../../../research/permutation-constructor-probes/top3gram-multisentinel-induction/registration.md) (SHA-256 `c791569cc894efeb736a9c2ddde64cc278cd37ad72a1f7b7a689571237ec21d6`).
- **Formal proofs:** [`PROOFS.md`](../../../research/permutation-constructor-probes/top3gram-multisentinel-induction/PROOFS.md) (Theorem 1 Multi-Sentinel K-Lane Invariance, Theorem 2 Width Monotonicity, Theorem 3 F-Bucket Order Invariance under Anchor Conjugation).
- **Measured Stage 3 frozen implementation:** commit `6902dfe1ab60697e51faa226425c7a1da7bb222d` (branch base `f9113c95`), [`research/permutation-constructor-probes/top3gram-multisentinel-induction/`](../../../research/permutation-constructor-probes/top3gram-multisentinel-induction/) (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` clean; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`).
  - Baseline x86-64 binary SHA-256: `18c6f6c85609929c97361625611132e7b7885a7f55003e519133be936d8aaffb`
  - Native (`-C target-cpu=native`) binary SHA-256: `3c32aeabe8f1778412557f94ffbaf2e2e8488c2fe3d691f03f54ae76e2fb228a`
  - Canonical Wikidata corpus SHA-256: `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` admitted: `0..117` train, `117..233` held-out)
- **Raw evidence & SHA-256 manifest:** `research/permutation-constructor-probes/top3gram-multisentinel-induction/data/MANIFEST.sha256` (`20` files including `stage1_verify.json`, `environment.txt`, `binaries.sha256`, `exact_{baseline,native}.txt`, `census_train_baseline.txt`, `train_screen_baseline.{tsv,txt}`, `census_heldout_{baseline,native}.txt`, `heldout_{baseline,native}.{tsv,txt}`, `guards_{baseline,native}.{tsv,txt}`, and retained `guards_baseline_run1_void.{tsv,txt}`), independently verified by [`summarize.py`](../../../research/permutation-constructor-probes/top3gram-multisentinel-induction/summarize.py).

## 1. Strict Disposition Summary

- **Rule 0 (Exactness & Interval Parity): PASS (100% on Stage 1 Python and both frozen Rust binaries).**
  - Stage 1 (`verify_multisentinel.py`, `data/stage1_verify.json`): **`17,694 / 17,694` checks PASS, `0` failures** across `9,076` exhaustive `n=1..=5` permutations (`K in {1,2,3,4}`), `4,000` seeded random/multicycle `n<=64` cases (`K in {2,4,8}`, round-robin and random schedules), `4,614` top-3-gram BWT marked-row cases (`n=1..=7`, `K in {1,2,4}`), and `rotation_one_anchor_1024` (`K in {1,2,4,8}`).
  - Stage 3 (`exact`, both `18c6f6c8...` and `3c32aeab...` across all `8` `v5` arms): `3/3` invalid rejected, `5,039/5,039` exhaustive `n=1..=6`, `642/642` binary `n=1..=6`, `14/14` synthetic/multicycle, `24/24` guards (`enforce_guard` true & false), and **`431/431` canonical Wikidata blocks** (`233` admitted + `198` forced non-admitted, `0` mismatches vs `v0_fl_chase` per-anchor `(next_anchor, word_slice)` and `mibz2::bwt::walk`).
- **Rule A (Primary Gate: `C_median(v5) <= 0.80 * C_median(v4d)`, zero overlap in `4/4` `VALID` held-out cells, `total_B(v5) <= total_B(v4d)`, `E(v5) <= 1.05 * E(v4d)`): PASS (4/4 `VALID` HELD-OUT CELLS).**
  - All **`4/4` held-out cells are `VALID`** (`ctrl_open_fwd_4lane` `C+E` `max/min = 1.0234–1.1667 <= 1.25`).
  - **`v5h_fused_surgical`** cuts held-out constructor thread CPU time by **`-26.1%` to `-33.0%` vs `v4d_endpoint_direct7`** (`0.6705–0.7386× v4d`, far below the `0.80×` gate; **`0.5025–0.5277× v2_back_trie_mlp4`** = nearly `2×` faster than `v2`!) with **zero repeat overlap in all `4/4` cells** (`+86.67` to `+118.07 ms` disjoint gaps!).
  - **Persistent representation:** `total_B = 36,826,904 B` (`struct_B = 11,328,176`, `dict_B = 25,498,728`, `422,682` words), bit-identical to `v4d_endpoint_direct7` (`<= v4d`).
  - **Consumer parity disclosure (`E`):** Both `v5h` and `v4d` emit identical `FlatSpanMap` representations and execute identical `consume_flat_c32_1lane`. On nanosecond monotonic `E_wall`, `v5h / v4d = 0.7280–0.9836 <= 1.05` in `4/4` cells (`27.31` vs `27.78 ms` base WARM, `26.74` vs `27.18 ms` base EVICT64, `33.74` vs `39.94 ms` nat WARM, `45.99` vs `63.18 ms` nat EVICT64). On coarse `4 ms`-tick `/proc/thread-self/schedstat` `E_cpu` (`0.24 ms/blk` × 116 blocks), 1-tick quantization shows `29.25` vs `24.01 ms` (base WARM) and `31.94` vs `27.99 ms` (base EVICT64), and `27.00` vs `33.77 ms` / `25.76` vs `35.05 ms` on native; combined `C+E` thread CPU is `0.6721–0.7510× v4d` (`-24.9%` to `-32.8%`, zero overlap in `4/4` cells).
- **Rule B (Stretch Gate: Paid Break-Even `C+E <= 0.95× ctrl_open_fwd_4lane`): FAIL (0/4 `VALID` cells; no paid VM break-even yet).** `v5h_fused_surgical` cuts `C+E / ctrl_open_fwd_4lane` from `2.1852–2.3322×` (`v4d`) and `2.9757–3.1419×` (`v2`) down to **`1.5580–1.6467×`** (`427.34–466.87 ms` vs `259.51–297.85 ms`), closing over half of `v4d`'s remaining excess above `ctrl4` while preserving the full `~4.4×` consumer speedup.
- **Rule C (Scratch & Guards): PASS on scratch, `guard_runs`, and `guard_random` (`6/6` `VALID` guard cells); `guard_text` preserved honestly.**
  - **Scratch:** `v5h_fused_surgical` strictly beats `v4d` on **both** avg length-based peak scratch (**`2,261.7` vs `2,439.7 KiB/blk`**, `-7.3%`) and max allocated capacity (**`9,612.5` vs `10,570.0 KiB`**, `-9.1%`).
  - **`guard_runs` (`8 × 200k`, `2/2 VALID` `1.0691` / `1.0747`):** `8/8` declined, `1.0471× ctrl4` (`10.25` vs `9.79 ms` baseline) and `1.0324× ctrl4` (`10.34` vs `10.02 ms` native) — **PASS (`<= 1.05×`) in 2/2 builds**.
  - **`guard_random` (`8 × 100k`, `2/2 VALID` `1.2040` / `1.0931`):** `8/8` declined, **`1.0087× ctrl4`** (`18.30` vs `18.15 ms` baseline) and **`1.0239× ctrl4`** (`20.60` vs `20.12 ms` native) — **PASS (`<= 1.15×`) in 2/2 builds**, slashing `v4d`'s `1.1556–1.1885×` overhead to `+0.9%..+2.4%` via zero-allocation `counts`-only pre-check on `records.len() * 3 > n`.
  - **`guard_text` (`8 × 40k`, `2/2 VALID` `1.1568` / `1.1382`):** `0/8` declined (recorded guard failure preserved honestly); `v5h` cuts `C+E` `-24%` vs `v4d` (`3.46` vs `4.58 ms` = `3.7007× ctrl4` baseline; `3.78` vs `4.94 ms` = `3.7041× ctrl4` native).
  - Baseline guard Run 1 recorded `VOID` spreads (`1.5660` / `1.5734`) and is retained verbatim as `data/guards_baseline_run1_void.{tsv,txt}`; the single permitted retry passed `VALID` on all 3 guard corpora.

## 2. Mechanism & Append-Only Stage 2 Progression (`v5a` → `v5h`, `wikidata[0..117]`)

All 6 Stage-2 design points were implemented and measured on `wikidata[0..117]` (`105.30 MB`, baseline EVICT64 `VALID` spread `1.0051`, `data/train_screen_baseline.tsv`):

| Arm | Mechanism | Train EVICT64 `C_cpu` ms (`[min..max]`) | `C / v4d` | `steps` | `rules` | `pk_KiB` | `cap_KiB` | Stage 2 Verdict |
|---|---|---:|---:|---:|---:|---:|---:|---|
| `ctrl_open_fwd_4lane` | Production Open 4-lane forward control | `138.94 [97.82..147.13]` | `0.2430` | `0` | `0` | `462.0` | `0.0` | Control |
| `v4d_endpoint_direct7` | Prior Stage 3 record (`24 B`/`32 B` AoS) | `571.71 [545.73..589.56]` | `1.0000` | `12,084,555` | `4,452,469` | `2,423.6` | `9,676.0` | Control |
| `v5a_soa_k1` | Unpacked SoA (`links0`, `links1`, `widths`, `words`), `K=1` | `579.65 [555.06..604.43]` | `1.0139` | `12,084,555` | `4,452,469` | `2,519.7` | `9,508.7` | Diagnostic baseline |
| `v5b_ms_k2` | Multi-Sentinel Round-Robin `K=2` (Theorem 1) | `608.39 [597.23..613.28]` | `1.0641` | `12,082,498` | `4,433,114` | `2,517.2` | `9,508.7` | **Falsified on CPU** |
| `v5c_ms_k4` | Multi-Sentinel Round-Robin `K=4` (Theorem 1) | `680.24 [676.01..687.38]` | `1.1898` | **`11,762,817`** | `4,268,079` | `2,492.4` | `9,508.7` | **Falsified on CPU** (`-2.66%` steps, `+19.0%` CPU) |
| `v5d_ms_k8` | Multi-Sentinel Round-Robin `K=8` (Theorem 1) | `728.72 [725.63..753.90]` | `1.2746` | `11,979,883` | **`4,201,858`** | `2,483.7` | `9,508.7` | **Falsified on CPU** (`-5.63%` rules, `+27.5%` CPU) |
| `v5e_reg_soa` | Register-carried `K=1` SoA + 4-pass `tbl` | `624.06 [592.28..633.92]` | `1.0916` | `12,084,555` | `4,452,469` | `2,374.0` | `5,200.0` | Superseded (`tbl` regression) |
| `v5f_u128_inline` | 15-byte inline `u128` handles | `620.51 [608.26..632.76]` | `1.0854` | `12,084,555` | **`3,059,184`** | `2,721.9` | `4,158.0` | **Falsified on CPU** (`-31.3%` rules, `+8.5%` CPU) |
| `v5g_opt_soa` | Fixed-65536 zero-bounds-check SoA + single-pass `tbl` + `extend_from_within` `mat` (narrow `<65,516` only) | `539.30 [498.04..546.19]` | `0.9433` | `12,084,555` | `4,452,469` | `2,351.8` | `5,598.6` | Stage 3 ablation |
| **`v5h_fused_surgical`** | **Narrow (`u16`) + wide (`u32`) fused Pass-1a + O(2-bucket) surgical conjugation (Theorem 3) + zero-tail-write register-carried `elim` + `extend_from_within` `mat` + fast `guard_random` pre-check** | **`418.77 [409.47..433.62]`** | **`0.7325`** | `12,084,555` | `4,452,469` | **`2,296.9`** | `9,694.6` | **Selected Stage 3 finalist** |

**Key causal findings from Stage 2:**
1. **Multi-Sentinel K-Lane Round-Robin (`v5b/c/d`) is mathematically exact (Theorem 1) and genuinely reduces elimination work (`-2.66%` steps at `K=4`, `-5.63%` rules at `K=8`), yet monotonically hurts CPU (`1.01× → 1.06× → 1.19× → 1.27× v4d`).** Because Wikidata's `~1.15–4.5 MiB` SoA working set fits in the 45 MiB L3 (~35–40 cyc) rather than DRAM, `K` simultaneous cursors multiply L1d pressure by `K` and prevent register-carrying `(x, y, aw, bw, wx, wy)` across steps.
2. **15-byte inline `u128` handles (`v5f`) cut arena rules by `-31.3%` (`4.45M → 3.06M`) yet regress CPU `+8.5%`**, because doubling `words` (`8 → 16 B`) and `long_rules` (`16 → 32 B`) inflates cache-line traffic more than eliminating `short_rules` saves.
3. **Eliminating Phase-2 `tbl` via Fused Pass-1a + Surgical Conjugation (Theorem 3) + Wide Coverage + Zero-Tail-Write Register-Carried `elim` (`v5h`) is the decisive win.** Because average Open Wikidata `initial_nodes = 64,734/blk` straddles `65,536`, handling **both** narrow (`u16`, `r < 65,516`) and wide (`u32`, `65,516 <= r < 262,120`, zero bounds checks via `& WIDE_MASK` on shared `widths`/`words`) directly in Pass 1a collapses Phase-2 `tbl` from `115.9–125.3 ms` (`v4d`) down to **`3.34–3.98 ms`** (`31–35×` reduction!), while removing `12M` redundant tail-sentinel writes inside `elim` cuts elimination cost `-19%` to `-35%`.

## 3. Stage 3 Held-Out Comparison Cell (`wikidata[117..233]`, `116` blocks, `104,398,845` B)

- **Machine & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned single-thread (`taskset -c 0`), thread CPU time via zero-alloc `pread(/proc/thread-self/schedstat)` + monotonic `Instant::now()`, `7` rotating interleaved repeats, `WARM` and `EVICT64` (`64 MiB` flush). All ratios and zero-overlap checks below were independently verified from raw per-repeat TSVs by `summarize.py`.

| Cell (`ctrl4` spread) | Arm | `C_cpu` ms (`[min..max]`) | `E_cpu` / `E_wall` ms | `CE_cpu` ms | `C / v4d` | `zo_v4d` (gap) | `C / v2` | `CE / ctrl4` | `tot_MB` | `pk_KiB` | `cap_KiB` |
|---|---|---:|---:|---:|---:|:---:|---:|---:|---:|---:|---:|
| base WARM (`1.0623` **VALID**) | `ctrl_open_fwd_4lane` | 139.33 `[115.94..156.85]` | 121.68 / 129.60 | 262.91 | 0.2499 | — | 0.1782 | 1.0000 | 61.53 | 484.4 | 0.0 |
| base WARM | `v2_back_trie_mlp4` | 781.86 `[756.06..800.98]` | 28.00 / 28.43 | 814.86 | 1.4025 | — | 1.0000 | 3.0994 | 36.83 | 653.0 | 0.0 |
| base WARM | `v4d_endpoint_direct7` | 557.46 `[538.50..646.47]` | 24.01 / 27.78 | 574.52 | 1.0000 | — | 0.7130 | 2.1852 | 36.83 | 2,439.7 | 10,570.0 |
| base WARM | `v5g_opt_soa` | 537.20 `[521.38..573.02]` | 32.34 / 28.42 | 570.57 | 0.9636 | False | 0.6871 | 2.1702 | 36.83 | 2,384.0 | 5,516.5 |
| base WARM | **`v5h_fused_surgical`** | **392.91 `[386.41..451.83]`** | **29.25 / 27.31** | **431.45** | **0.7048** | **True (`+86.7 ms`)** | **0.5025** | **1.6410** | **36.83** | **2,261.7** | **9,612.5** |
| base EVICT64 (`1.0234` **VALID**) | `ctrl_open_fwd_4lane` | 135.27 `[116.50..199.70]` | 123.48 / 124.24 | 259.51 | 0.2502 | — | 0.1740 | 1.0000 | 61.53 | 484.4 | 0.0 |
| base EVICT64 | `v2_back_trie_mlp4` | 777.22 `[765.44..804.34]` | 34.38 / 27.51 | 815.33 | 1.4376 | — | 1.0000 | 3.1419 | 36.83 | 653.0 | 0.0 |
| base EVICT64 | `v4d_endpoint_direct7` | 540.64 `[512.35..568.39]` | 27.99 / 27.18 | 573.01 | 1.0000 | — | 0.6956 | 2.2081 | 36.83 | 2,439.7 | 10,570.0 |
| base EVICT64 | `v5g_opt_soa` | 529.98 `[511.61..554.16]` | 25.17 / 27.20 | 565.02 | 0.9803 | False | 0.6819 | 2.1773 | 36.83 | 2,384.0 | 5,516.5 |
| base EVICT64 | **`v5h_fused_surgical`** | **399.34 `[379.06..415.33]`** | **31.94 / 26.74** | **427.34** | **0.7386** | **True (`+97.0 ms`)** | **0.5138** | **1.6467** | **36.83** | **2,261.7** | **9,612.5** |
| nat WARM (`1.0958` **VALID**) | `ctrl_open_fwd_4lane` | 171.59 `[112.40..191.53]` | 123.53 / 159.47 | 289.23 | 0.2745 | — | 0.2051 | 1.0000 | 61.53 | 484.4 | 0.0 |
| nat WARM | `v2_back_trie_mlp4` | 836.59 `[822.75..869.28]` | 36.53 / 36.53 | 882.49 | 1.3383 | — | 1.0000 | 3.0512 | 36.83 | 653.0 | 0.0 |
| nat WARM | `v4d_endpoint_direct7` | 625.10 `[585.24..657.15]` | 33.77 / 39.94 | 649.25 | 1.0000 | — | 0.7472 | 2.2448 | 36.83 | 2,439.7 | 10,570.0 |
| nat WARM | `v5g_opt_soa` | 555.12 `[525.92..586.44]` | 22.71 / 36.16 | 572.66 | 0.8880 | False | 0.6636 | 1.9799 | 36.83 | 2,384.0 | 5,516.5 |
| nat WARM | **`v5h_fused_surgical`** | **431.74 `[414.07..468.58]`** | **27.00 / 33.74** | **450.62** | **0.6907** | **True (`+116.7 ms`)** | **0.5161** | **1.5580** | **36.83** | **2,261.7** | **9,612.5** |
| nat EVICT64 (`1.1667` **VALID**) | `ctrl_open_fwd_4lane` | 158.05 `[138.07..192.40]` | 133.43 / 241.00 | 297.85 | 0.2392 | — | 0.1883 | 1.0000 | 61.53 | 484.4 | 0.0 |
| nat EVICT64 | `v2_back_trie_mlp4` | 839.47 `[821.43..866.77]` | 42.18 / 65.41 | 886.30 | 1.2706 | — | 1.0000 | 2.9757 | 36.83 | 653.0 | 0.0 |
| nat EVICT64 | `v4d_endpoint_direct7` | 660.69 `[609.21..700.53]` | 35.05 / 63.18 | 694.64 | 1.0000 | — | 0.7870 | 2.3322 | 36.83 | 2,439.7 | 10,570.0 |
| nat EVICT64 | `v5g_opt_soa` | 580.93 `[536.43..612.15]` | 29.92 / 63.48 | 609.94 | 0.8793 | False | 0.6920 | 2.0478 | 36.83 | 2,384.0 | 5,516.5 |
| nat EVICT64 | **`v5h_fused_surgical`** | **443.02 `[416.53..491.14]`** | **25.76 / 45.99** | **466.87** | **0.6705** | **True (`+118.1 ms`)** | **0.5277** | **1.5675** | **36.83** | **2,261.7** | **9,612.5** |

*(Structural counts on all 116 held-out blocks via `census_heldout_baseline.txt`: `steps = 11,996,922`, `rules = 4,466,388`, `surviving_bands = 741,512`, `spirals = 0`, `declined = 0`, `total_B = 36,826,904` — identical to `v4d`. Held-out baseline single-pass wall breakdown of `C`: `v4d` = `disc 64.75 + tbl 115.92 + elim 283.10 + mat 127.14 = 590.91 ms`; `v5h` = `disc 106.53 + tbl 3.34 + elim 183.81 + mat 121.94 = 415.62 ms`.)*

## 4. Guard Corpora (`5` WARM repeats, inner-batched CPU timing)

| Build | Corpus (`ctrl4` spread) | `ctrl4` `CE_cpu` | `v2` `CE_cpu` (`×ctrl4`) | `v4d` `CE_cpu` (`×ctrl4`) | `v5h` `CE_cpu` (`×ctrl4`) | `v5h` declined | Gate |
|---|---|---:|---:|---:|---:|:---:|:---:|
| baseline | `guard_runs` (`1.0691` **VALID**) | 9.79 ms | 10.41 ms (`1.0637×`) | 10.18 ms (`1.0402×`) | **10.25 ms (`1.0471×`)** | `8/8` | **PASS (`<= 1.05×`)** |
| baseline | `guard_random` (`1.2040` **VALID**) | 18.15 ms | 41.12 ms (`2.2660×`) | 20.97 ms (`1.1556×`) | **18.30 ms (`1.0087×`)** | `8/8` | **PASS (`<= 1.15×`)** |
| baseline | `guard_text` (`1.1568` **VALID**) | 0.93 ms | 6.75 ms (`7.2301×`) | 4.58 ms (`4.9062×`) | **3.46 ms (`3.7007×`)** | `0/8` | Honest guard failure |
| native | `guard_runs` (`1.0747` **VALID**) | 10.02 ms | 10.92 ms (`1.0900×`) | 10.35 ms (`1.0327×`) | **10.34 ms (`1.0324×`)** | `8/8` | **PASS (`<= 1.05×`)** |
| native | `guard_random` (`1.0931` **VALID**) | 20.12 ms | 44.13 ms (`2.1930×`) | 23.92 ms (`1.1885×`) | **20.60 ms (`1.0239×`)** | `8/8` | **PASS (`<= 1.15×`)** |
| native | `guard_text` (`1.1382` **VALID**) | 1.02 ms | 7.38 ms (`7.2272×`) | 4.94 ms (`4.8361×`) | **3.78 ms (`3.7041×`)** | `0/8` | Honest guard failure |

## 5. Remaining Phase Ledger & Honest Caveats

With Phase-2 `tbl` reduced to `< 1%` (`3.34 ms` vs `v4d`'s `115.92 ms`), remaining `v5h_fused_surgical` constructor cost (`~393–443 ms` vs `~260–298 ms` `ctrl4` break-even) splits cleanly into three measured pieces:
1. **`elim` (`~184 ms` / `~44%` of `C`, `12.00M` steps):** Single-cursor pointer chasing over `18–26 B/node` SoA arrays plus `4.47M` rule writes (`~15.3 ns/step`). Closing the remaining `~155 ms` to break-even requires reducing the step count itself (e.g., selective / width-gated or multi-step contraction) or amortising `elim` across multiple consumers, because round-robin multi-sentinel ILP (`v5b/c/d`) and wider inline handles (`v5f`) are now experimentally falsified on L3-resident SoA graphs.
2. **`mat` (`~122 ms` / `~29%` of `C`, `741k` bands → `422k` words, `25.5 MB` spelling):** Expanding `>= 16 B` DAG handles and hashing into `FlatSpanMap`; a band-native consumer (`permutation-product-discovery` / decoder composition) or direct handle-indexed emission targets this slice directly.
3. **`disc` (`~107 ms` / `~25%` of `C`):** Fused Pass-1a streaming + Pass-1b 2-gram + Pass-1c BnB 3-gram discovery; fusing MTF directly into Pass-1a or reusing Open's first-pass counts/runs could save a further `~40–60 ms`.
4. **Honest caveats:** Standalone 2-vCPU Haswell VM online constructor receipt only; unpriced (`frontier/atlas/catalog.json` untouched), not an i9-10900K measurement, not a decoder adoption claim; Rule B (`C+E <= 0.95× ctrl4`) is `FAIL` (`1.56–1.65×`); `guard_text` (`U_1/n = 80.99%`) remains an honest recorded guard failure; coarse `4 ms` `schedstat` quantization causes `±1`-tick noise on `0.24 ms/blk` `E_cpu` while nanosecond `E_wall` confirms `E(v5h) <= 0.984× E(v4d)` in `4/4` cells.
