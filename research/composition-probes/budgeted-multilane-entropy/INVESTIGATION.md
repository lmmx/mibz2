# Investigation: L1d-Budgeted Multi-Lane Interleaved Entropy Acquisition & AVX2 Block-Boundary Discovery

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--budgeted-multilane-entropy`
- **Mechanisms:** `l1d-budgeted-multilane-huff-scan`, `avx2-nibble-magic-discovery`
- **Pinned base (`origin/master`):** `e78dad843053b7cc7f9e03add59fc19fc8e70cb2`
- **Draws on (provenance):**
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:docs/notebook/2026-12-02-scanner-u16-two-lane/README.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:research/parallel-bitstream-scan/INVESTIGATION.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:research/composition-probes/pool-vs-reader-regime/README.md`
  - `e78dad843053b7cc7f9e03add59fc19fc8e70cb2:src/huff.rs`
- **Host / toolchain (local VM diagnostic, NOT physical i9-10900K):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI1, BMI2, LZCNT, POPCNT, 32 KiB L1d), Linux x86_64, `rustc 1.100.0`, `cargo 1.100.0`, Valgrind Callgrind (`--cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,16,64`), `objdump`.
- **Budget:** <= 1.5 active hours on local VM compute; zero edits to root `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`; no workstation spend.

---

## 1. Frozen Pre-Data Contract (Recorded Before Implementation & Data)

### 1.1 Motivation & Unclaimed Niche
The physical sentinel experiment (`2026-12-12-1607-physical-issue.md`, PR #3097) proved that on the 10-core i9-10900K (8 workers, 32 slots, Wikidata ×4), absorbing-sentinel touring saves `145` core-ms of worker CPU yet only `1.27 ms` of wall time under live scanning (`157.12 -> 155.65 ms`) versus `14.97 ms` with supplied symbols (`143.65 -> 128.57 ms`). The single serial scanner burns `151.37 ms` CPU and leaves workers starved in `JobRecv` by `+137.19` worker-ms (`103.16` worker-ms empty queue before last issue).

Existing parallel-scheduling and fusion lines address cross-thread scheduling (`streaming-parallel-entropy-reader`, `idle-worker-speculative-entropy-helping`, `sparse-seed-hungry-entropy`) and vertical single-lane `Huff -> RLE2 -> MTF` fusion (`fused-huff-rle2-mtf-acquisition`), while Persistent I investigates algebraic intra-selector zero-cut bit composition (`Z <= 14`) and pending-word seams. **None of these attack the horizontal serial data-dependency chain inside `Huff::decode_run` itself** (`r.buf -> lut[idx] -> shlx`, ~5–6 cycles/lookup per stream) or the `3.35 GB/s` scalar `F4` block-discovery tax (`+3.0%..+6.6%` when run inline).

Prior two-lane interleaving (`dead-end #81`, `dead-end #96`) showed that interleaving two blocks' `B=10` `u32` root LUTs (`C2L_u32_hlp`) already cut Wikidata scan CPU to `0.9076x` (`-9.24%`, 16/17 wins) and beat or matched control on all 5 guard corpora, failing **only** on 6-table `text` (`0.9806x` vs `<= 0.940x`) because `2 × 6 × 4 KiB = 48 KiB > 32 KiB L1d`, while uniform `B=9` (`24 KiB`) hurt skewed corpora (`+4.6%..+7.8%` lookups, up to `24x` slow exits) and inline `F4` discovery added `+3.0%..+6.6%`.

### 1.2 Hypothesis & Mechanisms
1. **Heterogeneous per-table L1d-budgeted LUT sizing (`l1d-budgeted-multilane-huff-scan`):**
   - `read_selectors` already yields the exact per-table selector count `sym_count[g]` for every group `g in 0..6` **before** any Huffman LUT is built.
   - Assigning each active table `g` its own root width `B_g in {10 (4 KiB), 9 (2 KiB), 8 (1 KiB)}` from a strict per-block LUT budget (e.g., `14 KiB/block` = `3,584 u32`, or `12 KiB/block` = `3,072 u32`) packed contiguously in one flat arena keeps **two concurrent 6-table blocks strictly inside `24–28 KiB <= 32 KiB L1d`** (and cuts `A2` table-build entries by up to `41.7%` on 6-table blocks), while giving the hottest tables full `B=10, K<=3` lookup width.
   - Inside each coalesced selector run `(g, n)`, the table slice and shift `sh = 64 - B_g` are loop-invariant (`shrx` under BMI2 takes 1 cycle, identical to fixed `shr $54`). Lanes advance selector runs independently without cross-lane barriers, inline `SYM256` and `SUB_PTR` without aborting the paired batch, and stage directly into `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` (zero `Vec<u16>` widening).
2. **AVX2 vectorised 48-bit `BLOCK_MAGIC` discovery (`avx2-nibble-magic-discovery`):**
   - **Stride-2 bijection theorem:** Every 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) starting at bit `b` (`b + 48 <= 8 * len`) has `q = 2 * (1 + b / 16)` (even, `q + 4 <= len`) and `d = 16 - (b % 16) in 1..=16` such that `b = 8q - d`, uniquely fixing the 4 aligned bytes `data[q..q+4]` to one of **16** target `u32` patterns.
   - Partitioning those 16 patterns into 8 pairs (1 bit/pair in an 8-bit `vpshufb` mask), a 5-nibble (`b0_lo, b0_hi, b1_lo, b1_hi, b2_lo`) or 6-nibble (`+ b2_hi`) AVX2 Bloom filter checks **16 probes / 32 compressed bytes per iteration** with `<= 0.021%` / `0.0025%` per-probe false-positive rate (`vpmovmskb & 0x5555_5555`), cutting inline discovery tax from `~3.5%` (`F4`) to `< 1%` with zero helper thread.

### 1.3 Arms & Controls (Frozen Before Implementation)
- **Discovery axis (Axis A):**
  - `F0_ref`: bit-by-bit reference finder (ground truth for exactness).
  - `F4_scalar`: shipped stride-4 `chunks_exact(32)` + 8 KiB `[u64; 1024]` bitset (`BLOCK_MAGIC` only, `#![forbid(unsafe_code)]`).
  - `F_avx2_5n`: AVX2 stride-2 5-nibble `vpshufb` filter (32 B/iter, 16 probes/iter).
  - `F_avx2_6n`: AVX2 stride-2 6-nibble `vpshufb` filter (32 B/iter, 16 probes/iter).
  - `F_avx2_6n_64b`: 2× unrolled 64 B/iter OR-coalesced branch (`F_avx2_6n`).
- **Entropy acquisition axis (Axis B, all `#![forbid(unsafe_code)]` core + BMI2 safe wrappers, exact bit-chain reconciliation and malformed-input parity):**
  - `S0_shipped_u16`: verbatim `src/huff.rs` + `src/block.rs` (`B=10`, `Vec<u16>`).
  - `S1_shipped_u8`: matched single-lane `B=10` staging directly into `u8` `SymBuf`.
  - `S2_unbudget_b10_2L`: uniform `B=10` 2-lane interleaved (`u8` `SymBuf`; reproduces 48 KiB L1d spill on 6-table `text`).
  - `S3_uniform_b9_2L`: uniform `B=9` 2-lane interleaved (`u8` `SymBuf`; reproduces lookup inflation on skewed tables).
  - `M1_budget14k_2L`: heterogeneous L1d-budgeted (`14 KiB/block` = `3,584 u32`, `28 KiB` for 2 lanes) 2-lane interleaved (`u8` `SymBuf`, discovery excluded to isolate core A2+A3).
  - `M2_budget12k_2L`: heterogeneous L1d-budgeted (`12 KiB/block` = `3,072 u32`, `24 KiB` for 2 lanes) 2-lane interleaved (`u8` `SymBuf`, discovery excluded).
  - `M3_budget14k_2L_paid`: `M1` **fully paid** with inline `F_avx2` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
  - `M4_budget12k_2L_paid`: `M2` **fully paid** with inline `F_avx2` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
  - `M5_budget8k_3L_paid`: 3-lane interleaved (`8.5 KiB/block`, `25.5 KiB` for 3 lanes), fully paid with inline `F_avx2` + reconciliation (tests 3-lane ILP vs 15-GPR register pressure).
  - Prospective rescue slot (`M6+`): e.g., `!multi`-aware budget weights, `B=10` single-lane fallback on `n_sel < 64` runt blocks, or `B=10/9` adaptive single-lane on 6-table blocks. Logged append-only before timing.
- **Pipeline / Crossover Axis (Axis C):**
  - Multi-threaded 2-core parallel scan (`2 × M_best_paid` vs `2 × S1_paid` vs `1 × S0`) and ordered `BzReader`-style pipeline (`1` scanner running `S0` vs `M_best_paid` feeding workers, plus `W` self-scanning workers comparing 1-lane vs 2-lane per worker) on pinned Wikidata (`×1` / `×4`) and `text.bz2`, charging discovery, validation, reconciliation, memory traffic (`VmHWM`), and final consumption (`mibz2::decode` SHA-256 parity).

### 1.4 Corpora, Split & Exactness Suite
- **Primary corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933 B -> 209,700,196 B`, 431 blocks, 12 streams):
  - **Dev split:** `blocks[0..215]` (census, ablation, rescue).
  - **Held-out split:** `blocks[215..431]` (reserved strictly for confirmation).
- **Guard corpora (`ab gen --scale 4`):** `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
- **Adversarial & malformed suite:** exhaustive finder matrix (`2 magics × 8 shifts × 4 alignments × 4 fills × lengths 0..64` + stripe splits + 1 MiB random stress), planted 48-bit `BLOCK_MAGIC` inside a valid block's Huffman payload, mixed-level multi-stream + empty stream, `alpha == 258` (`SYM256`), truncated streams, bad magic, randomised bit, bad `orig_ptr`, bad selector, bad code length, oversubscribed Huffman code, selector overrun, bad block/stream CRC, trailing garbage — verifying exact `mibz2::Error { kind, block, bit }` parity.

### 1.5 Frozen Decision Rules
- **Rule 0 (Mandatory Exactness & Safety):** 0 failures across all finder proofs, all 7 corpora (symbol-for-symbol and byte-for-byte parity), planted false-positive magic, and malformed-input error parity; 0 `vzeroupper` in the hot Huffman decode loop (`objdump -dC`).
- **Rule 1 (Discovery Gate):** `F_avx2` achieves `>= 2.0×` throughput over `F4_scalar` on `wikidata.bz2` and `text.bz2` (warm & cold), reducing inline discovery share to `<= 1.2%` of single-thread scan CPU.
- **Rule 2 (Primary Paid Scan Gate — Held-Out Confirmation):** On held-out Wikidata (`blocks[215..431]`) AND full `text.bz2`, the winning fully paid L1d-budgeted multi-lane scanner (`M*_paid`) must satisfy:
  1. Held-out Wikidata paid CPU `<= 0.920×` vs `S0_shipped_u16` and `<= 0.940×` vs matched `S1_shipped_u8` in BOTH `BASE` and `JCC-32B` builds (`n = 11` paired alternating rounds), with deterministic Callgrind (`D1=32 KiB`) confirming `D1mr` `<=` unbudgeted `S2_unbudget_b10_2L`;
  2. `text.bz2` paid CPU `<= 0.940×` vs `S0_shipped_u16` and strictly beating unbudgeted `S2_unbudget_b10_2L` (`<= 0.970×`) with Callgrind confirming lower `D1mr`;
  3. No guard corpus (`runs`, `records`, `random`, `pattern`, `onebyte`) regresses `> 1.020×` vs `S1_shipped_u8`.
  - Any failure on Rule 2 yields an immediate, honest **SCOPED STOP** (or one justified append-only rescue tested on dev split before held-out confirmation), preserving exact Callgrind `Ir`/`D1mr`/`DLmr` and timing tables as durable evidence.

---

## 2. Append-Only Continuation & Rescue Registration (13 December 2026, Before Held-Out Confirmation)

### 2.1 Continuation & Codegen Fixes on Preserved Prototype (`597c462a4` -> `a988b0e45`)
Recovered from `origin/preserve/20261212T163952Z-fef7c5/budgeted-multilane-entropy` and rebased onto current `origin/master` (`4a099ad671c4`). Before running held-out confirmation, Rule 0 verification caught and fixed two correctness bugs in the interrupted prototype:
1. Missing `r.refill(data)` after `> lut_bits` skips in `PackedTables::decode_entry_slow` and `resolve_sub_inline` (causing `r.live < 10` on consecutive slow codes within one batch).
2. `break;` instead of `break 'outer;` in `run_2lane_paired_inner`'s `slow_lane!` macro (causing a lane hitting `EOB` mid-batch to loop past `EOB` or double-flush).

Dev-split dissection (`wikidata dev` + `text`) + `objdump` + Callgrind (`D1=32 KiB`) also identified severe register spills in the interrupted prototype's per-selector-exit 2-lane loop (`run_2lane_paired_bmi2`: 4,427 lines, 1,318 stack refs -> `s2_b10_2l` at `1.077×` `wikidata dev` / `1.143×` `text`). Extracting zero-call BMI2 leaf span functions (`span_2lane_multi_const_bmi2`, `span_2lane_multi_var_bmi2`, `span_2lane_single_bmi2`, 239 lines, 0 calls, 0 hot-loop stack spills, 0 `vzeroupper`, 100% `#![forbid(unsafe_code)]` core) brought `s2_b10_2l` to `0.9058×` vs `s0_u16` (`0.9355×` vs `s1_u8`, 11/11 wins) on `wikidata dev` and `0.9848×` vs `s0_u16` on `text`.

### 2.2 Dev-Split Causal Finding & Prospective Rescue (`M8_regime_2l_paid` + `F_avx2_5n_64b`)
Dev-split + guard-corpus measurements and Callgrind revealed a sharp two-regime law:
- On **skewed `multi` (`K<=3`) corpora** (`wikidata dev`, `text`, `runs`), shrinking `B=10 -> B=9/8` (`M1_budget14k_2L`, `M2_budget12k_2L`, `S3_uniform_b9_2L`) cuts 2-lane L1d read misses (`D1mr`) on 6-table `text` by **-65.2% to -76.4%** (`410.7k -> 142.9k / 97.0k`), yet **loses `+6.5%..+16.5%` CPU** against `S2_unbudget_b10_2L` because collapsing `K=2/K=3` packing and pushing 9–10-bit codes into `SubLut` adds `+11.2%..+13.6%` dynamic instructions (`+11.0M..+13.4M Ir`), outweighing the L1d miss saving.
- On **uniform `!multi` (`K=1`) 6-table corpora** (`records`, `random`), where `B=10` yields zero multi-symbol packing and `B=9` covers >= 99.7% of codes, `B=9` 2-lane (`24 KiB <= 32 KiB L1d`) beats `B=10` 2-lane (`48 KiB`) by **`-5.7 pp` on `records` (`0.8245×` vs `0.8819×`)** and **`-1.4 pp` on `random` (`0.7412×` vs `0.7556×`)** (`7/7` wins).
- On Axis A discovery, 5-nibble AVX2 (`F_avx2_5n`) outperformed 6-nibble (`F_avx2_6n`) on every corpus (`8.11 GB/s` `text`, `8.01 GB/s` `random`, `5.94 GB/s` `wikidata` warm), saving 5 AVX2 instructions per 32 bytes.

**Registered Prospective Rescue (before held-out confirmation, evaluated under unchanged frozen Rules 0, 1, 2):**
1. **`F_avx2_5n_64b`:** 2× unrolled 64B/iter OR-coalesced `vptest` 5-nibble stride-2 AVX2 discovery.
2. **`M8_regime_2l` / `M8_regime_2l_paid` (`BudgetPolicy::RegimeAware`):**
   - Keep `B=10` on all `multi` (`2 * min_len <= 10`) tables; use `B=9` (`2 KiB`) on `!multi` tables when `n_active >= 4` (keeping two 6-table uniform blocks in `24 KiB <= 32 KiB L1d` without dropping to `B=8`);
   - When two loaded blocks exceed `32 KiB` combined LUT footprint (`arena_A + arena_B > 8192 u32`, i.e., paired 6-table `multi` blocks like `text`), finish one block solo in `24 KiB <= 32 KiB L1d` instead of thrashing 48 KiB;
   - Paid arm charges inline `F_avx2_5n_64b` discovery + exact bit-chain reconciliation + exact serial malformed-input fallback.
3. **Honesty boundary:** Held-out `wikidata` (`blocks[215..431]`) remains untouched until `M8_regime_2l_paid` and `F_avx2_5n_64b` are verified on dev split and frozen for the single confirmation run across `BASE` and `JCC-32B`.

### 2.3 Dev-Split Refinement Before Held-Out Freeze
On dev split (`wikidata dev`, `text`), the `arena_A + arena_B > 8192` solo-fallback gate regressed `wikidata dev` from `0.8788×` (`s2_b10_2l`) to `1.0331×` (`m8_regime_2l`) and `text` from `0.9876×` to `1.0319×`, because `lane_b`'s LUT build had already evicted `lane_a` from L1d and `finish_solo_bmi2` invokes per-run tail transitions. Removing the solo detour (keeping pure width selection: `B=10` on `multi`, `B=9` on `!multi` with `n_active >= 4`, full 2-lane paired execution throughout) is frozen below for the single held-out confirmation run across `BASE` and `JCC-32B`, Callgrind, and Axis C.


---

## 3. Held-Out Confirmation, Callgrind Dissection, Axis C Pipeline & Frozen-Rule Verdict

All measurements below were collected at frozen confirmation pin `8a3734f793dfe3a67ec45b8c6be472e7388ca53f` on the local 2-vCPU Intel Xeon @ 2.30 GHz VM (`rustc 1.99.1`, `cargo 1.99.1`, Linux x86_64; VM diagnostic only, **not** physical i9-10900K target evidence). Both `BASE` (`target-cpu=x86-64`, `+bmi1,+bmi2,+avx2` via safe `#[target_feature]` leaf dispatch) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+fused+jmp`) binaries were built and checked.

### 3.1 Rule 0 Verification & Disassembly Audit (`BASE` and `JCC-32B`)
- **Exactness (`verify`):** **PASS** on both `BASE` and `JCC-32B`:
  - `20,738` exhaustive finder proofs (`F0_ref == F4_scalar == F_avx2_5n == F_avx2_5n_64b == F_avx2_6n == F_avx2_6n_64b`, plus 256 KiB random stress and disjoint stripe splits).
  - `3,920` block-arm checks (`383,237,776` decoded symbols) across all 7 corpora (`wikidata` 431 blocks, `text` 15, `runs` 1, `records` 11, `random` 9, `pattern` 22, `onebyte` 1) with `0` mismatches.
  - `11` synthetic/malformed/edge cases (truncated stream, bad magic, randomised bit, bad `orig_ptr`, bad selector, bad code length, oversubscribed Huffman tree, selector overrun, bad block CRC, bad stream CRC, trailing garbage) match `mibz2::Error { kind, block, bit }` identically.
  - Planted interior false-positive `BLOCK_MAGIC` rejection: `5` interior fake magics discarded, `37/37` real blocks reconciled.
- **Disassembly & `vzeroupper` audit (`objdump -dC`):**
  - **Non-finder `vzeroupper` count:** `0` in `BASE`, `0` in `JCC-32B` (`vzeroupper` appears strictly inside `finder::find_avx2_*_inner`).
  - Zero-call `#![forbid(unsafe_code)]` BMI2 leaf span functions:
    - `span_2lane_multi_const_bmi2::<{54,55}, {54,55}>`: `237` insns (`BASE`) / `263` (`JCC-32B`), `0` calls, `36` prologue/epilogue `%rsp` refs (0 hot-loop stack spills), `0` `vzeroupper`.
    - `span_2lane_multi_var_bmi2`: `246` / `258` insns, `0` calls, `0` `vzeroupper`.
    - `span_2lane_single_bmi2`: `284` / `316` insns, `0` calls, `0` `vzeroupper`.

### 3.2 Corpus LUT Census (`census`)
| Corpus | Split | Blocks | Mean Active Tables | Top-2 Share | `u10` Entries | `b14k` Entries (`-red%`) | `b12k` Entries (`-red%`) |
|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata` | `dev` | 215 | 3.73 | 49.8% | 820,224 | 522,752 (`-36.3%`) | 462,848 (`-43.6%`) |
| `wikidata` | `heldout` | 216 | 3.73 | 50.6% | 824,320 | 524,800 (`-36.3%`) | 464,896 (`-43.6%`) |
| `text` | `all` | 15 | 6.00 | 42.6% | 92,160 | 53,760 (`-41.7%`) | 46,080 (`-50.0%`) |
| `runs` | `all` | 1 | 6.00 | 50.3% | 6,144 | 3,584 (`-41.7%`) | 3,072 (`-50.0%`) |
| `records` | `all` | 11 | 6.00 | 43.8% | 67,584 | 39,424 (`-41.7%`) | 33,792 (`-50.0%`) |
| `random` | `all` | 9 | 6.00 | 65.7% | 55,296 | 32,256 (`-41.7%`) | 27,648 (`-50.0%`) |
| `pattern` | `all` | 22 | 1.00 | 100.0% | 22,528 | 22,528 (`0.0%`) | 22,528 (`0.0%`) |

### 3.3 Axis A: AVX2 Stride-2 Nibble Discovery (`bench-finder --rounds 11`)
| Corpus | Cache | Build | `F4_scalar` (GB/s) | `F_avx2_5n` (GB/s / vs F4 / wins) | `F_avx2_5n_64b` (GB/s / vs F4 / wins) | `F_avx2_6n` (GB/s / vs F4) |
|---|---|---|---:|---:|---:|---:|
| `wikidata` | warm | `BASE` | 3.43 (`3.457 ms`) | **7.16** (`0.4763×` = 2.10×, 11/11) | 7.06 (`0.4900×` = 2.04×, 11/11) | 6.64 (`0.5134×`) |
| `wikidata` | warm | `JCC-32B` | 3.49 (`3.398 ms`) | 6.53 (`0.5343×` = 1.87×, 11/11) | **6.60** (`0.5255×` = 1.90×, 11/11) | 6.24 (`0.5592×`) |
| `wikidata` | cold32m | `BASE` | 3.32 (`3.573 ms`) | **5.66** (`0.5855×` = 1.71×, 11/11) | 5.59 (`0.5894×` = 1.70×, 11/11) | 5.20 (`0.6417×`) |
| `wikidata` | cold32m | `JCC-32B` | 3.30 (`3.597 ms`) | **5.51** (`0.5941×` = 1.68×, 11/11) | **5.51** (`0.5949×` = 1.68×, 11/11) | 5.26 (`0.6272×`) |
| `text` | warm | `BASE` | 3.63 (`0.654 ms`) | 7.91 (`0.4590×` = 2.18×, 11/11) | **8.28** (`0.4347×` = 2.30×, 11/11) | 8.03 (`0.4614×`) |
| `text` | warm | `JCC-32B` | 3.60 (`0.660 ms`) | 8.28 (`0.4370×` = 2.29×, 11/11) | **8.61** (`0.4173×` = 2.40×, 11/11) | 7.77 (`0.4763×`) |
| `text` | cold32m | `BASE` | 3.47 (`0.686 ms`) | **5.50** (`0.6269×` = 1.60×, 11/11) | 5.38 (`0.6251×` = 1.60×, 11/11) | 5.14 (`0.6917×`) |
| `text` | cold32m | `JCC-32B` | 3.30 (`0.720 ms`) | 5.60 (`0.6045×` = 1.65×, 11/11) | **5.82** (`0.5773×` = 1.73×, 11/11) | 5.09 (`0.6145×`) |
| `random` | warm | `BASE` | 3.54 (`2.005 ms`) | 7.30 (`0.4811×` = 2.08×, 11/11) | **7.82** (`0.4479×` = 2.23×, 11/11) | 7.34 (`0.4928×`) |
| `random` | warm | `JCC-32B` | 3.52 (`2.015 ms`) | **8.16** (`0.4359×` = 2.29×, 11/11) | 8.00 (`0.4454×` = 2.25×, 11/11) | 7.00 (`0.5017×`) |

- **Inline discovery CPU share (full `wikidata`, `1T_S0 = 73.50 ms`):** `F4_scalar` `3.457 ms` (`4.70%`) -> `F_avx2_5n_64b` `1.678 ms` warm (`2.28%`) / `2.121 ms` cold (`2.89%`). On `text` (`15.98 ms`): `0.654 ms` (`4.09%`) -> `0.287 ms` (`1.80%`).
- **Rule 1 Verdict (PARTIAL / MISS):** `F_avx2_5n` / `F_avx2_5n_64b` wins `11/11` everywhere and clears `>= 2.0×` warm on `text` (`2.30–2.40×`), `random` (`2.23–2.29×`), and `wikidata` BASE (`2.04–2.10×`, `1.90×` JCC), but cold DRAM read bandwidth on this VM (~`5.5–5.8 GB/s`) caps cold speedup at `1.60–1.73×` and leaves inline discovery share at `~2.3%` warm (`~2.9%` cold) vs the frozen `<= 1.2%` gate. It remains a genuine **~1.7×–2.4×** drop-in improvement over `F4_scalar` that cuts inline discovery tax roughly in half.

### 3.4 Axis B: Held-Out Confirmation & Guard Suite (`n = 11` paired alternating rounds)

#### Held-Out `wikidata` (`blocks[215..431]`, 216 blocks, `12,648,183` syms)
| Arm | `BASE` warm (`ms` / vs S0 / vs S1 / wins S0) | `BASE` cold32m (`ms` / vs S0 / vs S1) | `JCC-32B` warm (`ms` / vs S0 / vs S1 / wins S0) |
|---|---:|---:|---:|
| `s0_u16` | `36.942` (`1.0000×` / `0.9884×`) | `36.938` (`1.0000×` / `1.0192×`) | `36.554` (`1.0000×` / `1.0027×`) |
| `s1_u8` | `37.398` (`1.0117×` / `1.0000×`, 3/11) | `36.356` (`0.9812×` / `1.0000×`) | `36.603` (`0.9973×` / `1.0000×`, 6/11) |
| `s2_b10_2l` | `33.892` (`0.9153×` / `0.9096×`, 11/11) | `33.067` (`0.8941×` / `0.9094×`) | `32.030` (`0.8799×` / `0.8924×`, 11/11) |
| `s2_b10_2l_paid` | `34.281` (`0.9245×` / `0.9175×`, 11/11) | `34.200` (`0.9222×` / `0.9408×`) | `33.123` (`0.9155×` / `0.9289×`, 11/11) |
| `s3_b9_2l` | `35.998` (`0.9768×` / `0.9655×`, 11/11) | `36.010` (`0.9747×` / `0.9923×`) | `35.295` (`0.9691×` / `0.9750×`, 9/11) |
| `m1_b14k_2l` | `37.121` (`1.0061×` / `0.9932×`, 4/11) | `36.995` (`1.0024×` / `1.0182×`) | `36.076` (`1.0026×` / `1.0009×`, 5/11) |
| `m2_b12k_2l` | `37.841` (`1.0254×` / `1.0113×`, 0/11) | — | `36.871` (`1.0151×` / `1.0264×`, 2/11) |
| `m3_b14k_2l_paid` | `38.103` (`1.0348×` / `1.0191×`, 0/11) | `38.177` (`1.0309×` / `1.0520×`) | `37.430` (`1.0282×` / `1.0370×`, 1/11) |
| `m4_b12k_2l_paid` | `39.158` (`1.0617×` / `1.0422×`, 0/11) | — | `38.999` (`1.0576×` / `1.0655×`, 0/11) |
| `m5_b8k_3l_paid` | `58.094` (`1.5746×` / `1.5589×`, 0/11) | — | `57.324` (`1.5967×` / `1.5835×`, 0/11) |
| `m6_ma14k_2l_paid` | `38.469` (`1.0424×` / `1.0290×`, 0/11) | — | `38.444` (`1.0457×` / `1.0549×`, 0/11) |
| `m7_b14k_2l_f4_paid` | `38.931` (`1.0540×` / `1.0383×`, 0/11) | — | `37.744` (`1.0434×` / `1.0603×`, 0/11) |
| `m8_regime_2l` | **`33.059` (`0.8958×` / `0.8854×`, 10/11)** | `33.119` (`0.8963×` / `0.9135×`) | **`32.131` (`0.8870×` / `0.8833×`, 11/11)** |
| **`m8_regime_2l_paid`** | **`34.351` (`0.9286×` / `0.9169×`, 11/11)** | `34.444` (`0.9317×` / `0.9443×`) | **`33.063` (`0.9068×` / `0.9159×`, 11/11)** |

#### `text` (15 blocks, 6.00 active tables/block, all `multi`) & Guard Corpora (`n = 11`, warm)
| Corpus (Regime) | Arm | `BASE` (`ms` / vs S0 / vs S1 / wins S0) | `JCC-32B` (`ms` / vs S0 / vs S1 / wins S0) |
|---|---|---:|---:|
| `text` (6 tbl, `multi`) | `s0_u16` / `s1_u8` | `15.979` / `15.605` (`0.9789×`) | `15.658` / `15.449` (`0.9891×`) |
| `text` | `s2_b10_2l` / `s2_b10_2l_paid` | `15.867` (`0.9883×`) / `15.957` (`1.0003×`) | `15.104` (`0.9661×`, 11/11) / `15.481` (`0.9862×`) |
| `text` | `s3_b9_2l` / `m1_b14k_2l` | `18.102` (`1.1306×`) / `18.187` (`1.1422×`) | `18.056` (`1.1344×`) / `17.828` (`1.1386×`) |
| `text` | `m3_b14k_2l_paid` / `m5_b8k_3l_paid` | `18.768` (`1.1671×`) / `28.920` (`1.8098×`) | `18.180` (`1.1489×`) / `28.797` (`1.8529×`) |
| `text` | `m8_regime_2l` / `m8_regime_2l_paid` | `15.808` (`0.9828×`) / `16.295` (`1.0166×` / `1.0444×` vs S1) | `15.225` (`0.9689×`) / `15.579` (`0.9946×` / `1.0054×` vs S1) |
| `records` (6 tbl, `!multi`) | `s2_b10_2l` / `s2_b10_2l_paid` | `40.976` (`0.8720×`) / `43.074` (`0.9074×`) | `41.103` (`0.8680×`) / `43.024` (`0.9076×`) |
| `records` | `m3_b14k_2l_paid` | `40.812` (`0.8626×` / `0.8808×`, 11/11) | `41.446` (`0.8740×` / `0.8952×`, 10/11) |
| `records` | **`m8_regime_2l` / `m8_regime_2l_paid`** | **`38.748` (`0.8224×`) / `40.326` (`0.8496×` / `0.8677×`, 11/11)** | **`39.197` (`0.8234×`) / `40.940` (`0.8618×` / `0.8788×`, 11/11)** |
| `random` (6 tbl, `!multi`) | `s2_b10_2l` / `s2_b10_2l_paid` | `28.688` (`0.7619×`) / `29.543` (`0.7841×`) | `29.481` (`0.7675×`) / `30.330` (`0.7879×`) |
| `random` | **`m8_regime_2l` / `m8_regime_2l_paid`** | **`28.145` (`0.7502×`) / `29.505` (`0.7845×` / `0.7987×`, 11/11)** | **`29.355` (`0.7620×`) / `30.554` (`0.7927×` / `0.8144×`, 11/11)** |
| `runs` (1 blk, 6 tbl, `multi`) | `m3_b14k_2l_paid` / `m8_regime_2l_paid` | `0.344` (`1.4192×`) / `0.246` (`1.0535×` / `1.0205×` vs S1) | `0.322` (`1.3553×`) / `0.257` (`1.0946×` / `1.0984×` vs S1) |
| `pattern` (22 blks, 1 tbl) | `m8_regime_2l_paid` | `0.021` (`0.8579×` / `0.8558×`, 10/11) | `0.022` (`0.8699×` / `0.8711×`, 10/11) |
| `onebyte` (1 blk, 41 syms) | `m8_regime_2l_paid` | `0.002` (`1.0829×` / `1.0731×`, 2 us timer floor) | `0.002` (`1.0832×` / `1.0534×`, 2 us timer floor) |

### 3.5 Deterministic Callgrind Proof of the Two-Regime Pareto Law
Simulated with `valgrind --tool=callgrind --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64` (inclusive `run_scan_arm`; `D1` is exact `32 KiB 8-way`; Valgrind uses host L3 for LL):

| Corpus (Regime) | Arm | `Ir` | `Dr` | `Dw` | `D1mr` (`32 KiB`) | `D1mw` | Delta vs `s2_b10_2l` |
|---|---|---:|---:|---:|---:|---:|---|
| `wikidata:heldout` | `s0_u16` | 191,881,643 | 30,081,755 | 17,879,857 | 339,771 | 452,110 | — |
| `wikidata:heldout` | `s1_u8` | 184,858,775 | 28,034,160 | 16,168,886 | 262,627 | 247,132 | `-45.3% D1mw` vs S0 |
| `wikidata:heldout` | `s2_b10_2l` | 211,239,361 | 43,718,309 | 24,796,784 | 899,994 | 282,093 | baseline 2-lane (`0.88–0.92×` time) |
| `wikidata:heldout` | `m1_b14k_2l` | 227,710,120 | 48,666,831 | 27,561,706 | **464,454** | 251,503 | **`-48.4% D1mr`, `+7.8% Ir (+16.47M)` -> LOSES (`1.00×`)** |
| `wikidata:heldout` | `m8_regime_2l` | 211,245,092 | 43,719,713 | 24,796,784 | 899,994 | 282,093 | matches `s2_b10_2l` (`0.89–0.90×` time) |
| `wikidata:heldout` | `m8_regime_2l_paid` | 215,715,518 | 44,315,941 | 24,812,998 | 994,480 | 282,602 | `+2.1% Ir` for `F_avx2_5n_64b` + reconcile (`0.91–0.93×`) |
| `text:all` (`multi`) | `s0_u16` | 79,653,507 | 12,931,026 | 8,026,213 | 168,901 | 176,301 | — |
| `text:all` (`multi`) | `s1_u8` | 76,539,102 | 11,929,092 | 7,218,621 | 128,232 | 91,755 | — |
| `text:all` (`multi`) | `s2_b10_2l` | 93,923,573 | 20,715,020 | 12,521,825 | 557,675 | 113,696 | `48 KiB > 32 KiB L1d` (`0.97–0.99×` time) |
| `text:all` (`multi`) | `m1_b14k_2l` | 107,687,279 | 24,563,381 | 15,197,839 | **246,368** | 108,278 | **`-55.8% D1mr (-311k)`, `+14.7% Ir (+13.76M)` -> LOSES (`1.14×`)** |
| `text:all` (`multi`) | `m8_regime_2l_paid` | 95,676,802 | 20,947,331 | 12,526,208 | 594,228 | 113,637 | `+1.9% Ir` paid (`0.995–1.017×` time) |
| `records:all` (`!multi`) | `s1_u8` | 222,896,678 | 28,163,954 | 16,879,229 | 308,311 | 168,961 | — |
| `records:all` (`!multi`) | `s2_b10_2l` | 253,025,913 | 56,652,212 | 30,304,803 | 3,196,448 | 284,833 | `48 KiB > 32 KiB L1d` (`0.87×` time) |
| `records:all` (`!multi`) | `m8_regime_2l` | 258,502,230 | 58,725,484 | 32,001,678 | **711,872** | 223,467 | **`-77.7% D1mr (-2.48M)`, `+2.2% Ir (+5.48M)` -> WINS (`0.82×`)** |

**Causal mechanism:** Shrinking LUT width `B=10 -> B=9/8` genuinely achieves its intended L1d residency effect (`-48.4%` `D1mr` on `wikidata`, `-55.8%` on `text`, `-77.7%` on `records`). However, the instruction-vs-miss exchange ratio splits sharply by `multi` packing:
- On **`!multi` (`K=1`) 6-table corpora** (`records`), `B=9` sacrifices zero multi-symbol packing (`+2.16% Ir`) while eliminating `2.48M` L1d read misses (`0.45` L1d misses saved per added instruction), producing a decisive **`-5.0 pp` speedup over `B=10` 2-lane** (`0.822×` unpaid / `0.850–0.862×` fully paid vs `S0`).
- On **skewed `multi` (`K<=3`) corpora** (`text`, `wikidata`, `runs`), shrinking even the lower-frequency tables from `B=10 -> B=9/8` collapses `K=2/K=3` packing and spills 9–10-bit codes into `SubLut`, costing `+13.76M` extra instructions on `text` for only `311k` saved L1d misses (`0.022` misses saved per added instruction — `20×` worse exchange ratio), guaranteeing a net CPU loss (`+14%..+18%` on `text`, `+10%..+15%` on `wikidata`, `+30%..+42%` on `runs`).
- **3-lane (`M5_budget8k_3L_paid`):** Clear loss (`1.57–1.85×`) from `B=8` lookup/SubLut explosion combined with x86-64 15-GPR register pressure.

### 3.6 Axis C: Parallel Scan & End-to-End Byte-Exact Decode (`bench-pipeline --rounds 7`, `BASE`, VM 2-vCPU Diagnostic)
Full paid pipeline (`F_avx2_5n_64b` discovery + parallel scan + exact `reconcile_receipts` + full `OpenCells` decode byte-exact parity against `mibz2::decode`; `VmHWM = 461,732 KiB`, dominated by the `2 × 209.7 MB` reference & decoded verification buffers):

| Corpus (`decoded_bytes`, parity) | `1T_S0` CPU | `1T_M8_regime_paid` CPU (vs `1T_S0`) | `2T_S1_paid` CPU (`wall`) | `2T_M8_regime_paid` CPU (vs `2T_S1` CPU) |
|---|---:|---:|---:|---:|
| `wikidata` (`209,700,196 B`, EXACT) | `73.50 ms` | **`67.88 ms` (`0.9236×`)** | `74.08 ms` (`117.13 ms`) | **`67.49 ms` (`0.9110×`)** (`wall 108.44 ms`, `0.9258×`) |
| `text` (`15,875,364 B`, EXACT) | `16.35 ms` | `16.44 ms` (`1.0053×`) | `16.50 ms` (`33.32 ms`) | `17.05 ms` (`1.0333×`) (`wall 33.54 ms`, `1.0065×`) |
| `records` (`9,600,000 B`, EXACT) | `47.62 ms` | **`40.13 ms` (`0.8427×`)** | `48.37 ms` (`97.70 ms`) | **`41.53 ms` (`0.8584×`)** (`wall 71.99 ms`, `0.7369×`) |
| `random` (`8,000,000 B`, EXACT) | `38.28 ms` | **`29.73 ms` (`0.7768×`)** | `38.61 ms` (`71.51 ms`) | **`30.89 ms` (`0.8001×`)** (`wall 62.65 ms`, `0.8761×`) |

*(Note: `2T` wall > `1T` wall on this 2-vCPU cloud VM reflects hypervisor vCPU scheduling/contention and is a VM diagnostic only, never an i9-10900K wall measurement. The CPU-time column isolates real per-core scan work and shows `2T_M8_regime_paid` saving `8.9%` scan CPU on `wikidata`, `14.2%` on `records`, and `20.0%` on `random` in a parallel-discovery setting where boundary discovery is already paid for multi-core splitting.)*

### 3.7 Honest Frozen-Rule Verdict & Reconsideration Against #3173 / #3183
- **Rule 0 (Exactness & Safety):** **PASS** (`3,920` block-arm checks, `383.2M` syms, `20,738` finder proofs, `11` malformed cases, `5` planted false magics, `0` non-finder `vzeroupper`, `#![forbid(unsafe_code)]` decoder core).
- **Rule 1 (`avx2-nibble-magic-discovery`):** **PARTIAL / MISS** on the frozen `>= 2.0×` cold + `<= 1.2%` share bar (`2.04–2.40×` warm on `wikidata` BASE / `text` / `random`, `1.60–1.73×` cold at VM DRAM bandwidth limit, `~2.3%` inline share on full `wikidata`). Reusable **~1.7×–2.4×** improvement over `F4_scalar`.
- **Rule 2 (`l1d-budgeted-multilane-huff-scan` & `M8_regime_2l_paid`):** **SCOPED STOP**.
  1. **Primary mechanism (`B<10` heterogeneous L1d budgeting on skewed `multi` tables, `M1`–`M7`) fails cleanly:** Despite cutting L1d read misses `-48.4%` (`wikidata`) and `-55.8%` (`text`), losing `K=2/K=3` packing inflates dynamic instructions `+7.8%..+14.7%` and regresses CPU across all skewed corpora (`1.03–1.06×` paid `wikidata`, `1.15–1.19×` paid `text`, `1.36–1.42×` `runs`).
  2. **Prospective rescue (`M8_regime_2l_paid`) confirms the two-regime Pareto law but does not clear the strict combined Rule 2 gate:** It achieves `0.9068×` (`JCC-32B`) / `0.9286×` (`BASE`) vs `S0` (`0.9159–0.9169×` vs `S1`, `11/11` wins) on held-out `wikidata`, `0.850–0.862×` on `records`, and `0.785–0.793×` on `random`, while holding neutral on `text` (`0.995×` JCC / `1.017×` BASE vs `S0`, `1.005–1.044×` vs `S1`) and `runs` (`1.021–1.098×` vs `S1` on a 0.24 ms single block). It therefore misses the `<= 0.920×` BASE `wikidata`, `<= 0.940×` `text`, and `<= 1.020×` guard gates.
- **Reconsideration against #3173 (`validation-swarm-handoff`) & #3183 (`implementation-swarm-handoff`):** Unlike boundary-only speculation (`tile-mask-through-worker`, `1.074×` loss) or scheduler-side detours (`entrant-threads` `3.28×`, `width-deadline`, `line-rendezvous`), direct 2-lane `M8_regime` interleaved decoding performs zero redundant passes and cuts real per-core scan CPU by `-7%..-9%` on `wikidata` (`-8.9%` in 2T parallel scan where discovery is already amortized by parallel splitting) and `-14%..-22%` on uniform `!multi` corpora (`records`, `random`). However, because `B<10` shrinking cannot breach the 32 KiB L1d Pareto wall on 6-table `multi` `text` and Rule 2 stops cleanly here, **no i9-10900K workstation run is queued and no production files are edited**. Any future physical parallel-scanner adoption (e.g. a multi-core discovery-pool reader that already pays block discovery) can directly reuse `F_avx2_5n_64b` and the zero-call safe BMI2 2-lane `RegimeAware` leaf (`span_2lane_multi_const_bmi2`) as a per-core multiplier.
