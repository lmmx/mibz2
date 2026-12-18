# `rle2-executing-huff-front`: RLE2-Executing Huffman LUT, `PAIR32` Collective MTF, and Post-`#3399` Rolling 2-Lane `u8` Pool

- **Claim:** `decoder-composition--rle2-executing-huff-front`
- **Mechanism:** `direct-rle2-4k-huff-lut-front` (Attempt 1), with append-only pre-data rescues `PAIR32` (`P32_XMM`/`P32_YMM`/`P24_XMM`/`P32_LEAF`, Attempt 2) and rolling 2-lane `RegimeAware` compact `u8` Huffman + `F_avx2_5n_64b` equal-core pool (`H1L_U10`/`H2L_U10`/`H2L_REG`/`PSHL_2L_REG`, Attempt 3)
- **Baseline:** unmodified `origin/master` `b3770017298f3418def43242cd04c4d6223c5206` (`out-scratch-flat` OSF + compact `u8` `SymBuf` `#3399` + `pooled-division`), zero edits to `src/` or `Cargo.toml`
- **Environment:** local 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2, BMI1/2, 32 KiB L1d, 256 KiB L2, 45 MiB L3; `rustc 1.100.0`, fat LTO, `BASE` and `JCC-32B` `-Cllvm-args=-x86-branches-within-32B-boundaries`, Valgrind Callgrind `D1=32768,8,64 LL=33554432,16,64`). **VM screening only — NOT physical i9-10900K evidence; zero workstation spend.**
- **Verdict under frozen `PROTOCOL.md`:** **SCOPED STOP** across all three mechanisms (Rule 0 PASS 100%, zero i9 submission warranted).

## 1. Rule 0 Exactness & Safety Verification (PASS — `BASE` and `JCC-32B`)

All 6 pinned corpora (`wikidata` 431 blocks / 24,978,868 syms / 209,700,196 decoded B SHA-256 `82f65ace0731962d…`, `text` 8 blocks, `runs` 1 block, `pattern` 6 blocks, `records` 3 blocks, `random` 3 blocks; total 452 blocks / 32,027,291 syms) and 15 malformed/truncated/corrupted inputs passed on both `driver_stock` (`BASE`) and `driver_jcc32` (`JCC-32B`) with **0 compiler warnings**:

- **Attempt 1 (`r1`):** bit-for-bit identical `Runs` records, byte counts, and bit positions + byte-exact `decode_seq_rle` vs `mibz2::decode` + 15/15 `ErrorKind` parity.
- **Attempt 2 (`p32_xmm`, `p32_ymm`, `p24_xmm`, `p32_leaf`):** bit-for-bit identical `Runs` + byte-exact `decode` + 15/15 `ErrorKind` parity.
- **Attempt 3 (`h1l_u10`, `h2l_u10`, `h2l_reg`, `pshl_2l_u10`, `pshl_2l_reg`):** bit-for-bit identical per-block `CompactSymbols` (`bytes`, `pos256`, `end_bit`, `crc`, `orig_ptr`) + byte-exact `seq` and `pool` (`w=1, w=2`) decode + 15/15 `ErrorKind` parity.
- **`objdump` audit:** `span_2lane_multi_leaf_bmi2::<54, 54>` = `261` lines (`BASE`) / `282` lines (`JCC-32B`), `0` calls, `0` `vzeroupper`; `span_2lane_single_leaf_bmi2::<55, 55>` = `314` lines (`BASE`) / `327` lines (`JCC-32B`), `0` calls, `0` `vzeroupper`.

## 2. Paired Timing Confirmation (`results/confirmation.tsv`)

Alternating paired rounds (`taskset -c 0` for 1T; unpinned for `pool w=2`), exact non-parametric order-statistic 95% CIs:

| Build | Scope | Corpus | Arm vs `s0` | `n` | Arm / Base CPU (ms) | CPU Ratio | 95% CI | Wins | RSS Arm / Base (KiB) |
|---|---|---|---|---:|---:|---:|---|---:|---:|
| `BASE` | `stage` | `wikidata` | `r1` | 5 | 205.53 / 128.66 | `1.6098x` | `[1.5905, 1.6239]` | 0/5 | 13,744 / 13,880 |
| `JCC32` | `stage` | `wikidata` | `r1` | 5 | 200.02 / 134.47 | `1.5048x` | `[1.4183, 1.5104]` | 0/5 | 13,716 / 13,968 |
| `BASE` | `stage` | `wikidata` | `p32_ymm` | 5 | 134.21 / 128.66 | `1.0432x` | `[1.0111, 1.0520]` | 0/5 | 14,008 / 13,880 |
| `JCC32` | `stage` | `wikidata` | `p32_ymm` | 5 | 141.06 / 134.47 | `1.0492x` | `[1.0126, 1.0671]` | 0/5 | 14,016 / 13,968 |
| `BASE` | `stage` | `wikidata` | `p32_leaf` | 5 | 141.90 / 128.66 | `1.1071x` | `[1.0313, 1.2029]` | 0/5 | 14,080 / 13,880 |
| `JCC32` | `stage` | `wikidata` | `p32_leaf` | 5 | 143.88 / 134.47 | `1.0834x` | `[1.0203, 1.1103]` | 0/5 | 14,068 / 13,968 |
| `BASE` | `huff` | `wikidata` | `h1l_u10` | 9 | 76.93 / 68.27 | `1.1269x` | `[1.1045, 1.1381]` | 1/9 | 13,740 / 13,296 |
| `JCC32` | `huff` | `wikidata` | `h1l_u10` | 9 | 75.73 / 68.72 | `1.0997x` | `[1.0539, 1.1239]` | 0/9 | 13,748 / 13,304 |
| `BASE` | `huff` | `wikidata` | `h2l_reg` | 9 | 72.20 / 68.27 | `1.0448x` | `[1.0154, 1.0873]` | 1/9 | 13,976 / 13,296 |
| `JCC32` | `huff` | `wikidata` | `h2l_reg` | 9 | 72.17 / 68.72 | `1.0318x` | `[1.0139, 1.0604]` | 1/9 | 14,096 / 13,304 |
| `BASE` | `huff` | `text` (5x) | `h2l_reg` | 9 | 50.22 / 39.01 | `1.2820x` | `[1.2756, 1.3079]` | 0/9 | 11,520 / 11,520 |
| `JCC32` | `huff` | `text` (5x) | `h2l_reg` | 9 | 49.81 / 38.55 | `1.2922x` | `[1.2377, 1.3575]` | 0/9 | 11,520 / 11,520 |
| `BASE` | `huff` | `records` (5x) | `h2l_reg` | 9 | 71.13 / 57.10 | `1.2329x` | `[1.1769, 1.3267]` | 0/9 | 11,520 / 11,520 |
| `JCC32` | `huff` | `records` (5x) | `h2l_reg` | 9 | 65.96 / 54.50 | `1.2175x` | `[1.1794, 1.2305]` | 0/9 | 11,520 / 11,520 |
| `BASE` | `huff` | `random` (5x) | `h2l_reg` | 9 | 53.91 / 46.13 | `1.1642x` | `[1.1158, 1.2002]` | 0/9 | 11,520 / 11,520 |
| `JCC32` | `huff` | `random` (5x) | `h2l_reg` | 9 | 48.95 / 43.82 | `1.1142x` | `[1.0878, 1.1268]` | 0/9 | 11,520 / 11,520 |
| `BASE` | `stage` | `wikidata` | `h2l_reg` | 9 | 139.86 / 133.00 | `1.0399x` | `[1.0224, 1.1229]` | 1/9 | 14,512 / 13,996 |
| `JCC32` | `stage` | `wikidata` | `h2l_reg` | 9 | 126.38 / 124.94 | `1.0138x` | `[0.9998, 1.0261]` | 2/9 | 14,580 / 13,968 |
| `BASE` | `pool w=1` | `wikidata` | `pshl_2l_reg` | 9 | 683.41 / 668.56 | `1.0328x` | `[1.0177, 1.0615]` | 1/9 | 19,912 / 19,384 |
| `JCC32` | `pool w=1` | `wikidata` | `pshl_2l_reg` | 9 | 522.36 / 520.37 | `1.0101x` | `[0.9914, 1.0395]` | 2/9 | 19,956 / 18,552 |
| `BASE` | `pool w=2` | `wikidata` | `pshl_2l_reg` | 9 | 626.85 / 614.95 | `1.0299x` | `[0.9923, 1.0814]` | 2/9 | 25,656 / 24,744 |
| `JCC32` | `pool w=2` | `wikidata` | `pshl_2l_reg` | 9 | 555.09 / 550.48 | `1.0127x` | `[0.9981, 1.0261]` | 2/9 | 25,692 / 24,772 |
| `BASE` | `pool w=2` | `wikidata_x4` | `pshl_2l_reg` | 5 | 2461.80 / 2420.98 | `1.0138x` | `[0.9902, 1.0260]` | 2/5 | 60,696 / 59,704 |
| `JCC32` | `pool w=2` | `wikidata_x4` | `pshl_2l_reg` | 5 | 2281.87 / 2254.88 | `1.0061x` | `[0.9513, 1.0262]` | 2/5 | 60,648 / 59,720 |

## 3. Deterministic Callgrind Causal Proof (`results/callgrind.tsv`, `D1=32 KiB 8-way`)

| Scope | Corpus | Arm | `Ir` | `Dr` | `Dw` | `D1mr` | `D1mw` | `DLmw` | `Bc` | `Bcm` |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `stage` | `text` | `s0` | 76,481,991 | 12,071,778 | 7,869,169 | 158,973 | 107,444 | 20,173 | 8,701,507 | 286,691 |
| `stage` | `text` | `r1` | 143,086,601 | 15,697,571 | 11,920,057 | **97,537** | **58,255** | **12,173** | 11,359,838 | 350,856 |
| `stage` | `text` | `p32_ymm` | 80,517,775 | 10,931,448 | 9,068,064 | 220,750 | 107,485 | 20,173 | 7,060,995 | 392,341 |
| `stage` | `text` | `p32_leaf` | 83,564,706 | 11,891,113 | 7,959,416 | 224,612 | 107,799 | 20,169 | 7,845,421 | 363,376 |
| `stage` | `text` | `h2l_reg` | 91,199,404 | 18,893,509 | 10,758,410 | 398,484 | 126,442 | 42,043 | 10,834,549 | 375,927 |
| `huff` | `text` | `s0` | 35,821,756 | 4,389,420 | 3,236,591 | 65,988 | 50,173 | 10,426 | 4,006,633 | 144,230 |
| `huff` | `text` | `h1l_u10` | 39,028,870 | 6,251,227 | 3,520,909 | 90,019 | 55,217 | 14,132 | 4,834,046 | 173,852 |
| `huff` | `text` | `h2l_reg` | 50,435,563 | 11,110,639 | 6,025,481 | 302,327 | 67,884 | 30,298 | 6,038,993 | 233,381 |
| `huff` | `records` | `s0` | 52,666,579 | 5,466,094 | 4,109,823 | 92,629 | 48,502 | 18,211 | 5,571,050 | 77,398 |
| `huff` | `records` | `h2l_u10` | 67,993,722 | 13,149,108 | 7,349,464 | 704,207 | 77,714 | 44,771 | 7,091,355 | 157,955 |
| `huff` | `records` | `h2l_reg` | 68,826,091 | 13,375,138 | 7,485,635 | **195,531** | 64,070 | 46,778 | 7,196,128 | 169,216 |

## 4. Mechanism-by-Mechanism Conclusions

1. **Attempt 1 (`direct-rle2-4k-huff-lut-front`, `R1`/`R2`) — Definitively Closed (`1.50–1.61x` stage CPU):**
   - Collapsing `RUNA`/`RUNB` chains inside the 4 KiB Huffman LUT and emitting `(s << 24) | total` directly eliminates `SymBuf` + `lit`/`one` bitmaps and cuts `D1mr -38.6%` / `D1mw -45.8%` / `DLmw -39.7%`.
   - However, maintaining stateful RLE2 (`prev_lit`, `run_acc`, `run_shift`, `bad_sh`) inside the serial Huffman step overflows x86-64 GPRs (5 stack spills + 6 CMOVs, `56` vs `11` insns/step) and forfeits mixed `K=3` triples (`+5.66%` lookups on `wikidata`, `+10.11%` on `text`), inflating `Ir +87.1%`. Meanwhile stock `build_bitmaps_avx2_u8` costs only `~0.4 Ir/sym`, so bitmap elimination saves only `~4%` of MTF `Ir` and cannot pay for serial Huffman state inflation.
2. **Attempt 2 (`PAIR32` 32B-XOR transformation-monoid MTF on `u8` `SymBuf`, `P32_YMM`/`P32_LEAF`) — Definitively Closed (`1.04–1.11x` stage CPU):**
   - Exact sign-bit complement 32B-per-entry encoding (`31.7 KiB <= 32 KiB L1d`, `0 ns` build) and zero-lookup `vmovd` dual-byte extraction cut Port-5 work to `1.5` ops/literal on YMM, and `P32_LEAF` eliminates the `+1.1M Dw` hot-loop register spills.
   - Yet against stock `S0`'s `2 KiB` `STEPS32`, the `31.7 KiB` table adds `+61.8k..+65.6k D1mr` (`+39%..+41%`) and unpredictable pair/word-boundary branching adds `+76.7k..+105.7k Bcm` (`+27%..+37%`), strictly exceeding the Port-5 savings.
3. **Attempt 3 (Rolling 2-Lane `RegimeAware` `u8` Huffman + `F_avx2_5n_64b` Equal-Core Pool, `H2L_REG`/`PSHL_2L_REG`) — Post-`#3399` Re-Evaluation (`1.006–1.045x` `wikidata`, `1.11–1.29x` guards):**
   - Against `#3399`'s compact `u8` `src/huff.rs::decode_runs_bmi2` (where `chunk -> SymBuf` `__memcpy` costs only `0.40M Ir` = `1.12%` of Huffman, and `direct-SymBuf` `Vec::resize` zeroing regressed due to `1.04M` `__memset` writes), rolling 2-lane ILP cuts `-4.7%..-6.2%` off our own 1-lane `h1l_u10` on `wikidata` (`76.93 -> 72.20 ms` `BASE`) and `RegimeAware` `B=9` cuts `records` `D1mr` `-72.2%` (`704k -> 196k`).
   - However, against production `u8` `S0`, the doubled selector-boundary frequency, `PackedTables` build cost (`0.82M` vs `0.43M Ir`), `SubLut` exits under `B=9`, and `48 KiB > 32 KiB` L1d pressure under 2× `B=10` add `+31%..+41% Ir` and `2.1–4.6x D1mr`, losing on every corpus (`1.03–1.04x` `wikidata` `huff`, `1.11–1.29x` guards). Inside the equal-core pool (`PSHL_2L_REG`), `F_avx2_5n_64b` discovery nearly offsets this overhead on `wikidata_x4` (`1.006x` `JCC-32B` / `1.014x` `BASE`), confirming that `F_avx2_5n_64b` standalone is useful for pool discovery while inter-block 2-lane Huffman interleaving no longer clears production `#3399` `u8` `S0`.

## 5. Reproduction

```bash
python3 research/composition-probes/rle2-executing-huff-front/build.py stock
python3 research/composition-probes/rle2-executing-huff-front/build.py jcc32
target/rle2-executing-huff-front/driver_stock verify <wikidata.bz2> \
  research/composition-probes/a6b-aos6fp-ship-i9/corpora/{text,runs,pattern}.bz2 \
  research/pooled-division/corpora/{records,random}.bz2
python3 research/composition-probes/rle2-executing-huff-front/run_bench.py
```
