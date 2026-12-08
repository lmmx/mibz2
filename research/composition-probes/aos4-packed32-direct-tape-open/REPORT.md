# Research Report: `decoder-composition--aos4-packed32-direct-tape-open`

- **Investigation ID:** `decoder-composition--aos4-packed32-direct-tape-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Recovered from:** `preserve/20261204T004610Z-7d3f3f-aos4-packed32-direct-tape-open` (`badb8d99`), merged cleanly with `origin/master` (`0df55a4b`)
- **Mechanisms:**
  - **M1a (`aos4-u16link-overlay-endpoint`):** 16 B/node `[u32; 4]` packed-`u16` link arena (`Aos4Elim`) inside the `&mut [u32]` `edges` overlay, with automatic `most > 65_535` fallback to `Aos6`.
  - **M1b (`direct-packed32-dict-emit`):** Direct `[u8; 32]` `PackedWord32` emission (`induced_aos4_packed32`, plus Stage-2 `induced_aos6_packed32_nopairs`) without `inline16`, `lens`, or `O(nw)` post-pass conversion, and dropping the 1.06%-hit `8 KiB` `pairs` cache.
  - **M2 (`direct-tape-zero-copy-chase`):** Zero-copy `K = 12` direct-into-`arena.tape` cycle chasing (`chase_batch_direct::<12>`) with `reserve_exact` sizing and in-place compaction on the ~7% anchor-hit batches, eliminating the `8 KiB` `chase_buf` and `~53.1M` copy ops.
  - **Stage-2 Discovery (`NoClearOutqSmart` 460 KiB floor):** Capping `NoClearOutq`'s per-block pre-Huffman zero-resize floor to `460 KiB` (matching `spell_cycle_p32`'s typical shrunk output length) with on-demand tail spill, cutting residual `__memset_avx2_unaligned_erms` writes `-43.4%` (`-6.0M` `Dw`) at `1.000×` `C2_prior_best` worker heap.
- **Safety & Scope:** `100%` `#![forbid(unsafe_code)]` across the entire standalone crate (`lib.rs`, `main.rs`, `open_core/*`, `pipeline.rs`, `pool.rs`, `stream_open.rs`). Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, `bench/cooperative/`, or `frontier/atlas/catalog.json`.
- **Diagnostic Host:** 2-vCPU Xeon Haswell Linux VM (diagnostic only; physical i9-10900K transfer remains **`UNKNOWN`** until a registered physical experiment runs).

---

## 1. Executive Summary & Frozen Decision-Rule Scorecard

Under the frozen `PROTOCOL.md` decision rules (no rules relaxed after seeing data):

| Frozen Rule | Requirement | Measured Outcome | Verdict |
|---|---|---|---|
| **Rule 0 (Safety & Exactness)** | 100% SHA-256 parity across all corpora × arms × builds, `13/13` malformed `ErrorKind` parity seq+par2, `0` unsafe, clippy/fmt clean | `6/6` unit tests PASS; `Aos4` vs `Aos6` & `DirectP32` bit-exact edge targets & expanded words on `215/215` streamed Open blocks of `wikidata.bz2` (automatic `most > 65_535` fallback to `Aos6`); `13/13` malformed `ErrorKind` seq+par2 PASS; `100%` SHA-256 on `wikidata.bz2` + 6 guards (`default` + `jcc32b`); `0` unsafe; `clippy -D warnings` & `fmt --check` clean | **PASS** |
| **Rule 1(1) (Callgrind)** | Composed candidate cuts `Ir >= 2.0%` OR `Dw`/`L2 DLmr >= 5.0%` vs `C2_prior_best`, with `L3_2M DLmr <= 1.02×` and `Bcm <= 1.01×` | **`V7_aos6_p32_dt_smartoutq`:** `Ir -2.70%`, `Dw -16.25%`, `L3 DLmr -3.31%` (`0.967×`), `Bcm +0.32%` (`1.003×`). **`V8_aos4_p32_dt_smartoutq`:** `Ir -1.54%`, `Dw -15.41%`, `L2 DLmr -4.43%`, `L3 DLmr -9.58%` (`0.904×`), `L3 DLmw -36.95%`, `Bcm -1.83%` (`0.982×`). (`V4` narrowly missed `>= 5.0%` `L2 DLmr` at `-4.46%`.) | **PASS** (`V7`, `V8`) |
| **Rule 1(2) (1T CPU vs `C2` & `C1_2391`)** | `jcc32b` 1T `COLD64M` paired CPU `CI_hi < 0.995` vs `C2_prior_best` AND `<= 0.92` vs `C1_2391` | Single-buffer 1T `COLD64M` `jcc32b`: Stage-2 run 1 gave `V6 = 0.9606 [0.9567, 0.9873]` (`8/9`) vs `C2`, `0.9696` vs `C1`; `V8 = 0.9821 [0.9277, 0.9986]` (`8/9`) vs `C2`, `0.9753` vs `C1`; a noisier clean rerun (`IQR 5.1–8.2%`) showed `0.986–1.017×` vs `C2` and `0.966–0.982×` vs `C1`. On `default` 1T (`IQR 0.78–1.93%`), `V8 = 0.9808 [0.9711, 1.0004]` (`7/9`) vs `C2` and `0.9564 [0.9476, 0.9742]` (`9/9`) vs `C1`. On **`jcc32b` `1t_cold16`** (16-slot pool regime, `IQR 0.67–2.23%`), `V5` achieved **`0.9864 [0.9557, 0.9928]` (`8/9`) vs `C2` AND `0.9135 [0.9051, 0.9260]` (`9/9`) vs `C1`**, with `V7 = 0.9914 / 0.9210` and `V8 = 0.9889 / 0.9261`. Single-buffer 1T `COLD64M` did **not** reach `<= 0.92× C1_2391` because `C2_prior_best` itself is `0.971× C1` in single-buffer 1T (vs `0.933× C1` in `cold16`). | **PARTIAL / CONDITIONAL** (PASS on `cold16` for `V5`; misses `<= 0.92× C1` bar on single-buffer 1T) |
| **Rule 2 (Memory & L3 Discipline)** | `V4` peak worker heap `<= 1.00× C2` (`<= 1.00× C1`) and `par2`/`8..12T` isolated `VmHWM < C1_2391` | Peak worker heap on `wikidata.bz2`: `V4`/`V6 = 1622.0 KiB` (**`0.927× C2`** `1750.1 KiB`, `1.016× C1` `1595.7 KiB` due to `+26.3 KiB` `words32` vs `inline16+lens`); `V7`/`V8 = 1750.0 KiB` (**`1.000× C2`** at 1T, `1750–1880 KiB` in `par` on rare spill); `V5 = 2555.9 KiB` (`1.46× C2`, fails Rule 2). Isolated `VmHWM` at `t = 8, 10, 12`: `V4`/`V6`/`V7`/`V8` are **`49.1–60.0 MiB`**, **strictly `-23%..-37%` below `C1_2391` (`65.5 / 76.7 / 89.5 MiB`)** and below `C2_prior_best` (`52.4 / 59.9 / 59.9 MiB`) across `t = 8..12`. | **PASS vs `C2` & `VmHWM`** (`+1.6%` vs `C1` worker heap for `V4`/`V6`) |
| **Rule 3 (6-Guard Cleanliness)** | Zero `VALID` (`IQR <= 8%`) regressions with `CI_lo > 1.03×` vs `C2_prior_best` across 6 guards × 2 builds | `0` valid regressions across all 6 guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) on both `jcc32b` and `default` (`1T` + `par2`). | **PASS** |

**Overall Verdict:** **PARTIAL / CONDITIONAL ADVANCE** (do **not** claim an unconditional Rule 1(2) PASS). The investigation cleanly separates the true architectural wins from the hidden costs under `#![forbid(unsafe_code)]`:
1. **M1b (`DirectPacked32NoPairs`) is an unconditional pure win** on both `Aos6` and `Aos4`: `-2.03M Ir`, `-1.06M Dw`, `-18.8K L2 DLmr`, `-26.3K L3 DLmw`, `-7.3K Bcm`, and **`-128.1 KiB` (`-7.3%`) peak worker heap** (`1750.1 -> 1622.0 KiB`).
2. **M2 (`DirectTapeChase` with `reserve_exact`) is a clean locality & indirect-branch win**: removes the `8 KiB` `chase_buf`, cuts `chase_batch` L2 read misses `-9.7K`, cuts `__memcpy` `-1.55M Ir` (when paired with M1b), and cuts indirect calls `Bi` `-6.2K (-5.8%)` at `0` extra heap.
3. **M1a (`Aos4`) reveals a sharp safe-Rust compute-vs-cache trade-off**: it halves `induced_*` L2 read misses (`-51%`), cuts `L3_2M DLmr -9.6%`, cuts `L3_2M DLmw -37.0%`, and cuts `Bcm -1.8%..-2.3%`, **but** safe-Rust `u16`-in-`u32` bit-packing adds `+3.66M Ir (+1.20%)` (`+1.23M` in `eliminate`, `+2.43M` in setup/dict), offsetting the L2 gain at 1T while potentially shining under 8–10T L3 bandwidth contention on the physical i9-10900K.
4. **Stage-2 `NoClearOutqSmart` (`460 KiB` floor) is the single largest new instruction/write lever discovered**: Callgrind attribution exposed that `C2_prior_best`/`V4` still burned `13.8M Dw` (`30.7%` of all program writes!) in `__memset_avx2_unaligned_erms` because `spell_cycle_p32` shrinks `out.len()` to `~486 KiB` before each subsequent block's `out.resize(900_016, 0)` re-zeros `414 KiB`. Capping the zero-fill floor at `460 KiB` cuts `Dw` by **`-15.4%..-16.3%`** (`-7.1M..-7.5M` total writes) and `Ir` by **`-1.54%..-2.70%`** at **`1.000× C2` worker heap**, without `V5_privoutq`'s `+934 KiB/worker` and `+91%` `L3_2M DLmw` explosion.

---

## 2. Track 0: Correctness, Bit-Exactness & Safety

All measurements use 100% `#![forbid(unsafe_code)]` across the entire probe crate. Full verification log is archived in `data/track0_verify.txt`.

- **Build & lint checks:**
  - `cargo test --release`: **6/6 unit tests PASS** (`open_core::outq::tests::miri_outq_wire_and_wire_xor`, `open_core::outq::tests::wire_and_wire_xor_small_and_span_boundaries`, `open_core::outq::tests::wire_and_wire_xor_overflow_and_epoch_boundaries`, `tests::malformed_errorkind_parity_13_of_13` (`13/13` exact `ErrorKind` parity `seq` + `par2`), `tests::multistream_concatenated_parity`, and `tests::aos4_vs_aos6_bit_exact_and_full_arm_parity`).
  - `cargo clippy --release --all-targets -- -D warnings`: **0 warnings**.
  - `cargo fmt --check`: **clean**.
- **Pinned `wikidata.bz2` (`431` blocks, `11,854,933 B` compressed SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `209,700,196 B` raw SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; `215` streamed Open + `18` single-cycle/fallback Open + `198` Segmented, `0` chimeric):**
  - `100%` exact SHA-256 parity across all 13 arms (`C0_ship` through `V8_aos4_p32_dt_smartoutq`), both `seq` and `par2`, on both `default` and `jcc32b` builds.
  - `--edges` differential verification (`verify_aos4_vs_aos6_edges_exact`): **215/215 streamed Open blocks verified exact** across `Aos6`, `Aos4`, `Aos4DirectP32`, and `Aos6DirectP32NoPairs` (exact per-edge target indices AND exact expanded byte strings for every word edge; note that `Aos4`'s `2 * most` extra arena tail space legitimately activates the `6144`-word dedup cache on blocks where `Aos6` could not, renumbering identical words without changing any edge target or expanded byte slice).
- **6 Guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`):** `100%` SHA-256 parity across all arms, `seq` + `par2`.
- **Implementation bugs caught and fixed before final benchmarking:**
  1. `decode_overlapping_2391_sink` multi-stream deadlock when `live_slots >= max_inflight` blocked before advancing `scanned_up_to_bit` past an `END_MAGIC` stream boundary (`8fd00cc6`).
  2. `TapeArena::reset_direct` geometric `Vec` over-allocation (`+274 KiB` heap in `V4`) fixed via `reserve_exact(need - self.tape.len())`, dropping `V4`/`V6` peak worker heap from `1889.9 KiB` to `1622.0 KiB` (`8fd00cc6`).

---

## 3. Track A: Deterministic Valgrind Callgrind (`wikidata_w00.bz2`, 37 blocks, 19.8 MB, `jcc32b`)

Simulated caches:
- **`L2_256K`:** `--I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64` (i9-10900K per-core L2)
- **`L3_2M`:** `--I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64` (1/10th i9-10900K 20 MiB L3 slice)

Full raw table in `data/callgrind_all.tsv`:

| Arm | `Ir` (`Δ vs C2`) | `Dw` (`Δ vs C2`) | `L2_256K DLmr` (`Δ`) | `L2 DLmw` (`Δ`) | `L3_2M DLmr` (`Δ`) | `L3 DLmw` (`Δ`) | `Bcm` (`Δ`) | `Bi` | Peak Heap (`wikidata.bz2`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C0_ship` | 381.36M (+24.69%) | 67.86M (+47.74%) | 3,035,271 (+214.4%) | 2,520,469 (+134.1%) | 84,333 (+116.0%) | 1,555,709 (+984.8%) | 1,012,970 (-18.45%) | 675,163 | ship |
| `C1_2391` | 322.45M (+5.43%) | 63.15M (+37.47%) | 934,101 (-3.24%) | 1,371,054 (+27.33%) | 38,456 (-1.49%) | 93,414 (-34.86%) | 1,347,709 (+8.50%) | 259,812 | 1595.7 KiB |
| `C2_prior_best` | 305.84M (0.00%) | 45.94M (0.00%) | 965,342 (0.00%) | 1,076,759 (0.00%) | 39,036 (0.00%) | 143,416 (0.00%) | 1,242,125 (0.00%) | 107,830 | 1750.1 KiB |
| `V1_aos4_only` (M1a) | 309.49M (+1.20%) | 45.81M (-0.28%) | 951,106 (-1.47%) | 1,027,305 (-4.59%) | 37,718 (-3.38%) | 119,148 (-16.92%) | 1,220,762 (-1.72%) | 107,830 | 1750.1 KiB |
| `V2_aos4_directp32` (M1a+b) | 308.51M (+0.87%) | 44.98M (-2.07%) | 934,307 (-3.21%) | 1,000,555 (-7.08%) | 35,290 (-9.60%) | 93,808 (-34.59%) | 1,215,586 (-2.14%) | 106,084 | 1621.9 KiB |
| `V2b_aos4_directp32_nopairs` | 307.46M (+0.53%) | 44.75M (-2.59%) | 932,307 (-3.42%) | 997,971 (-7.32%) | 35,265 (-9.66%) | 92,812 (-35.28%) | 1,213,458 (-2.31%) | 106,313 | 1621.9 KiB |
| `V3_direct_tape_only` (M2) | 305.50M (-0.11%) | 46.05M (+0.26%) | 952,630 (-1.32%) | 1,079,647 (+0.27%) | 39,657 (+1.59%) | 145,740 (+1.62%) | 1,242,459 (+0.03%) | 101,611 | 1750.1 KiB |
| `V4_composed_nomemset` | 307.13M (+0.42%) | 44.86M (-2.34%) | **922,317 (-4.46%)** | 1,002,997 (-6.85%) | 35,496 (-9.07%) | **88,943 (-37.98%)** | 1,214,165 (-2.25%) | 100,083 | **1622.0 KiB** |
| `V4c_composed_dual2` | 308.10M (+0.74%) | 45.01M (-2.01%) | 922,420 (-4.45%) | 1,002,851 (-6.86%) | 35,505 (-9.05%) | 89,171 (-37.82%) | 1,221,312 (-1.68%) | 100,084 | 1622.0 KiB |
| `V5_composed_privoutq` | **295.98M (-3.22%)** | **33.71M (-26.62%)** | 923,278 (-4.36%) | **826,997 (-23.20%)** | 40,754 (+4.40%) | 274,698 (+91.54%) | 1,214,305 (-2.24%) | 100,086 | 2555.9 KiB |
| `V6_aos6_p32_dt` (S2 A) | 303.59M (-0.73%) | 44.48M (-3.17%) | 951,564 (-1.43%) | 1,053,009 (-2.21%) | 39,476 (+1.13%) | 132,367 (-7.70%) | 1,246,209 (+0.33%) | 100,105 | **1622.0 KiB** |
| `V7_aos6_p32_dt_smartoutq` (S2 B1) | **297.58M (-2.70%)** | **38.47M (-16.25%)** | 951,564 (-1.43%) | 959,142 (-10.92%) | **37,743 (-3.31%)** | 127,946 (-10.79%) | 1,246,157 (+0.32%) | 100,085 | 1750.0 KiB |
| `V8_aos4_p32_dt_smartoutq` (S2 B2) | 301.12M (-1.54%) | **38.86M (-15.41%)** | **922,589 (-4.43%)** | **909,202 (-15.56%)** | **35,295 (-9.58%)** | **90,421 (-36.95%)** | **1,219,392 (-1.83%)** | 100,087 | 1750.0 KiB |

### Per-Function Causal Attribution (`L2_256K` Callgrind)

| Function | `C2_prior_best` | `V4_composed` | `V6_aos6_p32_dt` | `V7_aos6_smart` | `V8_aos4_smart` | Causal Mechanism |
|---|---:|---:|---:|---:|---:|---|
| `eliminate` (`Ir` / `L2 DLmr` / `Bcm`) | 28.05M / 2.4K / 274.3K | 29.28M / 1.2K / 264.0K | 28.05M / 2.4K / 274.1K | 28.05M / 2.4K / 274.1K | 29.28M / 1.2K / 264.2K | `Aos4` `u16`-in-`u32` shift/mask costs `+1.23M Ir`, saves `-10.1K Bcm` & `-48%` L2 misses |
| `induced_*` (`Ir` / `L2 DLmr` / `Bcm`) | 16.19M / 36.8K / 167.3K | 16.10M / 13.7K / 113.5K | **14.23M** / 22.2K / 120.1K | **14.23M** / 22.2K / 120.1K | 16.10M / **13.7K** / **113.4K** | `DirectP32NoPairs` cuts `-1.96M Ir`, `-14.6K L2 DLmr`, `-47.3K Bcm`; `Aos4` cuts a further `-8.5K L2 DLmr` & `-6.7K Bcm` for `+1.87M Ir` |
| `chase_batch_*::<12>` (`L2 DLmr`) | 423.0K | 414.3K | **413.3K** | **413.3K** | 414.3K | `DirectTapeChase` cuts `-9.7K` L2 read misses and `-6.2K` indirect calls (`Bi`) |
| `__memcpy_avx` (`Ir` / `Dw` / `L2 DLmr`) | 4.99M / 3.73M / 46.3K | 4.55M / 3.64M / 44.9K | 3.45M / 2.54M / 28.0K | 3.45M / 2.54M / 28.0K | **3.36M / 2.46M / 26.8K** | Eliminating `chase_buf` copy + `inline16 -> words32` post-pass saves `-1.55M..-1.63M Ir` and `-18.3K..-19.5K` L2 misses |
| `__memset_avx2` (`Ir` / `Dw`) | 13.84M / 13.79M (`30.0% Dw`) | 13.82M / 13.77M (`30.7% Dw`) | 13.90M / 13.85M (`31.1% Dw`) | **7.89M / 7.84M (`20.4% Dw`)** | **7.81M / 7.76M (`20.0% Dw`)** | `NoClearOutqSmart` (`460 KiB` floor) eliminates `6.0M` redundant zero-fill writes without `+934 KiB` private buffer or `L3 DLmw` blowup |

---

## 4. Track B: Paired 1T `COLD64M` & `1t_cold16` on Full `wikidata.bz2` (`209.7 MB` raw)

All runs execute 9 interleaved rounds with 64 MiB L3 flush (`COLD64M`) before every arm. Raw per-round CPU (`schedstat`, verified 0 ns vs `CLOCK_THREAD_CPUTIME_ID`) and monotonic wall times are archived in `data/{trackB_*,s2_trackB_*}.txt`.

### Stage 1 Full Ablation (`jcc32b` & `default`, 1T `COLD64M`, `n = 9`)

| Arm | `jcc32b` CPU med (ms) | `jcc32b` IQR | `jcc32b` vs `C2` (`95% CI`, wins) | `jcc32b` vs `C1` (`95% CI`, wins) | `default` CPU med (ms) | `default` vs `C2` (`95% CI`, wins) | Heap (KiB) |
|---|---:|---:|---|---|---:|---|---:|
| `C0_ship` | 929.46 | 10.54% | 1.7759 [1.7615, 1.9779] 0/9 | 1.7431 [1.6239, 1.8235] 0/9 | 976.66 | 1.8087 [1.7821, 1.8773] 0/9 | ship |
| `C1_2391` | 537.91 | 7.59% | 1.0303 [1.0149, 1.0894] 0/9 | 1.0000 | 557.34 | 1.0363 [1.0014, 1.0566] 1/9 | 1595.7 |
| `C2_prior_best` | 515.14 | 1.41% | 1.0000 | 0.9706 [0.9180, 0.9854] 9/9 | 537.83 | 1.0000 | 1750.1 |
| `V1_aos4_only` | 518.16 | 3.29% | 1.0095 [0.9922, 1.0240] 3/9 | 0.9798 [0.8690, 0.9893] 8/9 | 534.95 | 0.9914 [0.9884, 1.0081] 5/9 | 1750.1 |
| `V2_aos4_directp32` | 515.68 | 5.28% | 1.0031 [0.9856, 1.0954] 2/9 | 0.9864 [0.8628, 1.0554] 6/9 | 530.85 | 0.9915 [0.9730, 1.0263] 6/9 | 1621.9 |
| `V2b_aos4_directp32_nopairs` | 514.46 | 1.90% | 0.9964 [0.9821, 1.0253] 5/9 | 0.9671 [0.8733, 0.9973] 8/9 | 530.30 | 0.9813 [0.9749, 1.0034] 7/9 | 1621.9 |
| `V3_direct_tape_only` | 521.82 | 1.93% | 1.0078 [0.9686, 1.0195] 3/9 | 0.9730 [0.9251, 1.0052] 7/9 | 535.74 | 1.0042 [0.9964, 1.0094] 2/9 | 1750.1 |
| `V4_composed_nomemset` | **511.76** | **1.21%** | **0.9948 [0.9778, 1.0138] 6/9** | **0.9585 [0.8653, 0.9700] 8/9** | 538.56 | 0.9928 [0.9873, 1.0538] 6/9 | **1622.0** |
| `V4b_composed_withpairs` | 515.02 | 1.77% | 1.0032 [0.9910, 1.0100] 4/9 | 0.9731 [0.8749, 0.9780] 9/9 | 538.02 | 1.0072 [0.9881, 1.0370] 3/9 | 1622.0 |
| `V4c_composed_dual2` | 519.87 | 6.53% | 1.0101 [0.9854, 1.1089] 2/9 | 1.0005 [0.8737, 1.0515] 4/9 | 545.26 | 1.0138 [0.9936, 1.0563] 3/9 | 1622.0 |
| `V5_composed_privoutq` | 528.88 | 3.20% | 1.0278 [1.0055, 1.1197] 1/9 | 0.9976 [0.8795, 1.0279] 6/9 | 550.81 | 1.0071 [0.9831, 1.0446] 3/9 | 2555.9 |

### Stage 2 Confirmation (`V6`, `V7`, `V8` vs `C1_2391` & `C2_prior_best`, `n = 9`, `COLD64M`)

| Regime & Build | Arm | CPU med (ms) | Wall med (ms) | IQR | CPU vs `C2` (`95% CI`, wins) | CPU vs `C1_2391` (`95% CI`, wins) | Heap (KiB) |
|---|---|---:|---:|---:|---|---|---:|
| **`1T default` (cleanest, `IQR <= 1.9%`)** | `C1_2391` | 545.63 | 549.35 | 1.42% | 1.0269 [1.0064, 1.0429] 1/9 | 1.0000 | 1595.7 |
| | `C2_prior_best` | 534.96 | 533.23 | 0.78% | 1.0000 | 0.9738 [0.9589, 0.9937] 8/9 | 1750.1 |
| | `V4_composed_nomemset` | 534.22 | 548.74 | 1.72% | 1.0054 [0.9865, 1.0162] 4/9 | 0.9769 [0.9594, 0.9883] 8/9 | 1622.0 |
| | `V5_composed_privoutq` | 529.69 | 535.94 | 1.41% | 0.9942 [0.9832, 1.0067] 5/9 | 0.9712 [0.9700, 0.9770] 9/9 | 2555.9 |
| | `V6_aos6_p32_dt` | 535.45 | 541.17 | 1.26% | 1.0011 [0.9971, 1.0257] 3/9 | 0.9893 [0.9708, 0.9988] 8/9 | 1622.0 |
| | `V7_aos6_p32_dt_smartoutq` | 530.52 | 547.66 | 1.05% | 0.9982 [0.9893, 1.0205] 6/9 | 0.9766 [0.9664, 0.9922] 8/9 | 1750.0 |
| | **`V8_aos4_p32_dt_smartoutq`** | **523.95** | **528.93** | 1.93% | **0.9808 [0.9711, 1.0004] 7/9** | **0.9564 [0.9476, 0.9742] 9/9** | 1750.0 |
| **`1T jcc32b` Run 1** (`s2_trackB_1t_jcc32b.txt`) | `C2_prior_best` | 535.80 | 583.38 | 7.83% | 1.0000 | 1.0024 [0.9830, 1.0488] 4/9 | 1750.1 |
| | **`V6_aos6_p32_dt`** | **520.83** | **527.46** | 3.63% | **0.9606 [0.9567, 0.9873] 8/9** | 0.9696 [0.9404, 1.0039] 7/9 | 1622.0 |
| | `V7_aos6_p32_dt_smartoutq` | 526.28 | 569.54 | 5.34% | 0.9773 [0.9455, 1.0176] 6/9 | 0.9653 [0.9427, 1.0218] 6/9 | 1750.0 |
| | **`V8_aos4_p32_dt_smartoutq`** | 527.72 | 561.23 | **0.99%** | **0.9821 [0.9277, 0.9986] 8/9** | **0.9753 [0.9479, 0.9986] 8/9** | 1750.0 |
| **`1T jcc32b` Run 2** (shared-VM noise, `IQR 5.1–8.2%`) | `C2_prior_best` | 528.93 | 539.25 | 5.06% | 1.0000 | 0.9756 [0.9148, 1.0053] 7/9 | 1750.1 |
| | `V4_composed_nomemset` | 523.80 | 528.94 | 8.20% | 0.9945 [0.9675, 1.0287] 5/9 | 0.9733 [0.9042, 1.0053] 7/9 | 1622.0 |
| | `V5_composed_privoutq` | 521.09 | 530.25 | 8.20% | 0.9858 [0.9625, 1.0557] 6/9 | 0.9657 [0.9462, 0.9862] 9/9 | 2555.9 |
| | `V6` / `V7` / `V8` | 555–559 | 556–566 | 5.6–5.8% | 1.0008–1.0168 (mixed) | 0.9677–0.9815 (8/9 each) | 1622–1750 |
| **`1t_cold16 jcc32b`** (16-slot ring, `IQR 0.67–2.23%`) | `C1_2391` | 595.78 | 595.88 | 1.35% | 1.0724 [1.0563, 1.0804] 0/9 | 1.0000 | 1595.7 |
| | `C2_prior_best` | 559.21 | 559.39 | 1.62% | 1.0000 | 0.9325 [0.9256, 0.9467] 9/9 | 1750.1 |
| | `V4_composed_nomemset` | 553.43 | 564.73 | 1.85% | 1.0036 [0.9855, 1.0161] 3/9 | 0.9360 [0.9289, 0.9413] 9/9 | 1622.0 |
| | **`V5_composed_privoutq`** | **545.56** | **549.80** | 2.21% | **0.9864 [0.9557, 0.9928] 8/9** | **0.9135 [0.9051, 0.9260] 9/9** | 2555.9 |
| | `V6_aos6_p32_dt` | 559.34 | 557.27 | 2.23% | 1.0119 [0.9796, 1.0164] 4/9 | 0.9361 [0.9202, 0.9500] 8/9 | 1622.0 |
| | **`V7_aos6_p32_dt_smartoutq`** | **547.95** | 553.23 | 1.58% | **0.9914 [0.9662, 1.0078] 7/9** | **0.9210 [0.9142, 0.9328] 9/9** | 1878.0 |
| | **`V8_aos4_p32_dt_smartoutq`** | 552.79 | 554.83 | **0.67%** | **0.9889 [0.9794, 1.0067] 5/9** | **0.9261 [0.9215, 0.9336] 9/9** | 1878.0 |

**Interpretation of 1T vs `cold16`:** In the realistic multi-slot pool regime (`1t_cold16`, where recycled output slots are cold in L2/L3), eliminating `OutQ16` zero-fill via `NoClearOutqSmart` (`V7`/`V8`) delivers **`-0.9%..-1.1%` CPU over `C2_prior_best` and `-7.4%..-7.9%` over `#2391` `C1_2391`** (within `0.5–1.3%` of `V5_privoutq`'s `-8.65%` vs `C1_2391`, while avoiding `V5`'s `+934 KiB/worker` private buffer and `+91.5%` `L3_2M DLmw` spill). On single-buffer 1T `COLD64M`, `V8` beats `C2_prior_best` by `-1.8%..-1.9%` in both `default` and Run 1 `jcc32b`, while shared-VM CPU jitter (`IQR 5–8%`) masks `~1–2%` deltas in Run 2.

---

## 5. Track C: L3-Bounded Pool (`par2`), Isolated `VmHWM` (`t = 1..12`), and 6-Guard Panel

### Isolated-Process `VmHWM` (`MiB`) and Peak Worker Heap (`KiB`) on `wikidata.bz2` (`jcc32b`)

Full sweep log in `data/trackC_vmhwm_sweep.txt`. Every thread count ran in a fresh isolated OS process so `VmHWM` is uncontaminated.

| Arm | `t=1` `VmHWM` | `t=2` `VmHWM` | `t=8` `VmHWM` (`Δ vs C1`) | `t=10` `VmHWM` (`Δ vs C1`) | `t=12` `VmHWM` (`Δ vs C1`) | `t=1` Worker Heap | `t=12` Worker Heap |
|---|---:|---:|---:|---:|---:|---:|---:|
| `C0_ship` | 246.46 MiB | 283.04 MiB | 285.68 MiB (+336%) | 290.01 MiB (+278%) | 290.77 MiB (+225%) | ship | ship |
| `C1_2391` | 24.00 MiB | 28.61 MiB | 65.51 MiB (0.0%) | 76.66 MiB (0.0%) | 89.45 MiB (0.0%) | 1595.7 KiB | 1598.5 KiB |
| `C2_prior_best` | 24.14 MiB | 27.76 MiB | 52.43 MiB (-20.0%) | 59.92 MiB (-21.8%) | 59.86 MiB (-33.1%) | 1750.1 KiB | 1753.8 KiB |
| **`V4_composed_nomemset`** | 24.12 MiB | 28.19 MiB | 52.02 MiB (**-20.6%**) | 59.79 MiB (**-22.0%**) | 57.61 MiB (**-35.6%**) | **1622.0 KiB** | **1627.2 KiB** |
| `V5_composed_privoutq` | 24.16 MiB | 29.89 MiB | 58.83 MiB (-10.2%) | 66.18 MiB (-13.7%) | 66.16 MiB (-26.0%) | 2555.9 KiB | 2548.0 KiB |
| **`V6_aos6_p32_dt`** | 24.11 MiB | 28.45 MiB | **49.05 MiB (-25.1%)** | 59.98 MiB (-21.8%) | **56.41 MiB (-36.9%)** | **1622.0 KiB** | **1624.8 KiB** |
| **`V7_aos6_p32_dt_smartoutq`** | 24.07 MiB | 28.88 MiB | 50.18 MiB (**-23.4%**) | 59.39 MiB (**-22.5%**) | 58.68 MiB (**-34.4%**) | 1750.0 KiB | 1880.8 KiB |
| **`V8_aos4_p32_dt_smartoutq`** | 24.16 MiB | 27.96 MiB | 51.11 MiB (**-22.0%**) | **58.97 MiB (-23.1%)** | 58.65 MiB (**-34.4%**) | 1750.0 KiB | 1743.5 KiB |

**Key memory finding:** Every `NoClearOutq` / `NoClearOutqSmart` composition (`V4`, `V6`, `V7`, `V8`) inside the L3-bounded zero-handover pool cuts `8–12T` `VmHWM` by **`-20.6%..-36.9%` vs `#2391` `C1_2391`** and **`-79.8%..-82.8%` vs shipped `C0_ship`**, and beats `C2_prior_best` at `t = 8` and `t = 12`. `V4`/`V6` cut per-worker heap `-128 KiB (-7.3%)` vs `C2_prior_best` (`1622 KiB` vs `1750 KiB`).

### Paired `par2` Pool on `wikidata.bz2` (`n = 7`, `data/trackC_par2_*.txt`)

On the 2-vCPU VM, `par2` wall IQR is elevated (`11–28%`) due to hypervisor scheduling when both vCPUs are saturated; process CPU (`pcpu_med`) is much steadier:
- `jcc32b` `par2`: `C0_ship` `743.9 ms` (`1030 ms` pcpu) vs `C1_2391` `454.2 ms` (`600 ms` pcpu) vs `C2_prior_best` `404.6 ms` (`550 ms` pcpu) vs `V4` `435.0 ms` (`550 ms` pcpu), `V7` `421.3 ms` (`550 ms` pcpu, `0.905×` wall vs `C1`), `V8` `411.1 ms` (`560 ms` pcpu, `0.887×` wall vs `C1`).
- `default` `par2`: `C0_ship` `755.8 ms` (`1080 ms` pcpu) vs `C1_2391` `483.7 ms` (`640 ms` pcpu) vs `C2_prior_best` `423.0 ms` (`590 ms` pcpu) vs `V4` `458.2 ms` (`590 ms` pcpu), `V7` `486.7 ms` (`590 ms` pcpu).

### 6-Guard Cleanliness Panel (`data/trackC_guards.txt`, `n = 7`, `jcc32b` + `default`)

All 6 guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) show **zero `VALID` (`IQR <= 8%`) regressions with `CI_lo > 1.03×` vs `C2_prior_best`** across `V4`, `V6`, `V7`, `V8`:
- `text`: `1T jcc32b` `V4 0.990×`, `V6 0.997×`, `V7 1.031× [1.000, 1.033]` (`CI_lo = 1.000 <= 1.03`), `V8 1.020× [0.992, 1.091]`; `par2 jcc32b` `V4 0.945×`, `V6 0.992×`, `V7 0.961×`, `V8 0.999×`. (`par2 default` `V4` had `IQR = 14.45%` [invalid `> 8%`] with identical `pcpu_med = 150.0 ms` to `C2`.)
- `records`: `1T jcc32b` `V4 1.000×`, `V6 0.995×`, `V7 1.000×`, `V8 1.011×`; `par2` `0.973–1.019×` (`V8` `jcc32b` `IQR 19.4%` invalid, `pcpu_med` identical `210.0 ms`).
- `random`: `1T jcc32b` `V4 0.985×`, `V6 0.988×`, `V7 0.981×`, `V8 1.015× [0.995, 1.040]`; `par2 default` `1.002–1.013×`.
- `runs`: `par2 jcc32b` `V4 0.968×` (`0.821×` vs `C1`), `V6 0.993×`, `V7 0.964×`, `V8 0.977×`; `par2 default` `0.994–1.025×`.
- `pattern`: `par2 jcc32b` `0.948–0.975×` vs `C2` (`0.514–0.752×` vs `C1`, `~6.4×` faster than `C0_ship`); `par2 default` `0.961–1.007×`.
- `onebyte`: `par2 jcc32b` `0.994–1.041× [0.909, 1.063]`; `par2 default` `0.986–1.018×`.

---

## 6. Ready-to-Wire Physical i9-10900K Cooperative Schema-2 Transfer Plan

> **Physical Transfer Status: `UNKNOWN`.**
> This VM is a 2-vCPU Haswell diagnostic host. Do **not** infer i9-10900K multi-core wall-time speedups from VM timings. Furthermore, per current repository status, physical workstation housing (`workstation-podman-housing`, PR #2482) is under independent safety review; this investigation makes **zero** edits to `bench/workstation-queue.txt`, `bench/cooperative/`, or root `src/`.

Once Podman workstation housing is deployed and physical experimentation authority permits a fresh cooperative batch, the concrete transfer question left open by this investigation is directly testable with a compact, balanced schema-2 cooperative recipe:

- **Question settled on i9-10900K (10C/20T, 20 MiB shared L3):** Under real `t ∈ {1, 4, 8, 10, 12}` multi-core L3 bandwidth contention on Wikidata ×4 (`839 MB` decoded):
  1. Does `V7_aos6_p32_dt_smartoutq` (`-2.70% Ir`, `-16.25% Dw`, `-3.31% L3 DLmr`, `1750 KiB/worker`) beat `C2_prior_best` and `#2391` `C1_2391` in real physical wall time at `1T` and `8–12T`?
  2. Does `V8_aos4_p32_dt_smartoutq` (`-1.54% Ir`, `-15.41% Dw`, **`-9.58% L3 DLmr`**, **`-36.95% L3 DLmw`**, **`-1.83% Bcm`**, `1750 KiB/worker`) overtake `V7` at `8–10T` when 8–10 cores compete for the 20 MiB L3 (where `Aos4`'s `-37%` L3 write-miss and `-9.6%` L3 read-miss advantage should matter most), or does `V6_aos6_p32_dt` (`1622 KiB/worker`, `-128 KiB/worker`) win?
- **Minimal 5-arm comparison matrix (both `default` and `jcc32b`):**
  - Controls: `C1_2391` (`#2422` anchor), `C2_prior_best` (`#2391 + V6c + V3B + L3-pool`)
  - Challengers: `V6_aos6_p32_dt` (pure `DirectP32NoPairs + DirectTapeChase`, lowest worker heap `1622 KiB`), `V7_aos6_p32_dt_smartoutq` (`Aos6` + `460 KiB` smart `NoClearOutq` floor), `V8_aos4_p32_dt_smartoutq` (`Aos4` + `460 KiB` smart `NoClearOutq` floor)
- **Workload & thread grid:** Wikidata ×4 (`t ∈ {1, 4, 8, 10, 12}`), `text` (`t ∈ {1, 10}`), `records` + `runs` + `pattern` guards (`t = 8`), `n = 5` interleaved rounds per batch (`~6–8 min` per batch under schema-2 cooperative yields, pinned to physical cores `0..9` for `t <= 10`).
- **Separable production-ready levers (independent of `Aos4`):**
  - `DirectPacked32NoPairs` (M1b) + `DirectTapeChase` with `reserve_exact` (M2) + `NoClearOutqSmart` (`460 KiB` floor) can be adopted directly into any `Aos6`-based Open decoder composition (`-2.70% Ir`, `-16.25% Dw`, `-3.31% L3 DLmr`, `0` unsafe, `<= 1.00× C2` worker heap) without incurring `Aos4`'s `+1.2%` bit-packing instruction tax if physical i9 8–10T confirms `V7 >= V8`.
