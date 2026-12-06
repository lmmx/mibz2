# Report: Zero-OutQ16 Forward Construction vs Persistent Zero-Memset `OutQ16` in Forward Dense-Anchor Decoding

**Claim:** `decoder-composition--zero-outq-forward-dense-anchor`
**Base pin (`origin/master`):** `f1305143b45f7908dfe1228e57b6df4bf294ed36`
**Frozen protocol:** [PROTOCOL.md](PROTOCOL.md)
**Safety:** `#![forbid(unsafe_code)]` across the entire decoder library (`src/{lib,stream_open,pipeline,fast_seg}.rs`, `src/open_core/*`).
**Verification:** `8/8` unit tests PASS (including `13/13` malformed `ErrorKind` parity vs `mibz2::BzReader`); `19/19` pinned corpora, `323/323` SHA-256 full-output checks PASS; **`286/286` Open blocks** (including all `215` streamed Open blocks of real pinned `wikidata.bz2`) verified **bit-for-bit identical** Forward `edges[..m]`, `inline16`, `lens`, `spelling`, `mark`, and `bits` against `Slot4 OutQ16` ([data/verify_stage3.txt](data/verify_stage3.txt)).

---

## Executive Summary (Distinguishing Elapsed Wall Time, Steal-Free CPU, and Target Transfer)

> **Machine disclaimer (`PERFORMANCE-POLICY.md §2c` & `#2397`):** All timings below were collected on a shared 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`Haswell`, AVX2/BMI2, baseline `--release` with no `RUSTFLAGS`). VM elapsed wall times reflect hypervisor steal (`wall_iqr = 0.05..0.30`); steal-free `CLOCK_THREAD_CPUTIME_ID` / `CLOCK_PROCESS_CPUTIME_ID` (`cpu_iqr = 0.006..0.08`) and deterministic Valgrind Callgrind `L3=2M` (8W i9-slice) cache simulations are diagnostic only. Physical i9-10900K elapsed wall-time validation at `t ∈ {1, 4, 8, 10, 12}` is explicitly preserved as the next step; no physical wall speedup is claimed here.

We investigated whether `#2422`'s physical i9 split—Forward Dense-Anchor `#2391 V2` winning 1T/4T wall (`0.928` vs `C2`, `0.821` vs `ship` at 1T) while Zero-`OutQ16` Reverse `#2392 V4` beat Forward `OutQ16` (`C3`) at 10T (`0.990`) and 12T (`0.968`)—could be unified by eliminating `OutQ16` inside Forward Dense-Anchor construction. The investigation produced **two crisp, complementary results**:

1. **Scoped Obstruction — True Zero-`OutQ16` Forward Transpose (`SeqTape` & `Radix16`, `V1`–`V5`):**
   - Replacing `Slot4 OutQ16` with sequential `u16` thin-run tape (`V1_seq_direct`, `V2_seq_l1buf`, branchless 16B/32B/64B overwriting stores `V5a_seq_b4` / `V5b_seq_b8` / `V5c_seq_b16`) or a 16-bucket coarse-radix slabbed arena (`V3_radix16`, `V3b_radix16_cl64`, `V5d_radix16_b8`) **does** cut deterministic `L3_2M` cache misses (`-9.1%..-16.7%` `DLmr`, `-7.4%..-7.9%` `DLmw`, `-14.7%..-17.3%` `D1mw` on `cold16` Open corpora) and enables exact `O(pos)` zero-Huffman-replay chimeric bailout (`13/13` blocks on `keyed_r13`, winning `0.982x` CPU vs `C2_defoutq`).
   - **However, every Zero-`OutQ16` Forward variant regresses real pinned `wikidata.bz2` CPU by `+13.6%..+29.5%` at 1T (`+10.3%` on `1t_cold16`, `+9.7%` on `par2`)**, and regresses Open corpora by `+16%..+39%`.
   - **Causal mechanism (proved by Stage 1 & Stage 2 Callgrind):** Forward (`F -> L`) construction must transpose `L`-order runs into `F`-order `edges[0..m]`. `Slot4 OutQ16` scatters compact **2-byte** `u16`s into L2-resident 1 KiB chunks in Pass 1, then writes 4-byte `edges` **sequentially** with 8-wide SIMD `vpmovzxwd` in Pass 2 (`~10M Ir`, `~1k Bcm`). `SeqTape` delays the 256-way transpose to Pass 2, scattering **4-byte** `u32`s randomly across 600–900 KiB `edges` (`105k` `L3_2M` write misses) and destroying SIMD `vpmovzxwd` (`+17..31M Ir`, `+75k..251k Bcm` even with 100% branchless 64B stores). `Radix16` pays two 16-way scatters plus `+514..1028 KiB` heap (`+23..33%` slower).

2. **Architectural Breakthrough — Decoupling `OutQ16` from `#2391`'s Per-Block `out.resize(900_016, 0)` `memset` and Cold Recycled `out` Slots (`C2_defoutq`, `V6_priv_hot_outq`, `V6c_out_nomemset`):**
   - Callgrind dissection exposed that `#2391` (`C1_2391_orig`, as screened on i9 in `#2422`) calls `self.open.stream_parts(out, bound)` **before Huffman/MTF** on every block, and `pool.rs` calls `slot.buf.clear()` on every recycled output buffer. On Wikidata ×4 (`1,724` blocks: `932` Open + `792` Non-Open), this executes **`1,724 × 900 KiB = 1.55 GB` of `memset(0)`** (`713 MiB` dead `memset` on Non-Open blocks + `839 MiB` on cold recycled `out` slots across Open blocks).
   - **Deferring `OutQ16` until Open promotion (`C2_defoutq`)** removes all Non-Open `memset(0)` (`-3.0%..-4.3%` `par2` CPU vs `C1_2391_orig` on real `wikidata.bz2`, `0 B` extra heap).
   - **Persistent worker-private zero-memset `OutQ16` (`V6_priv_hot_outq`, `+934 KiB` on Open workers, `0 B` on Non-Open workloads)** eliminates all per-block `memset(0)` after block 0 AND never touches cold recycled `out` buffers before final sequential RLE1+CRC32 emission (`-4.0%..-4.5%` `Ir`, `-19.7%..-23.3%` `Dw`, `-11.6%..-13.5%` `D1mw`, `-17.6%..-20.7%` `Bc` on `cold16` Callgrind).
   - **Zero-extra-heap recycled-slot retention (`V6c_out_nomemset`, `0 B` extra heap)** retains `slot.buf.len()` across `pool.rs` recycling so `out.resize` skips per-block `memset(0)` while keeping the `1.6 MiB` worker footprint.
   - On **real pinned `wikidata.bz2`** (`431` blocks, `209.7 MB`, `COLD64M`):
     - **`1t_cold16` (`n=7`, 16 rotating 1 MiB cold `out` slots):** `V6_priv_hot_outq` beats `C2_defoutq` disjointly by **`0.9541x [0.9450, 0.9838]` CPU** (`6/7` wins, `IQR=0.0437`; `638.2` vs `664.3 ms`) and **`0.9456x` wall** (`1690.5` vs `1807.0 ms`, `IQR=0.0767`), while `V6c_out_nomemset` is neutral (`0.9918x`) because cold recycled `out` slots still miss L2/L3.
     - **`par2` overlapping pool (`n=7`):** `V6_priv_hot_outq` reaches `664.9 ms` CPU / `957.5 ms` wall (**`-6.5%` CPU / `-6.8%` wall vs `#2391`'s `C1_2391_orig`** `711.3 ms` / `1027.8 ms`; **`-24.2%` CPU / `-20.4%` wall vs `C0_ship`** `877.7 ms` / `1202.3 ms`); `V6c_out_nomemset` reaches `658.0 ms` CPU / `965.3 ms` wall (**`-7.5%` CPU / `-6.1%` wall vs `C1_2391_orig`**).
     - **Guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`):** Zero regressions across `records`/`random`/`runs`/`pattern` (`pattern par2` wins `0.9336x [0.8488, 0.9997]`, `5/5`); `outq_buf = 0.0 KiB` on all Non-Open corpora. Only 1-block `onebyte` shows a `+0.59 ms` (`1.046x`) 1-block startup allocation of `407 KiB` `outq_buf` in `V6_priv_hot_outq` (absent in `V6c_out_nomemset`: `1.001x`).

---

## 1. Real Pinned `wikidata.bz2` Results (`209.7 MB`, `431` blocks: `233` Open + `198` Non-Open, `COLD64M`)

### 1a. Stage 3 Confirmation (`data/stage3_confirm_wikidata.txt` & `data/stage3_wikidata.txt`)

| Mode | Arm | Heap (`KiB`) | `outq_buf` (`KiB`) | Wall med (ms) | Wall IQR | Wall (MB/s) | CPU med (ms) | CPU IQR | CPU vs `C2_defoutq` `[95% CI]` | CPU vs `C1_2391_orig` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|---:|
| `1t` (`n=5`) | `C0_ship` | — | — | 2060.5 | 0.173 | 97.1 | 785.5 | 0.009 | 1.261 `[1.171, 1.282]` | 1.187 |
| `1t` (`n=5`) | `C1_2391_orig` | — | 0 | 1788.7 | 0.251 | 111.8 | 661.8 | 0.038 | 1.041 `[0.992, 1.099]` | 1.000 |
| `1t` (`n=5`) | `C2_defoutq` | 1598.2 | 0 | 1729.3 | 0.071 | 115.6 | 635.5 | 0.020 | 1.000 | 0.960 |
| `1t` (`n=5`) | **`V6_priv_hot_outq`** | 2532.1 | 933.9 | **1670.2** | 0.067 | **119.7** | **625.7** | 0.012 | **0.985 `[0.944, 1.020]`** | **0.945** |
| `1t` (`n=5`) | `V5a_seq_b4` | 1592.2 | 0 | 1795.9 | 0.128 | 111.4 | 709.2 | 0.012 | 1.138 `[1.101, 1.176]` | 1.072 |
| `1t_cold16` (`n=7`) | `C2_defoutq` | 1598.2 | 0 | 1807.0 | 0.125 | 110.7 | 664.3 | 0.055 | 1.000 | — |
| `1t_cold16` (`n=7`) | **`V6_priv_hot_outq`** | 2532.1 | 933.9 | **1690.5** | 0.077 | **118.3** | **638.2** | 0.044 | **0.954 `[0.945, 0.984]` (6/7)** | — |
| `1t_cold16` (`n=7`) | `V6c_out_nomemset` | 1598.2 | 0 | 1732.2 | 0.159 | 115.4 | 668.6 | 0.119 | 0.992 `[0.971, 1.023]` | — |
| `1t_cold16` (`n=7`) | `V5a_seq_b4` | 1592.2 | 0 | 1927.0 | 0.147 | 103.8 | 733.8 | 0.041 | 1.103 `[1.055, 1.148]` | — |
| `par2` (`n=7`) | `C0_ship` | — | — | 1202.3 | 0.259 | 166.3 | 877.7 | 0.034 | 1.303 `[1.264, 1.322]` | 1.234 |
| `par2` (`n=7`) | `C1_2391_orig` | — | 0 | 1027.8 | 0.150 | 194.6 | 711.3 | 0.074 | 1.061 `[1.056, 1.082]` | 1.000 |
| `par2` (`n=7`) | `C2_defoutq` | 1601.0 | 0 | 1016.6 | 0.164 | 196.7 | 689.8 | 0.072 | 1.000 | 0.970 |
| `par2` (`n=7`) | **`V6_priv_hot_outq`** | 2534.9 | 933.9 | **957.5** | 0.244 | **208.9** | **664.9** | 0.081 | **0.990 `[0.953, 1.069]`** | **0.935** |
| `par2` (`n=7`) | **`V6c_out_nomemset`** | 1601.0 | 0 | **965.3** | 0.292 | **207.2** | **658.0** | 0.112 | 1.014 `[0.951, 1.030]` | **0.925** |

### 1b. Stage 1 & 2 Zero-`OutQ16` Forward Variant Sweep (`wikidata.bz2` 1T `COLD64M`, `n=7`)

| Arm | Mechanism | Heap (`KiB`) | CPU med (ms) | CPU vs `C2_defoutq` `[95% CI]` |
|---|---|---:|---:|---|
| `C2_defoutq` | Deferred `Slot4 OutQ16` | 1598.2 | 636.0 / 666.1 | `1.000` |
| `V1_seq_direct` (Stage 1) | `SeqTape` (`Vec::push`) + scalar branchy wire | 1592.2 | 742.4 | `1.169 [1.144, 1.190]` |
| `V2_seq_l1buf` | `SeqTape` + 8 KiB `[[u32; 8]; 256]` staging | 1592.2 | 794.5 | `1.260 [1.235, 1.267]` |
| `V3_radix16` | 16-bucket slabbed radix + 16-stream wire | 2620.2 | 773.0 | `1.235 [1.201, 1.245]` |
| `V3b_radix16_cl64` | 16-bucket radix + 1 KiB CL64 staging | 2620.2 | 813.6 | `1.295 [1.275, 1.312]` |
| `V1_seq_direct` (Stage 2) | `SeqTape` (slice-write, `-10M Ir`) + scalar wire | 1592.2 | 750.4 | `1.136 [1.081, 1.166]` |
| `V5a_seq_b4` | `SeqTape` + branchless 16B overwrite (`w <= 4`) | 1592.2 | 745.0 | `1.140 [1.113, 1.169]` |
| `V5b_seq_b8` | `SeqTape` + branchless 32B overwrite (`w <= 8`) | 1592.2 | 772.1 | `1.146 [1.113, 1.259]` |
| `V5c_seq_b16` | `SeqTape` + 100% branchless 64B overwrite | 1592.2 | 792.1 | `1.205 [1.141, 1.220]` |
| `V5d_radix16_b8` | `Radix16` + branchless 32B overwrite | 2620.2 | 794.6 | `1.183 [1.131, 1.231]` |

---

## 2. Deterministic Callgrind `L3_2M` (8W i9-Slice) & Branch-Sim Dissection

`--I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --branch-sim=yes`, `cold16` 16-slot ring, `--no-sha` ([data/callgrind_stage2_l3.tsv](data/callgrind_stage2_l3.tsv), [data/callgrind_final_l3.tsv](data/callgrind_final_l3.tsv)):

| Corpus | Arm | `Ir` | `Dw` | `D1mr` | `D1mw` | `DLmr` (`L3_2M`) | `DLmw` (`L3_2M`) | `Bc` | `Bcm` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `C2_defoutq` | 221.1M | 42.56M | 2,206k | 1,138k | 41,657 | 581,888 | 47.86M | 461.1k |
| `keyed_r08` | **`V6_priv_hot_outq`** | **211.2M (-4.5%)** | **32.66M (-23.3%)** | 2,204k | **984k (-13.5%)** | 41,680 | 610,135 (+4.9%) | **37.96M (-20.7%)** | **461.0k** |
| `keyed_r08` | `V5a_seq_b4` | 231.4M (+4.7%) | 34.58M (-18.8%) | **2,165k** | **942k (-17.3%)** | **37,906 (-9.0%)** | **538,914 (-7.4%)** | 41.24M | 504.9k (+43.8k) |
| `open_mid_rn` | `C2_defoutq` | 338.1M | 68.56M | 3,294k | 1,797k | 56,035 | 961,876 | 76.54M | 814.5k |
| `open_mid_rn` | **`V6_priv_hot_outq`** | **324.6M (-4.0%)** | **55.06M (-19.7%)** | 3,288k | **1,587k (-11.6%)** | 56,166 | 986,198 (+2.5%) | **63.04M (-17.6%)** | **814.5k** |
| `open_mid_rn` | `V5a_seq_b4` | 355.6M (+5.2%) | 58.25M (-15.0%) | **3,237k** | **1,532k (-14.7%)** | **46,702 (-16.7%)** | **886,626 (-7.8%)** | 67.87M | 889.7k (+75.2k) |

**Key L3 trade-off revealed by Callgrind:**
- `V6_priv_hot_outq` cuts `Ir` (`-4.0%..-4.5%`), `Dw` (`-19.7%..-23.3%`), `D1mw` (`-11.6%..-13.5%`), and `Bc` (`-17.6%..-20.7%`) with zero `Bcm` penalty, but adding a separate `934 KiB` `outq_buf` slightly raises `L3_2M` write misses (`+2.5%..+4.9%`) on a strict 2 MiB slice when `edges (600K) + tape (300K) + outq_buf (934K) + out (900K) > 2 MiB`.
- `V6c_out_nomemset` keeps `0 B` extra worker heap (`1.6 MiB` footprint) while eliminating per-block `memset(0)` on multi-block streams once slots warm (`par2` Wikidata `658.0 ms`, `-7.5%` vs `C1_2391_orig`), trading away `V6_priv_hot_outq`'s L2-hot private `outq_buf` locality on cold slots (`1t_cold16`: `0.992x` vs `V6` `0.954x`).
- **This exact `V6_priv_hot_outq` (`+934 KiB/worker`, L2-hot private `OutQ16`) vs `V6c_out_nomemset` (`0 B` extra heap, no-clear recycled `out`) vs `C2_defoutq` vs `C1_2391_orig` trade-off is high-value to settle on the physical i9-10900K at `4/8/10/12T`!**

---

## 3. Guards & `text` Summary (`data/stage3_guards_and_text.txt`, `COLD64M`)

| Corpus | Mode | `C0_ship` CPU (ms) | `C1_2391_orig` CPU (ms) | `C2_defoutq` CPU (ms) | `V6_priv_hot_outq` vs `C2` (`outq_buf`) | `V6c_out_nomemset` vs `C2` |
|---|---|---:|---:|---:|---|---|
| `text` | 1T | 97.0 | 141.9 | 140.7 | 1.0085 (934 KiB, 1 chimeric blk) | 1.0168 (0 B) |
| `text` | par2 | 123.6 | 147.8 | 148.3 | 1.0262 `[0.966, 1.045]` (0 B) | 0.9994 (0 B) |
| `records` | 1T | 218.3 | 210.7 | 208.8 | 1.0116 `[0.967, 1.022]` (0 B) | 1.0034 (0 B) |
| `records` | par2 | 226.9 | 217.8 | 220.6 | **0.9789** `[0.965, 1.036]` (0 B) | 0.9927 (0 B) |
| `random` | 1T | 188.6 | 183.5 | 183.7 | 1.0003 `[0.992, 1.019]` (0 B) | 1.0005 (0 B) |
| `random` | par2 | 195.1 | 188.4 | 186.9 | 1.0101 (0 B) | 0.9964 (0 B) |
| `runs` | 1T | 5.17 | 8.24 | 8.05 | 0.9977 `[0.958, 1.051]` (0 B) | 0.9865 (0 B) |
| `runs` | par2 | 9.35 | 8.16 | 8.11 | **0.9696** `[0.555, 1.063]` (0 B) | **0.9265** (0 B) |
| `pattern` | 1T | 49.25 | 10.95 | 10.85 | 0.9948 `[0.985, 1.022]` (934 KiB) | 1.0111 (0 B) |
| `pattern` | par2 | 75.60 | 14.48 | 15.09 | **0.9336 `[0.849, 1.000]` (5/5)** | **0.9341** `[0.792, 1.097]` |
| `onebyte` | 1T | 7.76 | 11.22 | 10.94 | 1.0464 (1-blk +407 KiB init) | 1.0010 (0 B) |

---

## 4. Actionable Next Step (`PERFORMANCE-POLICY.md §2c` / `#2397` Physical i9 Continuation)

Respecting existing physical validation holds (`forward-slot4-i9-transfer-run`, `segmented-u24-i9-transfer`, `decoder-composition--a6a-v2-wall-screen`, `dense-anchor-crossover`), no workstation queue entry or `bench/composition-transfer/` edit is touched here. Two concrete, low-effort physical continuations follow directly from this work:

1. **Immediate separable improvement for `#2391` / `dense-anchor-crossover`:**
   - Adopt **deferred `OutQ16` initialization (`C2_defoutq`)** unconditionally (eliminates `713 MiB` of dead Non-Open `memset(0)` on Wikidata ×4 at `0 B` heap cost and `~10` LOC).
   - Include a bounded §2c physical i9-10900K paired wall-time comparison (`t ∈ {1, 4, 8, 10, 12}` on Wikidata ×4 + `text` + guards, ~10 min) of **`C1_2391_orig` vs `C2_defoutq` vs `V6_priv_hot_outq` vs `V6c_out_nomemset`** (and `V6_priv_hot_outq` with a compact `640 KiB` cap if `10T/12T` L3 pressure favors smaller worker footprint).
2. **Closed design branch (do not repeat):**
   - Do not pursue `SeqTape` or `Radix16` Zero-`OutQ16` Forward transpose (`V1`–`V5`) to replace `Slot4 OutQ16` in Forward Open construction unless an orthogonal SIMD scatter primitive eliminates the 4-byte `edges` scatter + `vpmovzxwd` instruction gap (`+10%..+17%` CPU on real Wikidata).
