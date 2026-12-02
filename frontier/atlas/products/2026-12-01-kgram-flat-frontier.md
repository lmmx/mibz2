# 1-lane `FlatCsr32` / 32-byte chunk Pareto frontier, `k = 4` interval boundary, and cross-corpus generality falsifier for single-interval `k`-gram BWT first-return maps

**Targets / levers:**
- `top_3gram_flat_c32_1lane` (`4 B/anchor` edges + `8 B/word` packed `(len, start)` `u64` spans + padded `spelling`, 1-lane zero-`memcpy` 32-byte chunk loop on `A = I(top_3gram) U {orig_ptr}`);
- `top_3gram_csr32_c16_1lane` and `top_3gram_csr32_c32_1lane` (`4 B/anchor` edges + `4 B/word` CSR `u32` `offsets` of length `|V| + 1` where `start = off[w]`, `len = off[w+1] - start`, halving word-directory bytes from `3.38` to `1.69 MB`);
- `top_3gram_direct64_c32_1lane` (`8 B/anchor` packed `u64` edge + 32-byte chunk loop);
- `top_4gram` single contiguous 4-gram BWT interval (`A = I(top_4gram) U {orig_ptr}` across `flat_c16`, `csr32_c32`, `direct64_c32`);
- Cross-corpus single-interval `top_kgram` (`k in {1, 2, 3, 4}`) on the pinned `text_knee` panel (`docs_md`, `src_rs`, `repo_json`, commit `2fed5f18`) vs `ctrl_dense_bwt_walk` (`mibz2::bwt::walk`) and `ctrl_open_fwd_4lane`.

**Dispositions (strict C2 evaluation against frozen rules in [`registration.md`](../../../research/permutation-product-probes/kgram-flat-frontier/registration.md)):**
- **Q1a (`FlatCsr32` / `c32` Pareto improvement over `top_3gram_flat_c16_1lane` on held-out Wikidata): STRICT C2 FAIL ON LITERAL CLAUSES — WITH TWO DISTINCT ESTABLISHED FINDINGS REPORTED SEPARATELY WITHOUT RELAXING C2.**
  1. **`top_3gram_flat_c32_1lane` (`36,826,904 B` vs `36,825,048 B`, `+1,856 B` = `+0.005%` purely from `+16 B/block` `c32` trailing pad)** misses the literal `<= total_B` byte clause by `1,856 B` and has a single `0.095 ms` native warm repeat overlap on repeat 5 (`25.796` vs `25.700 ms`, while beating `flat_c16` on `7/7` paired repeats). Yet switching 1-lane `FlatSpan` from 16B to 32B chunks cuts wall time by **`-14.8%` / `-16.1%` warm and `-9.1%` / `-9.5%` cold**, **breaking the `< 38.0 ms` cold barrier on both builds**:
     - Baseline warm: **`21.10 ms` `[20.47..21.39]`** (`0.852x` `flat_c16` disjoint, **`0.703x` `F4a` disjoint**, `0.223x` `ctrl4`);
     - Baseline cold: **`35.24 ms` `[34.97..35.90]`** (`0.909x` `flat_c16` disjoint, **`0.807x` `F4a` disjoint**, `0.265x` `ctrl4`);
     - Native warm: **`21.85 ms` `[21.49..25.80]`** (`0.839x` `flat_c16`, `7/7` paired repeats faster, **`0.750x` `F4a` disjoint**, `0.250x` `ctrl4`);
     - Native cold: **`36.39 ms` `[35.48..38.61]`** (`0.905x` `flat_c16` disjoint, **`0.825x` `F4a` disjoint**, `0.286x` `ctrl4`).
     It matches `top_3gram_direct64_c32_1lane` in warm speed (`21.10` vs `21.14 ms` base; `21.85` vs `21.56 ms` native) while beating `direct64_c32` by **`-10.36..-10.87 ms` (`-22.7..-23.0%`) in cold mode** (`35.24–36.39` vs `45.59–47.25 ms`) at `7.95 MB` smaller footprint (`36.83` vs `44.77 MB`).
  2. **`top_3gram_csr32_c32_1lane` (`35,136,640 B`, `-1.69 MB` / `-4.59%` strictly smaller than `flat_c16` and `-32.4%` smaller than `F4a`)** clears the literal byte and speed gates on **`-C target-cpu=native`** (`23.35 ms` = `0.896x` warm disjoint, `37.51 ms` = `0.933x` cold disjoint, clearing `< 38 ms` cold!), **but fails on baseline x86-64** (`25.34 ms` = `1.023x` warm, `37.93 ms` = `0.978x` cold, overlapping `flat_c16`; `csr32_c16` regresses `+23.1%` warm / `+10.4%` cold on baseline while winning `-4.8%` / `-6.4%` disjoint on native). On both builds and modes, `flat_c32` beats `csr32_c32` by `-1.50..-4.23 ms` warm and `-1.12..-2.70 ms` cold because one bounds-checked `u64` load (`spans[code]`) outperforms two adjacent `u32` loads (`offsets[code]`, `offsets[code + 1]`) plus subtraction and extra register spills (`32–35` vs `28–30` `(%rsp)` ops).
- **Q1b (`top_4gram` on held-out Wikidata): FAIL — SCOPED `k = 4` TRANSCRIPT-WALL OBSTRUCTION.** Stepping from `k = 3` to `k = 4` cuts visits `-32.6%` (`2.83M -> 1.91M`) and speeds up consumer emission (`17.83–19.51 ms` warm, `28.78–29.90 ms` cold on `csr32_c32`), **but violates both non-transcript compactness gates**: `U_1 / n` jumps from `16.97%` (`17.72 MB`) to **`29.15%` (`30.43 MB`, `> 25.0%`)**, and total bytes grow from `36.83 MB` (`top_3gram_flat_c16`) to **`43.49 MB` (`csr32_c32`) / `44.88 MB` (`flat_c16`)**. Combined with `top_2gram` (`39.04 MB`, `U_1/n = 14.27%`, `37.55–38.98 ms` warm / `59.81–60.08 ms` cold), **`k = 3` is pinned as the exact unique compact non-transcript optimum on Wikidata**.
- **Q2 (Cross-corpus generality falsifier on `docs_md`, `src_rs`, `repo_json`): FAIL — SCOPED CROSS-CORPUS TRANSCRIPT-WALL OBSTRUCTION (`0 / 12` corpus × `k` cells pass).** All `34` blocks across `docs_md` (`13`), `src_rs` (`10`), and `repo_json` (`11`) sit in the dense non-Open regime (`open_admitted = 0/34`, `r/n >= 0.21`). Every tested `k in {1, 2, 3, 4}` fails **both** compactness gates (`U_1 / n <= 25.0%` and `total_B <= 0.60 * n`) on all three corpora:
  - `docs_md` (`11.47 MB`): `k = 1` hits `U_1/n = 28.12%`, `total_B / n = 1.386` (`7/13` `wide_blks`); `k = 2, 3, 4` collapse into **`89.81%`, `97.92%`, `98.25%` 1-use raw transcripts** (`total_B / n = 1.040–1.051`);
  - `src_rs` (`8.17 MB`): `k = 1` hits `U_1/n = 26.28%`, `total_B / n = 2.116` (`9/10` `wide_blks`); `k = 2, 3, 4` hit **`76.63%`, `78.01%`, `79.40%` 1-use transcripts** (`total_B / n = 1.015–1.173`, with `49.9–66.6%` 1-byte self-overlapping indentation visits at `k = 2, 3`);
  - `repo_json` (`9.46 MB`): `k = 1` hits `U_1/n = 30.31%`, `total_B / n = 1.652` (`9/11` `wide_blks`); `k = 2, 3, 4` hit **`77.55%`, `79.83%`, `81.08%` 1-use transcripts** (`total_B / n = 0.936–1.037`).
  Although consumer wall times look `40–66x` faster than `ctrl_dense_bwt_walk`, that speed is a **transcript mirage** (`spelling` stores ~`80–98%` of the decoded block verbatim). Single-interval `top_kgram` first-return maps are **strictly an `Open`-regime (`r/n < 0.21`) repetitive-schema product**, not a dense-corpus replacement for `Segmented`.
- **Q3 (Exact CSR byte identity & disassembly): PASS.** `FlatSpan.dict_bytes - FlatCsr32.dict_bytes == 4 * (|V| - 1)` holds with `0` violations across `564 / 564` checks (`80` synthetic + `484` real blocks across all 4 corpora); all `6` `flat`/`csr32`/`direct64` loops compile with `0` hot-loop `memcpy` calls and pure AVX2 256-bit `%ymm` copies (`ymm = 8, xmm = 0`) for `c32` under `-C target-cpu=native`.

These are **prebuilt consumer and structural witnesses / obstructions**, not online constructor records or decoder adoption claims. Offline build times are reported separately. No `src/` or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Operation:** Exact first-return map of the BWT forward permutation `p = FL` on anchor set `A` containing `orig_ptr`, emitting `F[x] = L[FL[x]]` in exact cyclic order from `orig_ptr` (repeating periodic orbits to length `n`), verified byte-identical to `mibz2::bwt::walk`.
- **Primary sources:** `origin/master` `851055cd` ([`2026-12-01-kgram-4lane-consumer-diagnosis.md`](2026-12-01-kgram-4lane-consumer-diagnosis.md), `bench/text_knee.py` pinned panel `2fed5f184bf66ddaa50c72779a126dafe7811eef`).
- **Frozen pre-data registration:** commit `2b02bc3110684e25e154dfa5d07a957e8e21216d` ([`registration.md`](../../../research/permutation-product-probes/kgram-flat-frontier/registration.md), SHA-256 `935d909c9381d84882660506da20a3e1f84e19c15585642e008401a3b21d5ea1`).
- **Implementation and raw evidence:** commit `2ef74b502a37bff27ec821b2bd14234256ee250c` ([`kgram-flat-frontier`](../../../research/permutation-product-probes/kgram-flat-frontier/), `#![forbid(unsafe_code)]`, `cargo fmt --check` and `cargo clippy -- -D warnings` clean):
  - `src/main.rs`: SHA-256 `d784045e28bc108d64f60417e052b31d8f048bf0a3dd9fa1b9ee08e56149db5a`;
  - `data/baseline.tsv` (Run 2, **ALL 4 CORPORA VALID**): SHA-256 `2b4f9164216bec31cc76b2a71f8f2e53b26f14d62e57ac5e5ab54d33cd648d4d` (`baseline.log` `a153e195...`, per-repeat raw `baseline_repeats.tsv` `6c227a63...`);
  - `data/native.tsv` (Run 2, **ALL 4 CORPORA VALID**): SHA-256 `7c57d525d21f3edcdb8aa146b884d8412b98d69ccb72c511d675193e1712b658` (`native.log` `a905aece...`, per-repeat raw `native_repeats.tsv` `d3acb5b6...`);
  - `data/baseline_run1_partial_void.tsv` (**retained Run 1**, `wikidata` valid, text panel VOID under `loadavg 3.5–4.5`): SHA-256 `92264657272a1b45f152a808d1514688ad069ba665ce2a17a0d62327bfa33f81` (log `50b8f83f...`, repeats `a513047a...`);
  - `data/native_run1_void_contended.tsv` (**retained Run 1 VOID**, `wikidata`/`src_rs`/`repo_json` VOID under `loadavg 3.2–3.6`): SHA-256 `5fd5c5c74a6162acd1791aca17627d4a8816d83fa9ab225dbb619160da4724a2` (log `9f8e01a5...`, repeats `da00e918...`).
- **Corpora (all SHA-256 verified before running):**
  - `wikidata.bz2` (rebuilt from `origin/bench-data` `a0692452` via `bench/wikidata.py`): SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`116` held-out primary blocks, `104,398,845` B);
  - `docs_md-base.bz2` (rebuilt from `2fed5f18` via `bench/text_knee.py`): SHA-256 `ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a` (`13` blocks `>= 1024 B`, `11,469,536` B, `0` Open-admitted);
  - `src_rs-base.bz2` (rebuilt from `2fed5f18`): SHA-256 `dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b` (`10` blocks `>= 1024 B`, `8,174,142` B, `0` Open-admitted);
  - `repo_json-base.bz2` (rebuilt from `2fed5f18`): SHA-256 `d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657` (`11` blocks `>= 1024 B`, `9,459,265` B, `0` Open-admitted).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned to CPU 0 (`taskset -c 0`), 7 interleaved order-reversed repeats, Warm + Cold (64 MiB flush), baseline x86-64 and `-C target-cpu=native`.

## Exactness, disassembly, and validity gates

- **Exactness (`2,100 / 2,100 PASS`, `0` failures):**
  - Synthetic suite: `320 / 320 PASS` (`8` fixtures × `5` anchor masks × `8` layouts, `0xA5` poison prefill);
  - Real blocks: `1,508 / 1,508` (`wikidata`) + `104 / 104` (`docs_md`) + `80 / 80` (`src_rs`) + `88 / 88` (`repo_json`) = `1,780 / 1,780 PASS`.
- **Q3 exact CSR byte identity (`564 / 564 PASS`, `0` violations):** `80` synthetic + `348` Wikidata + `52` `docs_md` + `40` `src_rs` + `44` `repo_json`.
- **Contention validity gate (`max / min <= 1.25` on control in both warm and cold):**
  - Run 2 `baseline` (`loadavg 1.86 -> 1.59`): **4/4 VALID** — `wikidata` `1.0812 / 1.0240`, `docs_md` `1.1322 / 1.0534`, `src_rs` `1.0562 / 1.0525`, `repo_json` `1.0641 / 1.0544`;
  - Run 2 `native` (`loadavg 1.59 -> 1.10`): **4/4 VALID** — `wikidata` `1.0681 / 1.0705`, `docs_md` `1.1501 / 1.0583`, `src_rs` `1.0853 / 1.1408`, `repo_json` `1.0738 / 1.0465`.
- **Disassembly audit (`objdump -d`):**
  - `baseline`: `flat_c16` `345 insns / 0 memcpy / 30 (%rsp) / 8 xmm`; `flat_c32` `351 / 0 / 30 / 16 xmm`; `csr32_c16` `368 / 0 / 32 / 8 xmm`; `csr32_c32` `373 / 0 / 32 / 16 xmm`; `direct64_c16` `302 / 0 / 2 / 8 xmm`; `direct64_c32` `304 / 0 / 2 / 16 xmm`;
  - `native`: `flat_c16` `362 / 0 / 28 / 8 xmm`; `flat_c32` `375 / 0 / 28 / 8 ymm / 0 xmm`; `csr32_c16` `368 / 0 / 35 / 8 xmm`; `csr32_c32` `393 / 0 / 35 / 8 ymm / 0 xmm`; `direct64_c16` `300 / 0 / 2 / 8 xmm`; `direct64_c32` `303 / 0 / 2 / 8 ymm / 0 xmm`.

## Part 1 — Held-out Wikidata (`116` blocks, `104,398,845` B, `116/116` Open-admitted)

### Structural word-length & transcript census

| family | visits (`vis/n`) | distinct `|V|` | mean len (B) | `1 B` | `2..16 B` | `17..32 B` | `33..64 B` | `> 64 B` | `> 16 B` | `> 32 B` | `U_1` (`%vis`, MB, **`U_1/n`**) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open` | 13,525,480 (12.96%) | 107,899 | 7.72 | 81.18% | 12.37% | 1.73% | 2.25% | 2.47% | 6.45% | 4.72% | 0.10% (0.42 MB, **0.40%**) |
| `ref_f4a` | 2,783,499 (2.67%) | 555,717 | 37.51 | 8.12% | 75.13% | 3.37% | 2.66% | 10.72% | 16.75% | 13.38% | 3.64% (6.14 MB, **5.88%**) |
| `top_2gram` | 4,749,592 (4.55%) | 436,958 | 21.98 | 0.00% | 43.68% | 43.13% | 11.05% | 2.14% | 56.32% | 13.19% | 7.37% (14.90 MB, **14.27%**) |
| **`top_3gram`** | **2,832,044 (2.71%)** | **422,682** | **36.86** | **0.00%** | **9.01%** | **49.47%** | **29.01%** | **12.51%** | **90.99%** | **41.51%** | **12.04% (17.72 MB, 16.97%)** |
| `top_4gram` | 1,908,684 (1.83%) | 348,881 | 54.70 | 0.00% | 10.95% | 30.74% | 36.34% | 21.96% | 89.05% | 58.31% | 14.91% (30.43 MB, **29.15% > 25%**) |

### Valid consumer timings (7 interleaved repeats, median `[min..max]` ms, `wide_blks = 0` on all 13 arms)

| arm | `total_B` (MB, `struct`/`dict`) | base warm (`vs flat_c16`) | base cold (`vs flat_c16`) | native warm (`vs flat_c16`) | native cold (`vs flat_c16`) | offline build (s, base / nat) |
|---|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_4lane` | 59.79 (54.11 / 5.68) | 94.54 `[93.80..101.42]` (3.817x) | 132.93 `[131.76..134.92]` (3.428x) | 87.48 `[87.01..92.94]` (3.357x) | 127.15 `[124.57..133.35]` (3.162x) | 2.15 / 2.10 |
| `ref_f4a_orig_4lane` | 52.00 (11.15 / 40.85) | 30.02 `[29.42..30.20]` (1.212x) | 43.64 `[43.42..44.47]` (1.125x) | 29.15 `[27.99..29.90]` (1.119x) | 44.12 `[42.19..52.53]` (1.097x) | 22.73 / 22.60 |
| `top_3gram_flat_c16_1lane` | 36.83 (11.33 / 25.50) | 24.77 `[24.52..26.28]` (1.000x) | 38.78 `[38.63..39.10]` (1.000x) | 26.06 `[25.70..27.20]` (1.000x) | 40.21 `[39.44..41.81]` (1.000x) | 2.03 / 1.98 |
| **`top_3gram_flat_c32_1lane`** | **36.83 (11.33 / 25.50)** | **21.10 `[20.47..21.39]` (0.852x\*)** | **35.24 `[34.97..35.90]` (0.909x\*)** | **21.85 `[21.49..25.80]` (0.839x)** | **36.39 `[35.48..38.61]` (0.905x\*)** | **1.97 / 1.96** |
| `top_3gram_csr32_c16_1lane` | **35.13** (11.33 / 23.81) | 30.49 `[29.97..30.63]` (1.231x) | 42.80 `[42.08..48.47]` (1.104x) | 24.82 `[23.66..25.58]` (0.952x\*) | 37.62 `[36.78..39.36]` (0.936x\*) | 2.00 / 1.96 |
| **`top_3gram_csr32_c32_1lane`** | **35.14** (11.33 / 23.81) | 25.34 `[24.78..25.65]` (1.023x) | 37.93 `[37.33..38.91]` (0.978x) | **23.35 `[23.03..24.13]` (0.896x\*)** | **37.51 `[35.48..39.02]` (0.933x\*)** | 1.95 / 1.95 |
| `top_3gram_direct64_c16_1lane` | 44.77 (22.66 / 22.12) | 24.28 `[24.11..24.76]` (0.980x) | 48.59 `[48.25..49.28]` (1.253x) | 25.62 `[24.86..26.83]` (0.983x) | 50.26 `[48.64..53.15]` (1.250x) | 1.94 / 1.99 |
| `top_3gram_direct64_c32_1lane` | 44.77 (22.66 / 22.12) | 21.14 `[20.71..31.72]` (0.853x) | 45.59 `[45.00..47.49]` (1.176x) | 21.56 `[21.19..23.01]` (0.827x\*) | 47.25 `[46.08..50.16]` (1.175x) | 3.33 / 2.13 |
| `top_4gram_flat_c16_1lane` | 44.88 (7.63 / 37.25) | 20.82 `[20.38..21.10]` (0.840x\*) | 31.17 `[31.01..33.95]` (0.804x\*) | 21.46 `[21.12..22.53]` (0.824x\*) | 32.98 `[31.56..34.20]` (0.820x\*) | 2.83 / 2.29 |
| `top_4gram_csr32_c32_1lane` | 43.49 (7.63 / 35.86) | 19.51 `[18.90..19.66]` (0.788x\*) | 29.90 `[29.74..34.15]` (0.771x\*) | 17.83 `[17.43..18.69]` (0.684x\*) | 28.78 `[28.21..29.64]` (0.716x\*) | 2.14 / 2.07 |
| `top_4gram_direct64_c32_1lane` | 49.73 (15.27 / 34.46) | 16.08 `[15.71..16.59]` (0.649x\*) | 31.95 `[31.47..36.76]` (0.824x\*) | 16.18 `[15.63..17.37]` (0.621x\*) | 32.04 `[31.84..33.39]` (0.797x\*) | 2.07 / 2.09 |
| `top_2gram_csr32_c32_1lane` | 39.04 (19.00 / 20.04) | 38.98 `[38.83..43.12]` (1.574x) | 60.08 `[59.49..72.89]` (1.550x) | 37.55 `[36.48..38.36]` (1.441x) | 59.81 `[58.07..61.00]` (1.488x) | 1.89 / 1.84 |
| `top_2gram_inline32_4lane` | 48.73 (19.01 / 29.72) | 37.98 `[37.75..47.86]` (1.533x) | 59.94 `[58.98..64.30]` (1.546x) | 36.24 `[35.01..37.58]` (1.391x) | 58.47 `[58.26..62.21]` (1.454x) | 2.28 / 1.96 |

*(\* indicates zero `min..max` repeat overlap against `top_3gram_flat_c16_1lane`; decimal MB = `10^6` B.)*

## Part 2 — Cross-corpus generality falsifier (`docs_md`, `src_rs`, `repo_json`, all `VALID`)

### Structural compactness and transcript check (`0 / 34` blocks Open-admitted)

| corpus (`blks`, `n` MB) | family | visits (`vis/n`) | distinct `|V|` | mean len | `1 B` | `> 16 B` | **`U_1/n`** (`<=25%`?) | `csr32_c32` `total_B` (MB, **`tot/n`** `<=0.60`?) | `wide_blks` | Q2 verdict |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `docs_md` (`13`, `11.47`) | `top_1gram` | 1,590,199 (13.86%) | 375,504 | 7.21 B | 2.22% | 4.42% | **28.12% (FAIL)** | 15.90 (**1.386 FAIL**) | 7 | FAIL |
| `docs_md` (`13`, `11.47`) | `top_2gram` | 220,873 (1.93%) | 154,518 | 51.93 B | 0.00% | 63.27% | **89.81% (FAIL)** | 11.99 (**1.046 FAIL**) | 0 | FAIL (transcript) |
| `docs_md` (`13`, `11.47`) | `top_3gram` | 99,204 (0.86%) | 90,538 | 115.62 B | 0.00% | 85.72% | **97.92% (FAIL)** | 12.06 (**1.051 FAIL**) | 0 | FAIL (transcript) |
| `docs_md` (`13`, `11.47`) | `top_4gram` | 78,034 (0.68%) | 73,111 | 146.98 B | 0.00% | 92.73% | **98.25% (FAIL)** | 11.93 (**1.040 FAIL**) | 0 | FAIL (transcript) |
| `src_rs` (`10`, `8.17`) | `top_1gram` | 1,687,820 (20.65%) | 234,760 | 4.84 B | 34.29% | 4.18% | **26.28% (FAIL)** | 17.29 (**2.116 FAIL**) | 9 | FAIL |
| `src_rs` (`10`, `8.17`) | `top_2gram` | 578,704 (7.08%) | 129,330 | 14.12 B | 66.61% | 22.94% | **76.63% (FAIL)** | 9.59 (**1.173 FAIL**) | 0 | FAIL (transcript) |
| `src_rs` (`10`, `8.17`) | `top_3gram` | 385,462 (4.72%) | 129,312 | 21.21 B | 49.87% | 35.82% | **78.01% (FAIL)** | 8.94 (**1.094 FAIL**) | 0 | FAIL (transcript) |
| `src_rs` (`10`, `8.17`) | `top_4gram` | 192,238 (2.35%) | 128,510 | 42.52 B | 0.07% | 73.79% | **79.40% (FAIL)** | 8.30 (**1.015 FAIL**) | 0 | FAIL (transcript) |
| `repo_json` (`11`, `9.46`) | `top_1gram` | 1,482,020 (15.67%) | 246,535 | 6.38 B | 31.89% | 6.64% | **30.31% (FAIL)** | 15.62 (**1.652 FAIL**) | 9 | FAIL |
| `repo_json` (`11`, `9.46`) | `top_2gram` | 472,611 (5.00%) | 74,621 | 20.01 B | 60.27% | 20.41% | **77.55% (FAIL)** | 9.81 (**1.037 FAIL**) | 0 | FAIL (transcript) |
| `repo_json` (`11`, `9.46`) | `top_3gram` | 285,119 (3.01%) | 67,794 | 33.18 B | 42.62% | 32.60% | **79.83% (FAIL)** | 9.24 (**0.977 FAIL**) | 0 | FAIL (transcript) |
| `repo_json` (`11`, `9.46`) | `top_4gram` | 161,973 (1.71%) | 67,940 | 58.40 B | 0.00% | 58.71% | **81.08% (FAIL)** | 8.85 (**0.936 FAIL**) | 0 | FAIL (transcript) |

### Reference consumer timings on the cross-corpus panel (valid medians, ms; **do not interpret transcript arms as compact witnesses**)

| corpus | `ctrl_dense_bwt_walk` (base w/c, nat w/c) | `ctrl_open_fwd_4lane` (base w/c, nat w/c) | `top_1gram_csr32_c32` (base w/c, nat w/c) | `top_3gram_csr32_c32` (base w/c, nat w/c; 78–98% transcript) |
|---|---:|---:|---:|---:|
| `docs_md` | 197.83 / 261.86; 199.53 / 269.15 | 49.92 / 73.28; 50.57 / 75.15 | 20.56 / 32.37; 20.31 / 31.47 | 3.00 / 4.85; 2.82 / 4.60 |
| `src_rs` | 129.90 / 177.97; 129.99 / 180.50 | 29.81 / 44.56; 29.00 / 43.55 | 24.99 / 37.05; 25.59 / 37.19 | 5.28 / 9.74; 5.01 / 9.32 |
| `repo_json` | 123.19 / 165.70; 125.49 / 169.93 | 29.68 / 45.01; 29.19 / 45.35 | 15.19 / 23.49; 15.43 / 24.29 | 3.21 / 4.33; 2.86 / 4.02 |

## Key mechanisms established and honest caveats

1. **32-byte chunk copy (`c32`) — not CSR directory compression — drives the next 1-lane `top_3gram` breakthrough:** On Wikidata (`90.99% > 16 B`, `78.48%` in `17..=64 B`), switching `FlatSpan` from 16B to 32B chunks (`top_3gram_flat_c32_1lane`) cuts wall time by `-14.8..-16.1%` warm (`21.10–21.85 ms`, `0.223–0.250x` `ctrl4`, `0.703–0.750x` `F4a`) and `-9.1..-9.5%` cold (`35.24–36.39 ms`, clearing `< 38 ms` on both builds, `0.265–0.286x` `ctrl4`, `0.807–0.825x` `F4a`) at `+1,856 B` (`+0.005%`, `36.83 MB`). By contrast, `FlatCsr32` saves `1.69 MB` (`35.14 MB`, `-4.59%`, Q3 identity exact on `564/564` blocks) and wins on `-C target-cpu=native` (`23.35 / 37.51 ms`), but regresses on baseline x86-64 (`csr32_c16`: `+23.1%` warm) and trails `flat_c32` on both builds because two bounds-checked `u32` offset loads + subtraction cost more than one packed `u64` span load.
2. **Exact `k`-gram optimality boundary on Wikidata (`k = 3`):** On held-out Wikidata, `k = 2 -> 3 -> 4` traces a clean U-shaped footprint curve (`39.04 -> 35.14 -> 43.49 MB` under `FlatCsr32`) with `U_1 / n = 14.27% -> 16.97% -> 29.15%`, proving `k = 3` is the exact unique non-transcript minimum-size order before the `k = 4` transcript cliff.
3. **Hard cross-corpus scope boundary (`Open`-regime only):** On dense non-Open corpora (`docs_md`, `src_rs`, `repo_json`, `0/34` blocks Open-admitted), **no single `k`-gram interval (`k = 1..4`) stays non-transcript**: `k = 1` already sits at `U_1/n = 26.3–30.3%` and `total_B / n = 1.39–2.12`, while `k >= 2` degenerates into `76.6–98.2%` one-use transcripts (`total_B / n ≈ 0.94–1.17`). Any online constructor for `top_3gram_flat_c32_1lane` must remain strictly gated to low-`r/n` repetitive blocks (`r/n < 0.21`), never dense prose or code.
4. **Honest caveats:** Prebuilt consumer and structural evidence on the 2-vCPU Haswell VM only; not an online constructor record, not a current decoder price, and not i9-10900K evidence. Strict C2 verdicts on Q1a, Q1b, and Q2 are preserved unchanged; `top_3gram_flat_c32_1lane`'s `+1,856 B` pad delta and single `0.095 ms` native warm repeat overlap are reported transparently.

## Smallest distinct next questions

1. **For `permutation-constructor-golf`:** Target **`top_3gram_flat_c32_1lane`** (`36.83 MB`, `21.10–21.85 ms` warm, `35.24–36.39 ms` cold — `4.0–4.5x` faster warm and `3.5–3.8x` faster cold than shipped 4-lane Open, `29%` smaller and `18–30%` faster than 4-lane RePair `F4a`, zero RePair pass, zero 4-lane split, zero `inline16` table), strictly gated to `Open`-regime (`r/n < 0.21`) blocks as established by Q2's cross-corpus boundary. Establish the first exact online constructor baseline for `A = I(top_3gram) U {orig_ptr}` (`edges: Vec<u32>`, `spans: Vec<u64>`, `spelling: Vec<u8>`) directly from `L`-runs / `OutQ` without full row chasing.
2. **For `permutation-atlas-valuation`:** Audit and import `top_3gram_flat_c32_1lane` (`36.83 MB`, `21.10–21.85 ms` warm, `35.24–36.39 ms` cold), `top_3gram_csr32_c32_1lane` (`35.14 MB`, `23.35 / 37.51 ms` native), the scoped `k = 4` Wikidata transcript-wall obstruction (`U_1/n = 29.15%`), and the scoped cross-corpus transcript-wall obstruction (`docs_md` / `src_rs` / `repo_json`, `0/12` pass), using archived per-repeat TSVs (`baseline_repeats.tsv`, `native_repeats.tsv`).
3. **For `permutation-product-discovery`:** Now that single-interval `k`-gram return maps are mapped completely across `k = 1..4` and 4 corpora (`wikidata`, `docs_md`, `src_rs`, `repo_json`), pivot away from single-interval `k`-gram variants to a genuinely distinct mathematical family on dense non-Open (`r/n >= 0.21`) or generic finite permutations — e.g., testing near-Monge contiguous partition structure (`arXiv:2611.34733v1`) or piecewise-linear rank-corrected boundary lookup (`arXiv:2611.32049v1`) on real BWT `LF`/`FL` run arrays.
