# Pass-1 Bitmap-Gated and Word-Header-Gated Multi-Literal MTF (`explore--mtf-bitmap-gated-pair`)

- **Date:** 2026-12-23
- **Claim:** `explore--mtf-bitmap-gated-pair` (session `3d913105b1c3`, mechanism `pass1-gt16-gated-pair-mtf`)
- **Base:** `origin/master` `0164e72d` (`v0.5.35` default: `atlas-elim-bm8`, `atlas-magic-avx2`, `atlas-settle-v6`, `out-scratch-flat`, `par-fused`, `retained-ranks`, `worker-kernel-stack`)
- **Host:** 4-vCPU `Intel(R) Xeon(R) CPU @ 2.00GHz` (family 6 model 85, Skylake-SP, single Port-5 shuffle unit matching Comet Lake i9-10900K). VM screening only; no i9 dispatch under this claim.
- **Corpora:** `wikidata.bz2` (431 blocks, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), `c00.bz2` (436 distinct blocks from `prefix/wikidata-20261214/c00.bin`), `w00.blocks.bz2` (Callgrind), and `synthetic` (218 edge/refusal cases).
- **Harness & raw outputs:** `research/explorations/mtf-bitmap-gated-pair/` (`PLAN.md` frozen at `39571e2a6` / `7be26a79a` / `1b222cbfa` before each timing round; `mtf-screen/src/{arms,r3,main}.rs`; `results/`).
- **Verdict:** **STOP.** No arm clears the frozen `0.94` KEEP gate (or even beats `A_verbatim`) in clean `jcc32` timing on both corpora. No `src/` change.

## Why this target

On `0.5.35`, the Callgrind `decode-1t` front-half profile (excluding 1T runt-shrink `memset`) puts `src/runs.rs::front_avx2_u8` at the top of the front half:

| Stage (`0.5.35` `decode-1t`) | `wikidata.bz2` (non-memset 2,509M Ir) | `c00-100.bz2` (non-memset 1,489M Ir) |
|---|---:|---:|
| `front_avx2_u8` (MTF+RLE2) | **438.0M Ir (17.5%)** | **278.1M Ir (18.7%)** |
| `construct_first_slot8` (Pass 1) | 401.4M Ir (16.0%) | 208.9M Ir (14.0%) |
| `read_item_compact_with_scratch` (Huffman) | 332.0M Ir (13.2%) | 197.8M Ir (13.3%) |
| `induced_out_scratch_flat_with` (Induction) | 424.6M Ir (16.9%) | 150.2M Ir (10.1%) |
| `wire_fwd_edges` (Wiring) | 66.2M Ir (2.6%) | 33.1M Ir (2.2%) |

Prior attempts branched per literal (`dead-ends.tsv:58`, +10–18%) or per pair (`B2_PAIR16`, `1.40–1.46x`), or spilled L1d with a 31.7 KiB `PAIR32` table (`findings.tsv:8`). Here we tested moving `s <= 16` / `s <= 32` classification to **bitmap stretches** (Round 1) or **whole-word AVX2 headers** (`vpmaxub` + `vpsubusb` + `vptest`, zero extra bitmap Vec, Rounds 2–3b), driving **L1d-resident** tables (`STEPS16` = 256 B; `COMP16_4K` = 4,096 B exact, single 4 KiB page, `-0x220` disp folded straight into `vpshufb`).

## Pre-timing census

**Symbol / literal distributions (`wikidata` / `c00` distinct):**
- `s <= 16`: 84.83% / 83.31%; `s <= 32`: 98.48% / 98.27%; `s == 2`: 14.53% / 17.18%.
- `w == 1` (`zeros_after == 0`): 71.67% / 70.89%.
- `lt16` stretches `>= 4`: 74.8% (mean 7.56) / 71.9% (mean 6.82).

**Chunk-level granularity census (`mtf_gran`, `wikidata` / `c00`):**

| Granularity | `ok16%` | `ok16L%` | `pairL%` | `flip16%` | `ok32%` | `ok32L%` |
|---:|---:|---:|---:|---:|---:|---:|
| 64 B | 16.49% / 17.11% | 16.21% / 13.82% | 16.01% / 13.62% | **10.70% / 8.26%** | 75.47% / 71.58% | 80.75% / 73.06% |
| 32 B | 24.39% / 23.60% | 22.95% / 19.55% | 22.33% / 18.99% | 15.82% / 12.99% | 83.60% / 80.70% | 87.31% / 81.77% |
| 16 B | 37.31% / 34.78% | 34.33% / 29.83% | 32.48% / 28.21% | 25.81% / 22.37% | 89.74% / 87.79% | 91.93% / 88.27% |
| 8 B | 53.94% / 50.34% | 50.02% / 44.86% | 44.86% / 40.31% | 34.05% / 31.54% | 93.94% / 92.75% | 94.98% / 92.76% |

*(At 64 B, 16.49% / 17.11% of lit-words have both 32 B halves `<= 16`, and 15.79% / 12.98% have exactly one half `<= 16`.)*

## Exactness

Every arm in every round matched `A_verbatim` bit-for-bit on return value, `runs`, `counts`, `len`, `trusted`, and `injective` on all `synthetic` (218), `wikidata.bz2` (431), and `c00.bz2` (436) blocks in both `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds before timing (19,530 checks in Round 1, 19,530 in Round 2, 21,700 in Round 3, 19,530 in Round 3b).

## Round 1 — Pass-1 bitmap stretches (`results/callgrind-jcc32-w00.tsv`, `results/time-*.txt`)

| Arm | `Ir` (w00) | `Dr` | `Dw` | `D1mr` | `Bc` | `Bcm` | `jcc32` WD | `jcc32` `c00` | `default` WD* | `default` `c00`* |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `A_verbatim` | 35.95M | 6.57M | 4.09M | 78.9k | 4.13M | 91.6k | 1.0000 (61.6ms) | 1.0000 (358.4ms) | 1.0000 (87.1ms) | 1.0000 (211.8ms) |
| `M1_word32` | **32.74M** | 6.58M | 4.11M | 83.2k | **3.24M** | 101.6k | **0.9891** (11/15) | 1.0066 (7/15) | 1.0119 | 0.9942 |
| `M2_stretch16` | 36.40M | 4.78M | 5.04M | 83.2k | 4.46M | **304.6k** | 1.2842 | 1.3645 | 1.1392 | 1.1742 |
| `M3a_pair16_stretch` | 38.79M | 6.35M | 5.43M | 96.7k | 4.46M | **307.6k** | 1.3832 | 1.4440 | 1.2050 | 1.3397 |
| `M3b_pair16_pure_w1` | 36.58M | 6.32M | 4.64M | 100.2k | 3.45M | **478.7k** | 1.8093 | 2.0099 | 1.6884 | 1.9534 |
| `M4_word16` | 37.74M | 8.04M | 5.17M | **103.0k** | 3.99M | 95.6k | 1.1252 | 1.1598 | 1.0573 | 1.0596 |
| `M4b_word16_single` | 46.59M | 11.13M | 6.16M | 83.6k | 3.99M | 95.4k | 1.2800 | 1.3463 | 1.1942 | 1.2044 |
| `M5_eq2_pure` | 43.00M | 6.53M | 4.07M | 83.2k | 5.29M | 98.9k | 1.1504 | 1.1610 | 1.2953 | 1.3934 |
| `M6_v3b_ctrl` | 35.97M | 5.41M | 4.09M | 78.9k | 4.13M | 91.6k | 1.0420 | 1.0817 | 0.9544 | 1.0014 |

*\*Round 1 `default` and `jcc32 c00` had wide `min_r/max_r` from sibling VM contention.*

**Two bugs caught by `objdump` + Callgrind in Round 1:**
1. `#[repr(C, align(64))]` on `struct Mask16([u8; 16])` padded every element to 64 B (`STEPS16` = 1,024 B instead of 256 B; `COMP16` = 17,472 B instead of 4,368 B), causing `+17.8k..+24.1k D1mr` in `M3a`/`M3b`/`M4`.
2. Inlining `pass1` + `second()` + `gtp` + a second Pass-2 loop caused LLVM to spill `f1` and `spw` in `M2`–`M4b`.
3. Stretch-based loops (`M2`, `M3a`, `M3b`) blew up `Bcm` `3.33×–5.23×` (`304.6k–478.7k` vs `91.6k`) by transferring unpredictable `s <= 16` / `w == 1` transitions into loop exits.

## Round 2 — Fixed 16 B `Mask16` + 4,096 B `COMP16_4K` + inline word header (`results/r2-*.{tsv,txt}`)

Fixed `Mask16` to `#[repr(transparent)]` (16 B) inside aligned wrapper structs (`Steps16Table` = 256 B, `Comp16Table` = 4,416 B, `Comp16Table4K` = 4,096 B exact, `align(4096)`, indexed `s1 * 16 + s2 - 34` with `-0x220` folded directly into `vpshufb`). Added `R0_peel_only` control (identical to `A` except peeling `while w != 0`), and `R6`/`R7` with `#[inline(never)] second_cold`.

| Arm | `Ir` (w00) | `Dr` | `Dw` | `D1mr` | `Bc` | `Bcm` | `jcc32` WD | `jcc32` `c00` | `default` WD | `default` `c00` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `A_verbatim` | 35.95M | 6.57M | 4.09M | 78.9k | 4.13M | 91.5k | 1.0000 (96.5ms) | 1.0000 (250.2ms) | 1.0000 (83.0ms) | 1.0000 (325.1ms) |
| `R0_peel_only` | 35.95M | 6.60M | 4.08M | 78.9k | 4.13M | 91.4k | 1.0330 | 1.0463 | 0.7888 | 0.7484 |
| `R1_word32_inline` | 33.47M | 6.61M | 4.13M | **78.9k** | 3.26M | 99.4k | 0.8744 | 1.0429 | 0.8893 | 0.8679 |
| `R2_word32_and_word16_comp` | 33.97M | 8.39M | 4.15M | 82.8k | 3.29M | 102.7k | 0.8343 | **0.9356** (14/15) | 0.7919 | 0.7300 |
| `R3_word16_comp_4k` | 37.53M | 8.09M | 5.10M | 82.8k | 4.01M | 98.1k | 1.1106 | 0.9902 | 0.8519 | 0.8308 |
| `R4_word32_gtp` | **32.74M** | 6.58M | 4.11M | 83.2k | **3.24M** | 101.6k | 0.8812 | 1.0250 | 0.8598 | 0.8961 |
| `R5_pair16_stretch_4k` | 38.79M | 6.35M | 5.43M | 84.4k | 4.46M | **307.6k** | 1.0597 | 0.9923 | 1.1296 | 1.1831 |
| `R6_word16_comp_only_nospill` | 37.09M | 8.41M | 5.18M | 82.9k | 4.01M | 95.8k | 0.8812 | 1.0718 | 0.8207 | 0.7671 |
| `R7_word32_inline_nospill` | 33.77M | 9.15M | 4.16M | 78.9k | 3.26M | 99.0k | 1.0672 | 1.1095 | 0.8939 | 0.8431 |

**Key Round 2 findings:**
- `Mask16` fix cut `D1mr` by `-20,235` in `R3` (`103.0k -> 82.8k`) and `-12,311` in `R5` (`96.7k -> 84.4k`).
- `R0_peel_only` proved `-6.9%..-8.9% Ir` and `-21.2%..-21.7% Bc` come from skipping `s < 33` per symbol, not loop peeling.
- `R2` cut `vpshufb` count **-15.7%** (`4,646,068 -> 3,917,507` on `w00`), even with `spw` (`0x60(%rsp)`) and `after` (`0x80(%rsp)`) spilled inside `COMP16_4K`.
- `R6`/`R7` (`#[inline(never)] second_cold`) backfired because System V caller-saved XMM registers forced 16–19 XMM spills across the call boundary (`1.072x` / `1.110x` `jcc32 c00`).
- `R3`'s `975k Dw` in `sse2.rs` was a hot-loop `f1` spill in its `else` branch.

## Round 3 & Round 3b — Granularity, `PAIR_NOCHECK`, `V3b`, and the `default` JCC cliff

In Round 3 (`S1–S8`, `results/r3-callgrind-jcc32-w00.tsv`), outlining `emit_long_cold` with `&mut` args (`out`, `cnt`, `slack`, `big`) caused catastrophic stack spills (`S1`: `43.93M Ir`, `13.86M Dr`, `9.48M Dw`, `+10M Ir` vs `R2`!), so it was discarded immediately before timing. Callgrind still established the strictly monotone granularity `Bcm` curve:

- **64 B** (`R2`): `102.7k Bcm`
- **32 B** (`S4`/`S7`): `155.6k / 147.3k Bcm`
- **16 B** (`S6`/`S8`): `268.5k / 251.2k Bcm`
- **Stretch** (`R5`): `307.6k Bcm`

Round 3b (`T1–T7`, inline `long!`, `results/r3b-*.{tsv,txt}`) tested 64 B and 32 B with `V3b` and `PAIR_NOCHECK` (`while (w & (w - 1)) != 0`), followed by a clean 20-round `jcc32` confirmation (`results/r3b-confirm-jcc32-{wd,c00}.txt`):

| Arm | `Ir` (w00) | `Dr` | `Dw` | `D1mr` | `Bc` | `Bcm` | `jcc32` WD (15r / 20r) | `jcc32` `c00` (15r / 20r) | `default` WD | `default` `c00` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `A_verbatim` | 35.95M | 6.57M | 4.09M | 78.9k | 4.13M | **91.5k** | 1.0000 (61.0 / 61.3ms) | 1.0000 (170.0 / 168.2ms) | 1.0000 (71.3ms) | 1.0000 (276.1ms) |
| `R2_64b_r2ref` | 33.97M | 8.39M | 4.15M | 82.8k | 3.29M | 102.7k | 1.0091 / 1.0430 | 1.0326 / 1.0502 | 0.9211 | 0.8983 |
| `T1_64b_v3b` | 36.12M | 7.43M | 4.19M | 82.8k | 3.29M | 102.5k | 1.0619 / 1.0814 | 1.0866 / 1.0945 | 0.9530 | 0.7307 |
| **`T2_64b_pair`** | **32.13M** (-10.6%) | 7.11M | 4.16M | 82.9k | **3.20M** (-22.6%) | 106.0k (+15.8%) | 1.0080 / **1.0137** (3/20) | 1.0129 / **1.0160** (5/20) | 0.9236 | 0.8844 |
| `T3_64b_v3b_pair` | 34.75M | 6.21M | 4.23M | 82.8k | 3.20M | 106.0k | 1.0563 / 1.0619 | 1.0764 / 1.0749 | 1.0395 | 0.7753 |
| `T4_32b_v3b_pair` | 37.48M | 7.52M | 4.41M | 81.4k | 3.30M | 155.5k | 1.2155 / 1.2236 | 1.2262 / 1.2468 | 1.0697 | 0.7837 |
| **`T5_64b_lt33_v3b`** | 33.20M (-7.6%) | 6.60M | 4.13M | **79.0k** | 3.26M (-21.2%) | 98.8k (+7.9%) | **0.9941** / **1.0117** (7/20) | 1.0151 / **1.0312** (3/20) | **0.9098** | **0.7061** |
| `T6_32b_lt33_v3b` | 36.10M | **5.91M** | 4.26M | 79.0k | 3.37M | 137.7k | 1.1557 / 1.1737 | 1.1551 / 1.1690 | 1.1932 | 0.8781 |
| `T7_32b_pair` | 34.51M | 8.27M | 4.30M | 81.4k | 3.30M | 158.4k | 1.1300 / 1.1302 | 1.1221 / 1.1390 | 1.0045 | 0.9119 |

**Why `default` looked like a 0.71–0.92× win and was NOT:** `objdump` confirmed `mtf-r3-default`'s `arm_a_verbatim` had **9** 32 B-boundary JCC crossings/touches (`276.1 ms` `c00` vs `168.2 ms` in `jcc32`, a **+64%** front-end cliff; `jcc32` had **0** crossings). In clean, uncontended `jcc32` (both 15-round and 20-round runs), `R2_64b_r2ref`'s noisy Round 2 ratio (`0.9356x` at 250 ms baseline) did not replicate (`1.0430x` WD / `1.0502x` `c00`).

**Why `-10.6% Ir` / `-22.6% Bc` / `-15.7% vpshufb` still loses on clean `jcc32`:**
On `w00`, `T2_64b_pair` added `+14,499 Bcm` (`91,521 -> 106,020`, `+15.8%`). At ~20 cycles/mispredict on Skylake-SP, that is `~290k` cycles — roughly `2.8%` of `w00`'s ~`10M` cycles at 2 GHz — cancelling the entire Port-5 and instruction saving. `T5_64b_lt33_v3b` added `+7,235 Bcm` (`~145k` cycles, `~1.4%`) and also missed parity (`1.0117x` WD / `1.0312x` `c00`).

## 0.5.35 whole-decode price translation

Even in a hypothetical zero-`Bcm` fantasy, `T2_64b_pair`'s `-10.6%` `Ir` on `front_avx2_u8` (`17.5%` WD / `18.7%` `c00-100` of non-memset `decode-1t` Ir; `12.7%` of warm 10T CPU on i9) would bound at `~1.8%` `Ir` (`~1.3%` warm 10T CPU). With measured `Bcm` it is **+1.2–3.1% slower** on `front_avx2_u8` (`~+0.15–0.4%` decode regression).

## Side observation & reopen condition

- **Reopen condition:** only a **branchless** multi-literal `f0`-only MTF step (zero per-word or per-literal header branch), or a whole-block specialization with zero per-word switching.
- **Unrelated baseline observation (`retained.rs`):** in the `0.5.35` `decode-1t` Callgrind map, `src/open/endpoint/out_scratch_flat/retained.rs` (`#![forbid(unsafe_code)]`) is `55.3M Ir` (2.2% non-memset WD / 1.1% `c00-100`), with `prev` spilled to `0x30(%rsp)` and per-node bounds checks (`14.4M Ir` on line 49, `10.3M` on line 0, `6.0M` on lines 93/99 `assert!`). Not investigated under this claim.
