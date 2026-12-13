# Direct Zero-`syms` Composed Huffman + RLE2 + MTF Acquisition (`fused-huff-rle2-mtf-acquisition`)

- **Investigation:** `decoder-composition--fused-huff-rle2-mtf-acquisition`
- **Mechanism:** `l1-chunk-fused-huff-rle2-mtf-runs`
- **Base pin (`origin/master`):** `a61c06378b1e` (0 `src/` changes since preserved prototype base `ece864ec2f2e`; preserved prototype recovered from `origin/preserve/20261212T163952Z-fef7c5/fused-huff-rle2-mtf-acquisition@955fb4771`)
- **Frozen protocol:** [PROTOCOL.md](PROTOCOL.md)
- **Raw paired data:** [results.json](results.json)
- **Hardware & evidence boundary:** Shared 2-vCPU Intel Xeon @ 2.30 GHz Linux VM (`AVX2/BMI1/BMI2/PCLMULQDQ`), Rust `1.99.1` (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat`), plus deterministic Callgrind i9-slice cache/branch simulation (`D1=32 KiB, 8-way`, `I1=32 KiB, 8-way`, `LL=2 MiB, 16-way`, `--branch-sim=yes`). All timings are VM diagnostics only, **not** physical i9-10900K measurements. Zero edits to repository `src/`; zero workstation queue spend.

## Verdict (Against Frozen Decision Rules in `PROTOCOL.md`)

- **Overall investigation verdict: SCOPED STOP** (no workstation i9 queue slot or production port justified on today's decoder).
- **Arm `F1` (L1d micro-chunked `u8`-bitmap fusion, zero `syms: Vec<u16>`, zero heap bitmaps):**
  - After one justified diagnostic refinement (Attempt 2 below), `F1` passes 100% byte-exactness and malformed-input parity and cuts **L1d/L3 cache traffic dramatically**: `D1mr` **-65.85%**, `D1mw` **-57.56%**, `DLmw` **-55.37%** on `wikidata.bz2` `stage` (and **-25.95% whole-decode `DLmw`** in `seq`), with `-34.64%` handover bytes (`49.96 MB -> 32.65 MB`) and `-0.9..-1.8 MiB` peak RSS (`VmHWM`).
  - On `text.bz2` (`900 KiB` blocks) and `runs.bz2`, `stage F1` wins **0.8923×** (`[0.8781, 0.9005]`, `7/7`, `DLmw -75.8%`) and **0.7286×** (`7/7`), and `seq F1` wins **0.9661×** (`6/7`) on `text.bz2` and **0.9800×** (`6/7`) on `records.bz2`.
  - **Why `F1` STOPS under frozen Rule 1:** On `wikidata.bz2`, eliminating `syms: Vec<u16>` + heap bitmaps removes only **-2.01% of instructions** (`780.56 M -> 764.86 M Ir`, `-15.70 M Ir`), leaving `wikidata` paid `stage` CPU at **1.0022×** (`[0.9911, 1.0127]`, `4/9` — well short of the `<= 0.90×` gate), while high-entropy `alpha = 258` guard corpora regress above `1.02×` (`records` `1.0669×`, `random` `1.0580×` on `stage`). Inside parallel `pooled.rs` (PSHL) on 2 vCPUs, `F1` ties CPU (**0.9942×..1.0102×**) while saving ~1 MiB RSS.
- **Arm `F2a` (Direct register-fused collective action LUT, `B=10`, `u64` / 8 KiB per table): FROZEN STOP.** `2.2618×` paid `stage` CPU (`321.06` vs `141.64 ms`), `2.277×` Callgrind `Ir` (`1,777.0 M` vs `780.6 M`), `4.222 M` indirect branch mispredictions (`Bim`) from the unpredictable 50%/38%/9% action-kind mix, plus `6 × 8 KiB = 48 KiB > 32 KiB` L1d thrash (`D1mr = 2.89 M`).
- **Arms `F2b10` & `F2b11` (Pre-bitmapped literal-packed collective LUT, `u64` 8/16 KiB per table, `u128` bit accumulators): FROZEN STOP.** Although `F2b11` cuts LUT steps by `-8.14%` on `wikidata` (`12.01 M -> 11.04 M`) and `-9.33%` on `text`, `F2b10` runs at `1.7641×` stage CPU (`Ir = 1,828.8 M` = `2.343×`, `D1mr = 2.94 M` = `5.7×` Huffman L1d misses because `6 × 8 KiB = 48 KiB > 32 KiB L1d` and `u128` bit-accumulator shifts dominate) and `F2b11` runs at `1.8911×`.
- **Arm `F3` (End-to-end entropy-to-Open direct `FoldSink` fusion, zero `syms`, zero `runs: Vec<u16>`): FROZEN STOP (CPU) with strong L3 finding.** Folds all `233/233` Wikidata Open blocks with `0` fallbacks (`fb=0`) and cuts whole-decode Callgrind **`DLmw` by -98.15%** (`9.81 M -> 0.18 M`, 54× lower L3 writeback traffic on a 2 MiB L3 slice) and peak RSS by `-1.58..-1.65 MiB`, but loses on paid CPU (`seq`: `1.0147×`, `pool w=2`: `1.0447×..1.0465×`, `records`: `1.5499×`) and Callgrind `Ir` (`3,990.9 M` vs `3,553.3 M`, `+12.3%`) because `OpenCells::FoldSink::flush_batch_no_epoch` (`448.7 M Ir`) costs `+114.7 M Ir` more than `process_chunk_slot8` (`334.0 M Ir`) plus `buf.resize`/`unrle_in_place` memory clears/copies (`+289 M Ir`).
- **Architecture & Premise Reconsideration (`#3173`, `#3183`, `#3153`, `#3097`):**
  - Moving RLE2+MTF onto `BzReader`'s sole serial scanner (`bz_f1`) cuts handover bytes `-34.6%` (`49.96 -> 32.65 MB`), peak RSS `-45.7%..-60.9%` (`44.5 -> 24.1 MiB` at `w=1`, `65.3 -> 25.6 MiB` at `w=2`), and total CPU `-8.5%..-13.3%` on 2 vCPUs (partly removing `BzReader::parallel`'s extra feeder thread and `4*W` slot copies), **but doubles the serial scanner's CPU (`147 ms` vs `~70 ms`)**, causing `bz_w2` wall time to regress `1.270×` (`617` vs `481 ms`)! Consistent with `#3153` and `#3097`, any fused front belongs strictly inside **parallel workers (`pooled.rs` / PSHL)**, never on a sole serial issuer.
  - Consistent with the overnight review (`2026-12-13-validation-and-implementation-review.md`), eliminating intermediate descriptions (`syms: Vec<u16>`, heap bitmaps) only removes `~2.0%` of instructions (`~5 M Ir` AVX2 `vpmovzxbw` + `~10 M Ir` AVX2 Pass-1 bitmaps out of `780.6 M Ir`). Substantially cheaper entropy+MTF acquisition requires attacking the two actual instruction sinks: the `~255 M Ir` 10-bit Huffman LUT loop (`~21 Ir/step`) and the `~385 M Ir` per-literal 128-bit AVX2 MTF shuffle loop (`~25 Ir/literal`) — **without** exceeding 32 KiB L1d (`<= 4 KiB/table`) or introducing unpredictable per-step action branches.

## 1. Verification, Bug Fixes & Codegen Audit

Recovered from `origin/preserve/20261212T163952Z-fef7c5/fused-huff-rle2-mtf-acquisition@955fb4771` (which had not yet been compiled or verified).

### Correctness Fixes Applied Before Measurement
1. **`PbHuff` (`F2b`) `PB_SUB` bit-field overlap (`fused_entropy.rs`):** `PB_SUB` previously packed `sub_off` in bits `0..15`, colliding with `sym_cnt` in bits `4..7` whenever `sub_off >= 16` and causing `decode_run_f2b` to misparse sub-table entries as fast multi-symbol hits (`SelectorOverrun` on `wikidata.bz2`). Relocated `sub_off` to bits `8..23` and `d_w` to bits `24..27` so bits `4..7` (`sym_cnt`) stay strictly `0`.
2. **`PbAcc::flush` mid-batch EOB upper-64-bit drop (`fused_entropy.rs`):** When EOB fired inside a 4-step unrolled batch with `bit_pos >= 64`, `flush()` zeroed `lit_words[wi + 1]` / `one_words[wi + 1]` instead of writing `(lit_acc >> 64) as u64` and `(one_acc >> 64) as u64`. Fixed to preserve both 64-bit halves before setting the sentinel bit.
3. **Malformed-input `br.overran()` precedence (`fused_system.rs`):** Matched `src/lib.rs:1076` by checking `if br.overran()` (`ErrorKind::Truncated`) before unwrapping `read_item_*` / `parse_header_into` errors across all sequential arms (`decode_seq_s0/f1/f2a/f2b/f3_clean`).
4. **Synthetic test Case B RLE1 length (`driver.rs`):** Adjusted the 10-digit pure-run test stream from `n = 1689` (`1689 % 5 == 4`, which legitimately triggers `RunUnfinished`) to `n = 1177` (`1177 % 5 == 2`).
5. **High-resolution process CPU timing (`driver.rs`):** Replaced 10 ms `/proc/self/stat` ticks with post-join nanosecond `CLOCK_PROCESS_CPUTIME_ID` (zero `#3151` staleness since `std::thread::scope` joins all workers before sampling).

### Exactness & Malformed-Input Gate: 100% PASS
- **Real corpora (`S0` vs `F1`, `F2a`, `F2b10`, `F2b11`, `F3`, `pool_{s0,f1,f2b10,f2b11,f3}`, `bz_{f1,f2b10}`, and Python `bz2` reference SHA-256):**
  - `wikidata.bz2` (compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B`, decoded SHA-256 prefix `3f075e30f4f8c734`, fold `d5d1ea4aaa33c383`): **PASS** (`F3` folded `233/431`, `fb=0`).
  - `text.bz2` (7 blocks, `6,000,000 B`, SHA-256 `2dcb1aac4abac0e9`, fold `7ed7b1b35be56ad7`): **PASS**.
  - `runs.bz2` (1 block, `2,986,900 B`, SHA-256 `f18794754ea2e738`, fold `0def655bd16b94d7`): **PASS**.
  - `random.bz2` (3 blocks, `2,500,000 B`, SHA-256 `a362936489b2729a`, fold `1e8b68617665f80e`): **PASS**.
  - `records.bz2` (4 blocks, `2,800,000 B`, SHA-256 `158eecc35d5bc771`, fold `e3ca68597a424809`): **PASS**.
- **Synthetic boundary cases:** `chunk_boundary_run_and_sym256` (`4128 B`), `zero_literal_opening_run_only` (`942 B`), `single_byte_block` (`1 B`): **3/3 PASS** across all arms.
- **Malformed-input `ErrorKind` parity suite:** `Empty`, `NotBz2` (short & magic), `BadBlockMagic`, `Randomised`, `Truncated` (mid-header & mid-payload), `BlockCrc`, `StreamCrc`, `BadOrigPtr`, `RunTooLong` (intra-chunk & cross-chunk), `BlockTooLong`, `SelectorOverrun`, `compound_run_too_long_then_truncated -> Truncated`, `compound_block_too_long_then_selector_overrun -> SelectorOverrun`: **16/16 PASS** across `S0`, `F1`, `F2a`, `F2b10`, `F2b11`, `F3`, and `Pool_F1`.

## 2. Append-Only Experiment Log: Attempt 1 (Baseline Prototype) → Attempt 2 (Diagnostic Refinement)

### Attempt 1 (Preserved Prototype Baseline)
Initial pilot (`n=3`) and Callgrind on `wikidata.bz2` `stage` revealed:
- `F1` already cut `D1mr` `-65.8%`, `D1mw` `-57.5%`, `DLmw` `-51.2%`, and handover bytes `-34.6%`, **but** executed `+168.36 M` extra `Ir` (`948.93 M` vs `780.56 M`, `1.243×` VM CPU).
- `objdump -dC` + `callgrind_annotate` pinned 100% of `F1`'s `+168.4 M Ir` to four prototype defects:
  1. `steps_count += 1` inside the hot Huffman loop (`+39.2 M Ir`, `+13.6 M Dw`).
  2. Per-literal `span > 22` and `total_rows > max_len` checks inside `drain_bitmaps_avx2` instead of `src/runs.rs::front_avx2`'s cold-`CAP` / end-of-block `cnt` sum (`+121 M Ir`, `+29 M Bc`, `+15 M` stack loads).
  3. Non-AVX2 calls (`emit_run_into_runs`, `runs_vec.reserve`, `switch_runs_to_column`) inside the `#[target_feature(enable="avx2,...")]` function while `idx: __m256i` was live (`28 vzeroupper` stalls in `drain_u8_chunk_f1`).
  4. `F3` flushed `sink.batch` twice per chunk (`F3_BATCH_CAP = 512`) inside the AVX2 MTF loop and attempted `fold_from_bits_f3` on all 198 tiny tail blocks (`fb = 198`), and `read_item_f1` called `ll_out.clear()` on Runs blocks, forcing `OpenCells::invert_runs` to `memset` `+39.6 M` extra `Ir` on `seq`.

### Attempt 2 (One Justified Diagnostic Refinement per `PROTOCOL.md` Rule 1)
1. Removed hot-loop `steps_count` writes from `decode_run_f1` and switched `decode_run_f1`/`decode_run_f3` to `#[target_feature(enable = "bmi2")]` (matching `src/block.rs::decode_runs_bmi2`, `0 vzeroupper`).
2. Split `drain_bitmaps_avx2` into a zero-call, zero-`vzeroupper` `drain_bitmaps_runs_avx2<SEQ_LITS, HAS_256>` leaf matching `src/runs.rs::front_avx2` (pre-reserved `runs_vec` once per block, inline `open_run`, end-of-block `cnt` sum for `BlockTooLong`, `span > 22` gated under `total > CAP`, `s < 33` when `alpha < 258`) plus a `#[cold]` `drain_bitmaps_col_avx2`.
3. Split `F3` into a zero-call, zero-`vzeroupper` `fill_f3_batch_avx2` leaf with `F3_BATCH_CAP = 1056` and a single post-chunk `sink.batch(&batch[..bi], injective)`, gated `try_fold` on `hdr.n_sel >= 100` (`fb: 198 -> 0`), and guarded `ll_out.clear()` on `sc.mtf.column_mode`.
4. **Effect of Attempt 2:** `stage F1` `Ir` dropped `-184.07 M` (`948.93 M -> 764.86 M`, **-2.01% below `S0`**), `Bc` dropped `-29.45 M` (`113.80 M -> 84.35 M`, **-4.51% below `S0`**), `seq F1` `Ir` dropped `-39.61 M` (`3,577.23 M -> 3,537.62 M`, **-15.69 M below `S0`**), and `stage F1` VM CPU improved from `1.243×` to `1.002×` (`0.892×` on `text.bz2`).

## 3. Deterministic Callgrind Results (`D1=32K / I1=32K / LL=2M`, `--branch-sim=yes`)

### A. Stage-Only (`scan + front` → `Runs`/`ll`)

| Corpus & Arm | `Ir` | vs `S0` | `Bc` | `Bcm` | `Bim` | `D1mr` | vs `S0` | `D1mw` | vs `S0` | `DLmw` | vs `S0` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` `S0` | 780,562,367 | 1.000× | 88,331,272 | 2,300,867 | 366 | 2,362,403 | 1.000× | 1,539,447 | 1.000× | 36,768 | 1.000× |
| `wikidata` `F1` (Att. 1) | 948,925,080 | 1.216× | 113,799,670 | 2,370,477 | 364 | 806,895 | 0.342× | 654,510 | 0.425× | 17,946 | 0.488× |
| **`wikidata` `F1` (Att. 2)** | **764,859,115** | **0.980×** | **84,348,373** | **2,358,145** | **371** | **806,819** | **0.342×** | **653,392** | **0.424×** | **16,411** | **0.446×** |
| `wikidata` `F2b10` | 1,828,840,584 | 2.343× | 195,798,246 | 4,840,039 | 394 | 2,942,931 | 1.246× | 867,450 | 0.563× | 20,587 | 0.560× |
| `wikidata` `F2a` | 1,776,960,946 | 2.277× | 206,226,303 | 6,304,593 | 4,222,461 | 2,888,750 | 1.223× | 1,030,313 | 0.669× | 18,793 | 0.511× |
| `text` `S0` | 102,349,411 | 1.000× | 11,575,898 | 305,563 | 368 | 302,271 | 1.000× | 190,158 | 1.000× | 64,625 | 1.000× |
| **`text` `F1` (Att. 2)** | **100,201,212** | **0.979×** | **10,981,958** | **313,008** | **374** | **101,154** | **0.335×** | **77,452** | **0.407×** | **15,662** | **0.242×** |
| `text` `F2b10` | 198,582,396 | 1.940× | 17,072,669 | 543,647 | 393 | 390,787 | 1.293× | 89,641 | 0.471× | 16,535 | 0.256× |

### B. Whole-Decoder Sequential (`seq` on `wikidata.bz2`, 431 blocks, 209.7 MB decoded)

| Arm | `Ir` | vs `S0` | `Bc` | `Bcm` | `D1mr` | `D1mw` | `DLmr` | `DLmw` | vs `S0` `DLmw` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq S0` | 3,553,303,205 | 1.000× | 634,324,802 | 14,300,203 | 56,034,690 | 20,063,098 | 245,302 | 9,806,592 | 1.000× |
| **`seq F1` (Att. 2)** | **3,537,615,520** | **0.996×** | **630,360,551** | **14,237,459** | **54,523,400** | **19,162,982** | **243,583** | **7,262,045** | **0.741× (-25.95%)** |
| `seq F3` (Att. 2) | 3,990,878,538 | 1.123× | 921,443,899 | 13,813,064 | 58,661,613 | 15,878,669 | 191,242 | 181,748 | **0.019× (-98.15%)** |

## 4. Paid Paired Alternating VM Benchmarks (2-vCPU Xeon Diagnostic)

All cells run alternating paired rounds (`n=9` for `stage wikidata`, `n=7` for `seq`/`bz`/`pool x1`/guards, `n=5` for `pool x4`), reporting post-join `CLOCK_PROCESS_CPUTIME_ID` median CPU, exact binomial 95% CI on paired CPU ratio (`arm / s0`), wins, wall median, and peak `VmHWM` RSS. Full raw samples in [results.json](results.json).

### A. Paid Stage (`scan + front` → `Runs`/`ll`)

| Corpus | Arm | Med CPU (ms) | Paired CPU Ratio [95% CI] | Wins | Peak RSS (KiB) | Verdict |
|---|---|---:|---:|---:|---:|---|
| `wikidata` (`n=9`) | `s0` | 141.64 | 1.0000× | — | 14,728 | control |
| `wikidata` (`n=9`) | **`f1`** | **141.42** | **1.0022× [0.9911, 1.0127]** | 4/9 | **13,872** | **STOP** (`> 0.90×`) |
| `wikidata` (`n=9`) | `f2a` | 321.06 | 2.2618× [2.2533, 2.2701] | 0/9 | 13,944 | **STOP** |
| `wikidata` (`n=9`) | `f2b10` | 250.45 | 1.7641× [1.7551, 1.7787] | 0/9 | 13,820 | **STOP** |
| `wikidata` (`n=9`) | `f2b11` | 268.37 | 1.8911× [1.8727, 1.9123] | 0/9 | 13,840 | **STOP** |
| `text` (`n=7`) | `s0` / **`f1`** / `f2b10` | 21.06 / **18.75** / 30.07 | **0.8923× [0.8781, 0.9005]** / 1.4266× | **7/7** / 0/7 | 5,940 / **4,116** / 4,036 | `f1` wins `-10.8%` |
| `records` (`n=7`) | `s0` / `f1` / `f2b10` | 13.84 / 14.77 / 19.26 | 1.0669× [1.0568, 1.0718] / 1.3910× | 0/7 / 0/7 | 4,192 / 4,436 / 4,360 | guard `> 1.02×` |
| `random` (`n=7`) | `s0` / `f1` / `f2b10` | 41.78 / 44.63 / 59.46 | 1.0580× [1.0527, 1.0789] / 1.4141× | 0/7 / 0/7 | 7,072 / **5,216** / 5,224 | guard `> 1.02×` |
| `runs` (`n=7`) | `s0` / **`f1`** / `f2b10` | 0.07 / **0.05** / 0.09 | **0.7286× [0.7067, 0.7391]** / 1.2319× | **7/7** / 0/7 | 1,928 / 1,948 / 1,824 | `f1` wins `-27.1%` |

### B. Whole-Decoder Composition (`seq`, `BzReader`, and `pooled.rs` PSHL)

| Mode & Corpus | Arm | Med CPU (ms) | Paired CPU Ratio [95% CI] | Wins | Med Wall (ms) | Peak RSS (KiB) | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| `seq wikidata` (`n=7`) | `s0` | 672.88 | 1.0000× | — | 1694.51 | 17,296 | control |
| `seq wikidata` (`n=7`) | `f1` | 677.35 | 1.0027× [0.9928, 1.0092] | 2/7 | 1744.99 | 16,912 | tie CPU, `-384 KiB` RSS |
| `seq wikidata` (`n=7`) | `f3` | 681.02 | 1.0147× [0.9771, 1.0431] | 2/7 | 1569.31 | **15,716** | `-1.58 MiB` RSS, `-98.2% DLmw` |
| `seq text` (`n=7`) | `s0` / **`f1`** / `f3` | 55.27 / **53.15** / 56.74 | **0.9661× [0.9436, 0.9938]** / 1.0291× | **6/7** / 0/7 | 59.77 / **55.77** / 61.34 | 18,056 / **16,256** / 16,324 | `f1` `-3.4%` CPU, `-1.8 MiB` RSS |
| `seq records` (`n=7`) | `s0` / **`f1`** / `f3` | 31.76 / **31.13** / 48.42 | **0.9800× [0.9549, 0.9887]** / 1.5499× | **6/7** / 0/7 | 32.53 / **31.71** / 49.08 | 13,216 / 12,084 / 11,628 | `f3` Open bailout hurts `records` |
| `seq random` (`n=7`) | `s0` / `f1` / `f3` | 59.30 / 62.51 / 62.84 | 1.0428× / 1.0581× | 0/7 / 1/7 | 60.00 / 63.71 / 64.27 | 14,116 / 14,048 / 14,056 | Column switch cost |
| `seq runs` (`n=7`) | `s0` / `f1` / **`f3`** | 2.36 / 2.39 / **2.28** | 0.9881× / **0.9662×** | 4/7 / **6/7** | 2.61 / 2.36 / **2.33** | 5,568 / 5,536 / 5,500 | |
| `bz w=1 wikidata` (`n=7`) | `s0` / **`f1`** / `f2b10` | 756.66 / **695.07** / 812.45 | **0.9155× [0.9050, 0.9307]** / 1.0775× | **7/7** / 0/7 | 701.09 / **617.41** / 838.54 | 44,488 / **24,136** / 23,452 | `f1`: `scan=148.1 ms`, `work=494.1 ms` |
| `bz w=2 wikidata` (`n=7`) | `s0` / `f1` / `f2b10` | 805.78 / **694.01** / 805.19 | **0.8671× [0.8568, 0.8706]** / 1.0064× | **7/7** / 2/7 | **480.89** / 617.13 / 766.00 | 65,348 / **25,572** / 25,336 | serial scanner doubles -> wall `1.270×` |
| `pool w=1 win=2 x1` (`n=7`) | `s0` / **`f1`** / `f3` | 671.23 / **667.69** / 701.74 | **0.9942× [0.9898, 1.0096]** / 1.0463× | 5/7 / 0/7 | 708.99 / 710.82 / 733.71 | 19,032 / 18,672 / **18,396** | `f1` CPU tie, `-360 KiB` RSS |
| `pool w=2 win=2 x1` (`n=7`) | `s0` / `f1` / `f3` | 687.33 / 692.92 / 719.53 | 1.0081× [0.9959, 1.0689] / 1.0465× | 3/7 / 0/7 | 514.42 / 567.98 / 574.65 | 24,432 / 23,472 / **22,896** | `f1` `-960 KiB`, `f3` `-1.54 MiB` RSS |
| `pool w=2 win=4 x1` (`n=7`) | `s0` / `f1` / `f3` | 687.14 / **686.94** / 716.32 | 1.0007× [0.9983, 1.0036] / 1.0447× | 3/7 / 0/7 | 457.58 / **425.93** / 452.71 | 27,948 / 26,992 / **26,460** | `f1` `-956 KiB` RSS |
| `pool w=2 win=2 x4` (`n=5`) | `s0` / `f1` / `f3` | 2734.70 / 2750.60 / 2853.90 | 1.0102× [0.9927, 1.0156] / 1.0429× | 1/5 / 0/5 | 3151.83 / 3181.90 / 3148.34 | 59,376 / 58,452 / **57,712** | 838.8 MB decoded; `-0.9..-1.7 MiB` RSS |
| `pool w=2 win=4 x4` (`n=5`) | `s0` / **`f1`** / `f3` | 2806.21 / **2787.91** / 2934.53 | **0.9959× [0.9855, 1.0150]** / 1.0458× | 3/5 / 0/5 | 2883.16 / 2924.52 / 3269.45 | 62,944 / 61,936 / **61,296** | 838.8 MB decoded; `-1.0..-1.6 MiB` RSS |

## 5. Why This Investigation Closes the Zero-`syms` Fusion Question Sharply

1. **Exact instruction budget of `syms: Vec<u16>`:** Shipped `S0` spends `780.56 M Ir` on `wikidata.bz2` entropy + RLE2 + MTF. Eliminating `syms: Vec<u16>` (49.96 MB) and heap `lit`/`one: Vec<u64>` removes **exactly 15.70 M `Ir` (-2.01%)** (`~5 M Ir` from AVX2 `vpmovzxbw` widening in `Patches::flush`, `~10 M Ir` from AVX2 Pass-1 `u16` bitmap extraction). The remaining `764.86 M Ir` is dominated by the 10-bit Huffman LUT loop (`~255 M Ir`) and the per-literal 128-bit AVX2 MTF shuffle loop (`~385 M Ir`).
2. **Real cache-traffic benefit vs CPU ceiling:** `F1` cuts `D1mr` by `-65.85%`, `D1mw` by `-57.56%`, `DLmw` by `-55.37%` (`-75.8%` on `text.bz2`), and whole-decode `DLmw` by `-25.95%`. On 1–2 threads where a single block's `~116 KiB` `syms` buffer fits inside the 256 KiB private L2 cache, those L1d misses hide behind serial Huffman/MTF data dependencies on Wikidata (yielding `1.002×` CPU on `wikidata`, while winning `0.892×` on 900 KiB-block `text.bz2` whose `syms` buffer spills L2!). On an 8–10 core PSHL machine where shared L3/DRAM bandwidth binds, `F1`'s `-26%` whole-decode L3 writeback reduction could offer a modest secondary traffic win, **but** its `-2%` `Ir` ceiling and `+6%` `records`/`random` guard regression do not justify an i9 slot or production complexity ahead of mechanisms that actually cut the `~255 M Ir` Huffman loop or the `~385 M Ir` per-literal MTF loop.
3. **Why collective wider LUTs (`F2a`, `F2b10`, `F2b11`) failed:** Both required `u64` entries (`8 KiB` at `B=10`, `16 KiB` at `B=11`), pushing 6 active tables to `48–96 KiB > 32 KiB L1d` (`5.7×` Huffman `D1mr`), and either suffered `4.22 M` indirect branch mispredictions on action dispatch (`F2a`) or `+1.0 B Ir` of `u128` bitmap shifts (`F2b`). Any future collective Huffman+MTF action must fit `<= 4 KiB/table` (`<= 24 KiB` total for 6 tables) and remain branchless across the symbol mix.

## Reproduction

```bash
python3 research/composition-probes/fused-huff-rle2-mtf-acquisition/build.py stock
./target/fused-huff-rle2-mtf-acquisition/driver_stock verify <corpora_dir>
python3 research/composition-probes/fused-huff-rle2-mtf-acquisition/run_bench.py
```
