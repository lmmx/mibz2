# Port-Complementary Huffman + MTF Co-Execution (`huff-mtf-port-coexec`)

- **Claim:** `decoder-composition--huff-mtf-port-coexec`
- **Base `origin/master`:** `b3770017298f3418def43242cd04c4d6223c5206` (post-#3399 production `u8` `SymBuf` handover, `OpenCells` + `OSF`, `PSHL` pooled decoder)
- **Frozen Confirmation Pin:** `720c33e43819d6bec188c5edd0f7e143b6b4fa1f` (pre-confirmation protocol & rescue log in [`PROTOCOL.md`](PROTOCOL.md); zero edits to `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`; zero workstation queue spend)
- **Screening Hardware & Toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz (Haswell-EP, 32 KiB L1d / 256 KiB L2 / 45 MiB L3, AVX2/BMI1/BMI2/LZCNT/POPCNT), 7.8 GiB RAM, `rustc 1.100.0`, Valgrind 3.22.0 Callgrind (`--I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64`)
- **Frozen Verdict:** **`SCOPED STOP` on Rule 1 & Rule 2** (Rule 0 **PASS**; verified mechanistic **PARTIAL** win on 6-table `text.bz2` under `JCC-32B` of `0.9515×` cold64 [`9/9`] / `0.9615×` warm [`7/9`], tying production `C0_prod_u8` on `wikidata.bz2` at `0.9999×` under `JCC-32B` while regressing `+11.0%` under `default` due to 32-byte JCC boundary sensitivity).

---

## 1. Executive Summary & Core Discoveries

We built, verified, disassembled, Callgrind-attributed, and benchmarked three executable cross-stage / multi-lane entropy+MTF compositions directly against post-#3399 production `u8` handover (`C0_prod_u8`), plus a non-interleaved L1d micro-ring ablation (`F1_seq_chunk`), carrying the winning architecture (`A2_interblock_coexec`) all the way through `OpenCells` inverse BWT, RLE1, CRC32, sequential whole-decode (`seq`), and deadlock-free parallel `PSHL` whole-decode (`pool_a2` on 838.8 MB `wikidata_x4.bz2`):

1. **Port-complementary OoO IPC gain is real on Haswell silicon, but bounded below a double-digit breakthrough on `wikidata.bz2`:**
   - Under `JCC-32B`, **`A2_interblock_coexec`** (`Huff(B)` on GPR/Port 0/6/2/3 interleaved strictly inside a single zero-call AVX2+BMI2 leaf with `STEPS32` `MTF(A)` on XMM/Port 5, switching selector runs in-leaf) beat `C0_prod_u8` on 6-table **`text.bz2`** by **`-4.9%` (`0.9515×`, `9/9` wins, cold64)** and **`-3.9%` (`0.9615×`, `7/9` wins, warm)** — *despite* executing **`+12.9%` more instructions (`391.1M` vs `346.5M Ir`)** and **`+1.13M` more conditional branch mispredictions**! That establishes ~`+18%` higher co-executed IPC (`Ir/cycle`) from hiding `B=10` Huffman L1d latency behind Port-5 `4× vpshufb`.
   - On **`wikidata.bz2`** under `JCC-32B`, `A2` tied `C0_prod_u8` (**`0.9999×` warm [`5/9`]**, **`1.0010×` cold64 [`4/9`]**) with only `+2.0%` extra `Ir` (`773.8M` vs `758.6M`), `-4.3%` fewer writes (`Dw`), and `-2.2%` fewer branches (`Bc`), while passing all 4 guard corpora (`0.9814×–1.0149×`, all `<= 1.020×`).
   - Why it cannot clear Rule 1 (`<= 0.880×`) on Haswell: `C0_prod_u8` already executes at `~2.71 IPC` on a 4-wide Haswell core; fusing `Huff(B)` (~9 uops, 1 load, 1 store) + `MTF(A)` (~20 uops, 6 loads, 2 stores) saturates Haswell's 4-wide issue width (~7.25 issue cycles/step) and 2-load-port bandwidth (3.5 load cycles/step), while `+605k Bcm` (`~4 ms`) eats the remaining latency-hiding headroom.

2. **Four reusable systems/compiler findings proved via `objdump` + Callgrind:**
   - **System V x86-64 ABI spill cliff (Attempt 2 -> Attempt 3):** System V ABI provides **0 callee-saved XMM registers and only 6 callee-saved GPRs**. Any `#[cold]` call left inside a fused `Huff + MTF` loop forced **14.0M XMM stack writes** (`f0`/`f1`) and `+114M` stack refs. Strictly **zero-call** single-struct `#[inline(never)]` leaves (`0 calls`, `0 xmm_spills` verified by `objdump` across all 5 leaves) eliminated XMM spills completely and dropped `A2` on `text.bz2` from `77.7 ms` (`1.40×`) to `55.2 ms` (`0.95×`).
   - **In-leaf selector switching & non-multi LUTs:** Removing a spurious `!t.is_multi()` bailout (non-multi `B=10` tables still populate `CNT=1, SYM1=s, BITS<=10` in `t.lut`) raised co-executed `wikidata` coverage from ~20% to 100%; moving `sel_runs_b` iteration inside `coexec_a2_leaf_v3` cut leaf calls from ~350k to 374 per stream (eliminating 350k `vzeroupper`s and 5-YMM constant reloads).
   - **Intra-block L1d ring (`A1`/`F1`) is a 20:1 negative trade post-#3399:** Eliminating `SymBuf` (`~320 KiB/block`) via a 16×64 B L1d ring slashed `D1mr` by **`-46.4%`** (`1,437.9k -> 771.1k`), `D1mw` by **`-44.5%`** (`1,142.6k -> 634.1k`), and `DLmw` by **`-29.8%`** (`19.6k -> 13.7k`) on `wikidata.bz2` (and `-45.7% D1mr` / `-40.3% D1mw` on `text.bz2`). Yet post-#3399 `u8` `SymBuf` already fits in L2 (`~2 ms` total L1d miss cost), whereas ring/wrap/per-64B-bitmap bookkeeping added **`+325M Ir (+42.9%)` and `+2.73M Bcm (+122%)`** (`1.22–1.30× C0`). Interleaving `A1` still beat non-interleaved `F1` (`160.1 ms` vs `166.6 ms` on `wikidata`, `72.8 ms` vs `76.6 ms` on `text`), cleanly separating cache-ring tax from co-execution benefit.
   - **Acute 32-byte JCC alignment cliff (`+11.0%`):** Adding `decode_pool_a2` shifted `coexec_a2_leaf_v3`'s code address across a 32-byte boundary, swinging `wikidata.bz2` `A2/C0` from **`0.9999×` (`JCC-32B`)** to **`1.1104×` (`default`)** (`+20 ms`). Any future fused entropy+MTF loop must be evaluated under `JCC-32B` and/or explicit loop-header alignment.

3. **Why same-stage 2-lane raw Huffman (`A3_raw2l_huff`) also lost (`1.10×` on `wikidata`, `1.06–1.07×` on `text`):**
   - Even as a zero-call, zero-XMM-spill 245-instruction raw-pointer leaf writing directly to `u8` `SymBuf`, `A3` paid `block_magics` discovery (`~133M Ir`), `+69.5% D1mr` (`620.6k -> 1,052.1k`) and `+82.4% DLmw` (`41.6k -> 75.9k`) on 6-table `text.bz2` (`48 KiB > 32 KiB L1d`), and `+58.8M Ir` on `wikidata.bz2`.

---

## 2. Rule 0 Verification & `objdump` Leaf Audit

Both `driver_default` and `driver_jcc32` (compiled with `rustc -Copt-level=3 -Ccodegen-units=1 -Clto=fat` against exact `origin/master` `src/`) passed **100%** of Rule 0 checks:

- **Stage exactness (all 5 arms `C0, F1, A1, A2, A3` across all 6 corpora):** exact block count, exact BWT row count, and exact 64-bit FNV-1a digest over `(n, crc, orig_ptr, runs/ll, counts)`:
  - `wikidata.bz2`: 431 blks (`383 runs, 48 col`), `209,706,557` rows, digest `97501a1e9aaa2efb` (`A2 fast=374/431`, `A1/F1 fast=233/431`, `A3 fast=430/431`)
  - `text.bz2`: 21 blks (`21 runs`), `18,855,711` rows, digest `90dfc315167648ce` (`A2 fast=20/21`, `A1/F1/A3 fast=20/21`)
  - `runs.bz2`: 5 blks, `4,182,589` rows, digest `f1252e6139c2d85a`
  - `records.bz2`: 3 blks (`3 col`), `2,339,510` rows, digest `3394247ad1cd3569`
  - `random.bz2`: 10 blks (`10 col`), `8,388,609` rows, digest `2a9b3d17b6bdb8d3`
  - `multistream.bz2`: 30 blks, `9,639,314` rows, digest `358f5bb320aaaeb1`
- **Whole-decode byte-for-byte parity (`mibz2::decode` vs `seq C0/F1/A1/A2` and `pool_a1/a2` at `W=1,2`):** `BYTE-EXACT` across all 6 corpora (`209,700,196 B` on `wikidata.bz2`, etc.).
- **Malformed-input `ErrorKind` parity (12 cases across `seq C0/F1/A1/A2`, `pool_a1`, `pool_a2`):** `100%` exact match (`Empty`, `NotBz2` ×2, `Truncated` ×4, `Randomised`, `BadBlockMagic`, `BlockCrc`, `StreamCrc`, `TrailingData`).
- **`objdump -dC` hot-leaf audit (both `driver_default` and `driver_jcc32`):**

| Leaf Function | `default` insns | `jcc32` insns | `call` insns | `vzeroupper` (exit only) | XMM stack spills |
|---|---:|---:|---:|---:|---:|
| `coexec_a2_leaf_v3` | 571 | 574 | **0** | 1 (once/block pair) | **0** |
| `coexec_a1_leaf_v3` | 515 | 560 | **0** | 1 | **0** |
| `raw_2lane_leaf_v3` | 245 | 240 | **0** | 0 | **0** |
| `huff_fill_ring_v3` | 135 | 129 | **0** | 0 | **0** |
| `mtf_finish_solo_v3` | 310 | 325 | **0** | 1 | **0** |

---

## 3. Frozen Stage Confirmation Results (`scan + front`, Paid CPU ms)

### 3.1 Primary Corpora (`n = 9` Paired Alternating Rounds, `default` & `JCC-32B`, `warm` & `cold64`)

| Build / Mode | Corpus | `C0` med (ms) | `F1` med / ratio | `A1` med / ratio | **`A2` med / ratio [min, max] (wins)** | `A3` med / ratio | `VmHWM` |
|---|---|---:|---:|---:|---:|---:|---:|
| `jcc32` warm | `wikidata.bz2` | 121.65 | 157.74 (`1.2958×`) | 155.28 (`1.2767×`) | **122.48 (`0.9999×` [0.974, 1.051], 5/9)** | 134.09 (`1.1012×`) | 14.9 MiB |
| `jcc32` cold64 | `wikidata.bz2` | 123.30 | 158.33 (`1.2964×`) | 158.26 (`1.2779×`) | **123.05 (`1.0010×` [0.986, 1.020], 4/9)** | 135.29 (`1.0964×`) | 80.5 MiB |
| `default` warm | `wikidata.bz2` | 127.30 | 166.58 (`1.2929×`) | 160.12 (`1.2184×`) | 142.41 (`1.1104×` [1.037, 1.155], 0/9) | 140.25 (`1.1046×`) | 14.9 MiB |
| `default` cold64 | `wikidata.bz2` | 125.64 | 162.84 (`1.2961×`) | 155.01 (`1.2350×`) | 143.41 (`1.1123×` [1.062, 1.165], 0/9) | 140.58 (`1.1189×`) | 80.5 MiB |
| **`jcc32` warm** | **`text.bz2`** | 57.91 | 77.37 (`1.3397×`) | 75.67 (`1.3016×`) | **55.85 (`0.9615×` [0.905, 1.407], 7/9)** | 61.42 (`1.0709×`) | 10.2 MiB |
| **`jcc32` cold64** | **`text.bz2`** | 57.56 | 77.43 (`1.3369×`) | 76.35 (`1.3264×`) | **55.21 (`0.9515×` [0.885, 0.998], 9/9)** | 60.68 (`1.0586×`) | 75.7 MiB |
| `default` warm | `text.bz2` | 56.15 | 76.59 (`1.3587×`) | 72.75 (`1.3037×`) | 56.98 (`1.0135×` [1.002, 1.036], 0/9) | 60.25 (`1.0715×`) | 10.1 MiB |
| `default` cold64 | `text.bz2` | 56.61 | 76.49 (`1.3497×`) | 72.85 (`1.2870×`) | 57.17 (`1.0079×` [0.912, 1.039], 2/9) | 60.97 (`1.0723×`) | 75.6 MiB |

### 3.2 Guard Corpora (`n = 7`, `warm`)

| Build | Corpus | `C0` med (ms) | `A1` ratio | **`A2` med / ratio (wins)** | `A3` ratio |
|---|---|---:|---:|---:|---:|
| `jcc32` | `runs.bz2` | 17.76 | `1.3337×` | **17.50 (`1.0021×`, 3/7)** | `1.0138×` |
| `jcc32` | `records.bz2` | 31.73 | `1.0081×` | **33.05 (`0.9989×`, 4/7)** | `1.0257×` |
| `jcc32` | `random.bz2` | 131.03 | `1.0218×` | **133.03 (`1.0149×`, 3/7)** | `1.0265×` |
| `jcc32` | `multistream.bz2` | 8.74 | `1.2820×` | **8.58 (`0.9814×`, 6/7)** | `1.1086×` |
| `default` | `runs.bz2` | 18.93 | `1.2854×` | 19.13 (`1.0507×`, 0/7) | `1.0436×` |
| `default` | `records.bz2` | 32.67 | `1.0010×` | 32.59 (`0.9951×`, 4/7) | `1.0227×` |
| `default` | `random.bz2` | 135.64 | `1.0285×` | 135.77 (`1.0131×`, 3/7) | `1.0214×` |
| `default` | `multistream.bz2` | 9.79 | `1.2161×` | 9.88 (`1.0318×`, 2/7) | `1.1232×` |

---

## 4. Deterministic Callgrind Hardware-Counter Attribution (1 Single Pass, Exact Haswell/Comet-Lake L1)

| Corpus | Arm | `Ir` (Δ vs `C0`) | `Dr` | `Dw` (Δ vs `C0`) | `D1mr` (Δ vs `C0`) | `D1mw` (Δ vs `C0`) | `DLmr` | `DLmw` | `Bc` | `Bcm` (Δ vs `C0`) | `Bim` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` | `c0` | 758.64M (1.000×) | 118.87M | 75.87M (1.000×) | 1,437.9k (1.000×) | 1,142.6k (1.000×) | 187.3k | 19.6k | 86.63M | 2,236.4k (1.000×) | 372 |
| `wikidata.bz2` | `f1` | 981.29M (`+29.3%`) | 191.18M | 84.76M (`+11.7%`) | 770.7k (**`-46.4%`**) | 634.7k (**`-44.5%`**) | 187.1k | 13.7k (`-29.8%`) | 137.12M | 2,930.7k (`+31.0%`) | 375 |
| `wikidata.bz2` | `a1` | 1,084.02M (`+42.9%`) | 223.40M | 107.32M (`+41.5%`) | 771.1k (**`-46.4%`**) | 634.1k (**`-44.5%`**) | 187.1k | 13.7k (`-29.8%`) | 148.53M | 4,963.3k (`+121.9%`) | 376 |
| `wikidata.bz2` | **`a2`** | **773.76M (`+2.0%`)** | 125.21M | **72.58M (`-4.3%`)** | 1,547.1k (`+7.6%`) | 1,158.8k (`+1.4%`) | 187.3k | 22.8k (`+16.4%`) | **84.73M (`-2.2%`)** | 2,841.4k (`+27.1%`) | 377 |
| `wikidata.bz2` | `a3` | 817.48M (`+7.8%`) | 133.33M | 79.45M (`+4.7%`) | 1,863.7k (`+29.6%`) | 1,173.2k (`+2.7%`) | 187.6k | 34.9k (`+78.3%`) | 95.37M | 2,501.4k (`+11.8%`) | 816 |
| `text.bz2` | `c0` | 346.49M (1.000×) | 56.45M | 36.19M (1.000×) | 620.6k (1.000×) | 474.1k (1.000×) | 81.9k | 41.6k | 38.98M | 1,001.2k (1.000×) | 370 |
| `text.bz2` | `f1` | 470.35M (`+35.7%`) | 94.73M | 41.75M (`+15.4%`) | 336.6k (**`-45.8%`**) | 282.9k (**`-40.3%`**) | 81.9k | 28.2k (`-32.3%`) | 64.66M | 1,369.5k (`+36.8%`) | 371 |
| `text.bz2` | `a1` | 518.81M (`+49.7%`) | 109.61M | 52.31M (`+44.6%`) | 336.9k (**`-45.7%`**) | 282.9k (**`-40.3%`**) | 81.9k | 28.2k (`-32.3%`) | 70.00M | 2,257.5k (`+125.5%`) | 371 |
| `text.bz2` | **`a2`** | **391.10M (`+12.9%`)** | 72.62M | **31.69M (`-12.4%`)** | 765.2k (`+23.3%`) | 481.5k (`+1.6%`) | 81.9k | 50.4k (`+21.2%`) | 44.19M | 2,132.4k (`+113.0%`) | 375 |
| `text.bz2` | `a3` | 389.20M (`+12.3%`) | 68.56M | 41.71M (`+15.3%`) | 1,052.1k (`+69.5%`) | 481.8k (`+1.6%`) | 82.0k | 75.9k (`+82.4%`) | 44.28M | 1,257.0k (`+25.5%`) | 406 |

---

## 5. Whole-Decode End-to-End Results (`OpenCells` + RLE1 + CRC32)

### 5.1 Sequential Whole-Decode (`seq`, `n = 7`)

| Build | Corpus | `C0` CPU med (ms) | **`A2` CPU med (ms) / paired ratio (wins)** | `A1` CPU med / ratio | `VmHWM` |
|---|---|---:|---:|---:|---:|
| `jcc32` | `wikidata.bz2` | 597.82 | **592.42 (`1.0009×`, 3/7; wall `0.9426×`)** | 632.86 (`1.0782×`) | 19.7 MiB |
| `default` | `wikidata.bz2` | 619.58 | 640.70 (`1.0456×`, 2/7) | 649.21 (`1.0506×`) | 19.7 MiB |
| `default` | `text.bz2` | 161.45 | 169.05 (`0.9977×`, 4/7) | — | 20.6 MiB |
| `default` | `runs.bz2` | 78.11 | 79.98 (`1.0384×`, 0/7) | — | 28.7 MiB |
| `default` | `records.bz2` | 51.01 | 51.02 (`0.9919×`, 4/7) | — | 13.1 MiB |
| `default` | `random.bz2` | 189.45 | 185.70 (`0.9904×`, 6/7) | — | 20.7 MiB |
| `default` | `multistream.bz2` | 73.94 | 74.80 (`1.0061×`, 3/7) | — | 11.1 MiB |

### 5.2 Parallel Pool Whole-Decode (`pool` on 838.8 MB `wikidata_x4.bz2`, `n = 5`) — With Honest Consumer-Contract Accounting

| Build / Workers | Corpus | `p0` (`BzReader::read` 64 KiB copy) CPU / wall | `pool_a2` (`on_block` zero-copy) CPU / wall | `pool_a1` (`on_block` zero-copy) CPU / wall | `VmHWM` |
|---|---|---:|---:|---:|---:|
| `default W=1` | `wikidata_x4.bz2` | 3,362.0 / 4,423.6 ms | 2,763.3 / 4,206.6 ms | 2,742.6 / 3,435.4 ms | 872.4 MiB |
| `default W=2` | `wikidata_x4.bz2` | 3,659.1 / 3,607.8 ms | 2,842.6 / 3,486.2 ms | 2,886.8 / 3,196.9 ms | 872.0 MiB |
| `jcc32 W=2` | `wikidata_x4.bz2` | 3,606.9 / 4,174.2 ms | 2,832.7 / 3,317.0 ms | 2,805.6 / 2,994.8 ms | 872.4 MiB |
| `default W=2` | `text.bz2` | 181.8 / 188.5 ms | 186.1 / 191.2 ms | 203.1 / 210.1 ms | 81.6 MiB |
| `default W=2` | `random.bz2` | 219.98 / 264.58 ms | 198.63 / 231.36 ms | 223.81 / 263.63 ms | 92.2 MiB |

**Critical accounting caveat:** Do **not** credit `pool_a2` vs `p0` (`0.785×–0.862×` CPU) to co-execution! In `driver.rs`, `p0` drove `BzReader::parallel_in_memory(...).read(&mut [0u8; 65536])` (which copies all 838.8 MB through a 64 KiB buffer), whereas `pool_a2` and `pool_a1` both delivered `&[u8]` directly to `on_block`. Notice that `pool_a1` (which lost stage and `seq` by `+7.8%`) achieved nearly identical CPU (`2,805.6 ms` vs `2,832.7 ms` for `pool_a2` on `jcc32 W=2`), confirming that the ~`770 ms` gap vs `p0` is the `BzReader::read` copy contract, not a co-execution gain. Under matched consumer contracts (`seq_jcc32` `A2/C0 = 1.0009×` and `pool_a2` vs `pool_a1` on `wikidata_x4`), Rule 2 is a clean **`SCOPED STOP`**.

---

## 6. VM vs Physical i9-10900K Scope Boundary

All wall/CPU timings above are **VM screening measurements** on a shared 2-vCPU Haswell-EP VM (`2.30 GHz`, 4-wide issue, 192-entry ROB, 2 load ports, 1,536-uop DSB). The target physical workstation is a 10-core Comet Lake **i9-10900K** (5-wide Skylake-derived issue, 224-entry ROB, 2 load ports, 1,536-uop DSB, higher IPC ceiling and 2× `vpshufb` ports — Port 1 + Port 5 — vs Haswell's single Port 5). Because Comet Lake already runs `STEPS32` MTF on 2 vector shuffle ports (Port 1 + Port 5), `A2` could have slightly less port contention on i9-10900K, **but** given a `0.9999×` tie on `wikidata.bz2` (and `1.0009×` whole-decode `seq`) with `+11%` JCC-32B fragility, `A2` does **not** merit workstation queue spend over stronger structural candidates that eliminate serial Huffman work or reduce total instructions rather than overlapping full instruction counts on the same core.

---

## 7. Reproduction Commands

From repository root (requires corpora built in `target/simd-cert-2l/corpus/` via `bench/corpora.py`):

```bash
# Build both default and JCC-32B isolated overlay binaries (zero edits to src/)
RUSTUP_AUTO_INSTALL=0 python3 research/composition-probes/huff-mtf-port-coexec/build.py default jcc32

# Rule 0 exactness + malformed-input verification on both builds
./target/huff-mtf-port-coexec/driver_default verify target/simd-cert-2l/corpus
./target/huff-mtf-port-coexec/driver_jcc32 verify target/simd-cert-2l/corpus

# Paired stage benchmarks (warm & cold64)
./target/huff-mtf-port-coexec/driver_jcc32 stage target/simd-cert-2l/corpus/wikidata.bz2 9 warm c0,f1,a1,a2,a3
./target/huff-mtf-port-coexec/driver_jcc32 stage target/simd-cert-2l/corpus/text.bz2 9 cold c0,f1,a1,a2,a3

# Deterministic Callgrind attribution
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes \
  --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64 \
  ./target/huff-mtf-port-coexec/driver_default callgrind target/simd-cert-2l/corpus/wikidata.bz2 a2
```
