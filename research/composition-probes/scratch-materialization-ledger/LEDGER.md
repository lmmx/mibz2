# Scratch-Materialization Ledger (v0.5.38 / `d870a2a5`)

All active buffers measured across `Plan -> Finish` and inside `Plan` on:
- **Wikidata** (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): 431 blocks total (`program`: **233**, `fallback_runs`: 150, `fallback_mtf`: 48), 209,700,196 B decoded.
- **Distinct cold** (`c00.bz2`, first 436 blocks of `origin/bench-data` `prefix/wikidata-20261214/c00.bin`): 436 blocks total (`program`: **342**, `fallback_runs`: 71, `fallback_mtf`: 23), 324,900,000 B decoded.
- **Guard corpora** (`bzip2 -9`, deterministic): `text` (4 `fallback_runs`), `random` (3 `fallback_mtf`), `records` (3 `fallback_runs`), `runs` (1 `fallback_runs`), `pattern` (1 `settled`). None enter `Program`, verifying fallback paths remain untouched.

> **Capacity vs active working set:** `Vec::capacity()` measures virtual/heap high-water mark (not DRAM traffic). Only actually written/read 64 B cache lines (`written_lines`, `live_lines`, `DLmr`, `DLmw`) and live bytes across concurrent workers enter the traffic and L3-cliff model.

## 1. Per-Open-Block Materialization Inventory (Baseline `D0` / `T0`)

Mean values per Open (`program`) block from `census.jsonl` (produced by `apply_census.py` + `analyze_census.py`, byte-exact vs `mibz2::decode`):

| Buffer | Lifetime | Wikidata cap (KiB) | Wikidata used (KiB) | Wikidata lines | `c00` cap (KiB) | `c00` used (KiB) | `c00` lines | Notes |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `Buffer.pre` (page tape) | `Plan -> Finish` | 865.6 | 277.8 (`used_pages`: 247.6, `u16`: 222.7) | 3,610.0 written (62.8 OS pages) | 877.5 | 545.3 (`used_pages`: 432.9, `u16`: 408.4) | 6,587.6 written (109.2 OS pages) | `slackP`: 47.7 (`wk`), 48.6 (`c00`); 96 fixed segments; `rep stosb` fill MUST stay (A2 `#4114`) |
| `Program.next_page` | `Plan -> Finish` | 1.99 | 0.97 | ~16 | 2.00 | 1.69 | ~28 | Negligible |
| `Program.slots` (`[u8; 16]`) | `Plan -> Finish` | 63.7 | 26.7 | (in `D0`: 944.2) | 120.3 | 47.9 | (in `D0`: 1,074.6) | Includes 256 literal slots = 4,096 B; `D=1,449.7` (`wk`), `2,810.9` (`c00`) |
| `Program.widths` (`u8`) | `Plan -> Finish` | 4.0 | 1.7 | (in `D0`) | 7.5 | 3.0 | (in `D0`) | Includes 256 literal widths = 256 B |
| `Program.long` (`u8` pool) | `Plan -> Finish` | 149.8 | 35.1 | (in `D0`) | 120.7 | 20.5 | (in `D0`) | `sLong`: 294.2 (`wk`), 305.4 (`c00`); `rle_added_long_B`: 6,509 B (`wk`), 1,432 B (`c00`) |
| **`D0` dict total** | `Plan -> Finish` | **217.5** | **63.40** | **944.2 live** | **248.5** | **71.44** | **1,074.6 live** | Dead words: **2 (0.14%) / 265 B long** (`wk`), **1 (0.04%) / 117 B long** (`c00`) |
| `D5a` dict (`offs:u32`+`pool:u8`+16 B pad) | `Plan -> Finish` | — | **47.88** (`offs`: 6.67, `pool`: 41.21) | **767.0 live** (**-177.2 L, -24.5%**) | — | **45.43** (`offs`: 11.98, `pool`: 33.45) | **727.9 live** (**-346.7 L, -36.4%**) | Strictly smaller on **233/233** (`wk`, -6.65 to -30.71 KiB) and **342/342** (`c00`, -15.80 to -38.86 KiB) |
| `ranks.strips` (`[u32; 3]`, 12 B) | `Plan` only | 617.8 | 37.9 (`ns`=3,238) | ~607 | 615.0 | 37.3 (`ns`=3,185) | ~597 | `Strip8` (20/18/18/8) fits **100.00%** on both (`max_f=899,983`, `max_t=15,171`, `max_w=32,050`) |
| `edges` (`u32` links) | `Plan` only | 1,330.5 | 857.1 (need 442.1) | — | 1,443.9 | 935.4 (need 808.7) | — | 3 B / 18 b links already STOP (`dead-ends.tsv:278`) |
| `ranks.lit` / `ranks.one` | `Plan` only | — | 26.0 | ~416 | — | 44.6 | ~714 | Transient; small |
| `outq` (`s.rle`, 2 KiB chunks) | `Plan` only | — | 343.8 | — | — | 544.3 | — | `tail_waste`: 122.8 KiB (`wk`, 35.7%), 139.9 KiB (`c00`, 25.7%); `ovf`: 0 B; `OutQ32`/chunk shrink STOP (`dead-ends.tsv:32,73`) |
| `outq` `cuts` / `next` | `Plan` only | — | 2.45 / 10.81 | — | — | 5.42 / 10.76 | — | Tiny |
| `rle_meta` (`aa`/`suf`/`int`) | `Plan` only | — | ~3.5 KiB (179.5/57.4/1.7) | ~56 | — | ~4.3 KiB (211.2/82.1/1.3) | ~69 | Tiny |

Fallback blocks (`Buffer.pre` / `Buffer.runs` non-`program`):
- `wikidata`: `fb_pre` = 0.01 MiB active (cap 167.91 MiB), `fb_runs` = 0.00 MiB.
- `c00`: `fb_pre` = 16.31 MiB active (cap 80.68 MiB), `fb_runs` = 0.01 MiB.
- `text`: `fb_pre` = 3.11 MiB (cap 3.43), `fb_runs` = 0.47 MiB. `random`: 1.91 / 0.00 MiB. `records`: 2.24 / 0.08 MiB. `runs`: 0.11 / 0.17 MiB. `pattern`: 0.79 / 0.00 MiB (`settled`).

## 2. Dynamic Token & Word-Length Distributions

| Corpus | `m` codes | Lit `0..256` | `<128` | `256..511` | `512..1023` | `1k..2k` | `2k..4k` | `4k+` | `max_code` | `streak` | `adj_eq` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` | 26,567,581 | 81.6% | 81.6% | 3.4% | 6.2% | 8.0% | 0.9% | 0.00% | 3,623 | 8.80 | 3.79% |
| `c00` | 71,519,356 | 76.0% | 76.0% | 2.3% | 4.1% | 9.4% | 8.1% | 0.06% | 4,761 | 5.97 | 3.34% |

Dictionary word lengths:
- `wikidata`: static `<=7`: **60.3%**, `8..16`: **18.1%**, `>16`: **20.3%**; dynamic non-lit `<=7`: **49.3%**, `8..16`: **15.8%**, `LONG`: **34.9%**; `max_word_len`: 8,693.
- `c00`: static `<=7`: **68.3%**, `8..16`: **19.6%**, `>16`: **10.9%**; dynamic non-lit `<=7`: **62.7%**, `8..16`: **17.5%**, `LONG`: **19.7%**; `max_word_len`: 2,048.

> **Why `D2` (`u64` inline-7) fails:** On `wikidata`, the dynamic non-literal split `<=7` vs `>=8` is **49.3% / 50.7%** — a maximum-entropy coin flip! Splitting `8..16` onto the `LONG` branch adds `+1.25M` (`wk`) / `+4.58M` (`c00`) branch mispredicts.

## 3. Page-Tape Encodings Measured (KiB/block, ratio vs `u16`)

| Corpus | `u16` | `m32h8` (`T1_32`) | `m32n4` (`T2_32`) | `m16h8` (`T1_16`) | `uleb128` (`T3`) | `esc3` | `esc2h` | `h0` (entropy floor) | `h0d` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `wikidata` | 222.7 (1.000) | 146.0 (0.656) | 136.5 (0.613) | 145.9 (0.655) | 131.9 (0.592) | 152.4 (0.684) | 148.6 (0.667) | 90.3 (0.406) | 128.8 (0.578) |
| `c00` | 408.4 (1.000) | 279.0 (0.683) | 256.3 (0.627) | 278.9 (0.683) | 253.3 (0.620) | 302.3 (0.740) | 297.5 (0.728) | 181.8 (0.445) | 244.3 (0.598) |

## 4. Complete Candidate Table & Deterministic Callgrind Verdicts

Proxy unit: `U = Ir/4 + (D1mr + D1mw)*3 + (DLmr + DLmw)*22 + Bcm*14` (`--I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64`).

| ID | Candidate | Footprint delta / blk (`wk` / `c00`) | Evidence (Callgrind `LL=2MiB` or census) | Ceiling vs Cost (cyc/233 `wk`) | Verdict |
| --- | --- | --- | --- | --- | --- |
| **`D5a` (zero-copy + fixed-16 store)** | Uniform `0..256` + `256..` flat `offs: Vec<u32>` + `pool: Vec<u8>` + 16 B pad, produced directly in `seal_compact`, edited in `interval_rle::edited_length_d5`, swapped into `Program`, spelled by `spell_d5_avx2` | **-15.52 KiB (-177.2 L)** / **-26.00 KiB (-346.7 L)** | Whole-call `e2e_wikidata_d5z2` vs `base`: **`U -1.9M`**, `D1mr -531k`, `DLmr -2.5k`, **`DLmw -76.0k (-19.45 MB x4)`**, `Bcm -131k`. `spell_d5_avx2` vs shipped `spell_inline_long_avx2` strictly wins on `wk` & `c00` (see `README.md`). | Positive **before** shared-L3-cliff saving; +10–19 MB/x4 L3-cliff read savings on top | **#1 VIABLE (SURVIVOR)** |
| `D5a` (capture-conv) | Same layout, converted in `Program::capture` (`d5a.patch`) | -15.52 KiB / -26.00 KiB | `e2e_wikidata_d5`: `U +12.5M`, `DLmw +115.7k`; `e2e_c00_d5`: `U +37.1M`, `DLmw +266.8k`. `Program::capture` alone burned `Ir +30.1M` / `+82.0M`, `Bcm +272k` / `+579k`. | Dominated by conversion | **STOP** (superseded by zero-copy) |
| `S1` (`Strip8`) | Pack `ranks.strips` 12 B -> 8 B (`from:20, to:18, w:18, c:8`) with fallback | -12.65 KiB / -12.45 KiB (100.00% fit) | Census exact on 233/233 + 342/342 (`max_f=899,983`, `max_t=15,171`, `max_w=32,050`). | Saved 1.6M (hi 3.0M) vs est 0.5M -> **NET +1.1M** | **#2 SMALL SURVIVOR (deferred — overlaps `b2v9` `#4106`)** |
| `T1_32` (`m32h8`) | 32-code mask + low32 + high_k | -76.7 KiB / -129.4 KiB | `wk_enc_t1_lut`: `Ir +32.9M`, `D1mw -281k`, `Bcm +127k`. `wk_dec_t1_d0`: `Ir +36.3M`, `DLmr -291k`, `Bcm +169k`. | Saved 9.8M (hi 18.9M) vs cost 21.4M -> **NET -11.7M** | **STOP** |
| `T1_16` (`m16h8`) | 16-code mask + low16 + high_k | -76.8 KiB / -129.5 KiB | `wk_v2_enc_t1_16`: `Ir +42.6M`, `D1mw -282k`, `Bcm +35k` (`U 27.7M -> 38.1M`). `wk_v2_dec_t1_16_d0`: `Ir +36.3M`, `D1mr -412k`, `DLmr -291k`, `Bcm +169k`. | Saved 9.8M (hi 18.9M) vs cost 22.6M -> **NET -12.8M** | **STOP** |
| `T2_32` (`m32n4`) | 32-code mask + low32 + 4-bit high nibbles | -86.2 KiB / -152.1 KiB | `wk_enc_t2_lut`: `Ir +68.1M`, `D1mw -324k`, **`Bcm +1.255M`**. | Saved 11.1M (hi 21.6M) vs cost 47.4M -> **NET -36.2M** | **STOP** |
| `T3` (`uleb128`) | Variable-length ULEB128 tape | -90.8 KiB / -155.1 KiB | Only 4.6 KiB (`wk`) / 3.0 KiB (`c00`) smaller than `T2`, branchy scalar encode `+88.75 ms` (`wk`), `+164.15 ms` (`c00`). | Worse than `T2` | **STOP** |
| `T4` (`esc3`/`esc2h`) | Rare byte-escape tape | -70.3 to -74.1 KiB (`wk`) | Strictly larger than `T1_32` and requires serial escape decoding. | Dominated by `T1_32` | **STOP** |
| `T5`/`T6` (tape slack / drop fill) | Trim `slackP` / remove `rep stosb` fill | 30–48 KiB virtual/slack | Overlaps A2 (`#4114`, `+160 MB` reads, `+0.44%` slower) & `stage-pools-v2`. | A2 parked | **EXCLUDED / PRIOR STOP** |
| `D1` (strip `0..256` alone) | Drop literal entries `0..256` from `slots`/`widths` | -4.25 KiB / -4.25 KiB (**0 read lines saved**: `944 -> 944`, `1,075 -> 1,075`) | Census exact: active read-line count unchanged because literals still branch/skip in spell. | 0 active lines saved standalone | **STOP standalone** (folded into `D5a` uniformly) |
| `D2` (`u64` inline-7) | 8 B slot (`len <= 7` inline, `>= 8` in `long`) | -14.06 KiB / -22.89 KiB | `wk_dec_t0_d2`: **`Bcm +1.25M`** (`DLmr -41.7k`); `c00_dec_t0_d2`: **`Bcm +4.58M`** (`DLmr -111.2k`). Coin-flip 49.3%/50.7% branch on `wk`. | Branch cost 20–28× cache saving | **STOP** |
| `D5_bl` (flat pool, no `len <= 16` fast path) | `offs`/`pool` byte-loop/branchless without fixed-16 store | -16.79 KiB / -27.28 KiB | `wk_v3_d5bl`: `U 158.8M -> 193.7M`; `c00_v3_d5bl`: `U 398.2M -> 557.7M`. | Severe CPU regression | **STOP** |
| `D6` (dead-word pruning) | Prune unreferenced dict words | 265 B long / 117 B long (0.14% / 0.04% dead) | Census exact across 233 + 342 blocks. | ~0 B | **STOP** |
| `D3`/`D4`/`D7`/`D8`/`D9` | Alternative inline widths / merged backing | `D3` 49.06, `D4` 45.36, `D6(12B)` 54.81, `D7(15B)` 57.96, `D8(4B)` 46.39, `D9` 58.86 KiB (`wk`) | `D3`/`D4` share `D5a`'s pool benefit or `D2`'s split-branch penalty; `D7`/`D9` barely beat `D0` (63.4 KiB); `D5a` is already the simplest uniform branchless layout. | Dominated by `D5a` | **STOP** |
| `S4` (`edges` 3 B/18 b) | Narrow link encoding | — | Prior STOP (`dead-ends.tsv:278`, `wired-link-encoding`). | Prior STOP | **PRIOR STOP** |
| `S5` (`outq` `OutQ32`/chunk shrink) | Shrink `outq` below `1008/1024` | `tail_waste`: 122.8 / 139.9 KiB | Prior STOPs (`dead-ends.tsv:32,73`). | Prior STOP | **PRIOR STOP** |
| `S2`/`S3`/`S6`/`S7` | `lit_one`, `rle_meta`, `syms`, rematerialize at `Finish` | `lit_one` 26 KiB, `rle_meta` 3.5 KiB, `next_page` 1 KiB | Small transient buffers; rematerializing dict at `Finish` duplicates `seal_compact` work (cf. `#3987`, `revisit-copy-tour`). | Net negative or negligible | **STOP** |

## 5. Key Structural Discovery: Default Feature Flag
`Cargo.toml:269` enables `spell-inline-long` via `worker-kernel-stack` (included in `default`). Shipped `v0.5.38` executes `spell_program_page` -> `spell_codes_fast` -> `spell_inline_long_avx2` (`src/open/out_tail_tour.rs`), which performs uniform `slots[w]`/`widths[w]` lookups for **all** codes including the 81.6% (`wk`) / 76.0% (`c00`) single-byte literals `0..256`. That is why `D5a` keeps `0..256` uniformly in `offs`/`pool` (1,280 B vs 4,352 B in `D0`, **21 lines vs 68 lines**), eliminating the literal branch altogether while beating shipped `spell_inline_long_avx2` on `Ir`, `D1mr`, `DLmr`, `DLmw`, and `Bcm` simultaneously.
