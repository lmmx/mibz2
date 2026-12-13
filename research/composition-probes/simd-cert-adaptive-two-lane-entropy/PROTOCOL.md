# Pre-Data Frozen Protocol: Exact 8-Shift AVX2 Block-Boundary Discovery, Early Header Certification, and L1d-Budgeted Adaptive Two-Lane Entropy Pool

**Investigation:** `decoder-composition--simd-cert-adaptive-two-lane-entropy`
**Mechanisms:** `avx2-vpshufb-exact-shiftmask-discovery`, `early-header-cert-adaptive-two-lane-pool`
**Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
**Draws on:**
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (PR #3097 physical sentinel readback: 151.37 ms live serial scanner masks Tour's 14.97 ms supplied saving down to 1.27 ms)
- `research/composition-probes/pool-vs-reader-regime` (PR #3070: serial scanner crossover $W^*$, `slots = 2*W` RSS saving `-14.5 MiB`, `FT` super-additive synergy)
- `research/composition-probes/flat-spelling-tour-factorial` (PR #3072: `pooled.rs` `block_magics` costs `51.4 ms` VM CPU; `FT` cuts CPU `-7.4%..-10.1%` but pushes `8W` RSS to `1.11–1.19x`)
- `research/parallel-bitstream-scan` (`F4_chunks32_8k` scalar discovery `3.35 GB/s`, exact bit-chain reconciliation)
- `frontier/dead-ends.tsv` rows 81 & 96 (unconditional two-lane Huffman cut `wikidata` scan to `0.9076x` but thrashed 32 KiB L1d on 6-table `text`; explicitly left open per-block adaptive two-lane gated to L1d table budget)

**Scope & Safety Constraints:**
- Zero edits to repository `src/`, `Cargo.toml`, or `bench/workstation-queue.txt`.
- All overlay binaries compile into `target/simd-cert-2l/` from an unmodified copy of `src/` (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, generic `x86_64` with runtime feature detection).
- All modules except the isolated AVX2 discovery leaf (`discovery.rs`) use `#![forbid(unsafe_code)]`. The AVX2 discovery leaf uses `#![deny(unsafe_op_in_unsafe_fn)]`, runtime `is_x86_feature_detected!("avx2")`, explicit slice bounds proofs, `objdump` verification (0 bounds checks, 0 stack spills, 0 unexpected `vzeroupper`), and exhaustive differential verification against a bit-by-bit reference finder `F0`.
- **Host distinction:** All timings in this investigation run on the 2-vCPU Intel Xeon @ 2.30 GHz VM (AVX2/BMI2, 32 KiB L1d). No VM wall-time is presented as i9-10900K target evidence; steal-immune process CPU (`ru_utime + ru_stime`), per-thread `/proc/thread-self/schedstat` execution/wait nanoseconds, peak RSS (`VmHWM`), `minflt`, and instruction/op counts are primary VM metrics.
- **Finite effort budget:** <= 2 hours active work, local VM only, zero workstation spend.

---

## 1. Frozen Mechanisms & Exact Contracts

### 1.1 Exact 8-Shift Block-Boundary Discovery (`discovery.rs`)
For `BLOCK_MAGIC = 0x3141_5926_5359` starting at bit `8p + s` (`s in 0..=7`, `8p + s + 48 <= 8 * data.len()`), bytes `data[p+1..=p+5]` are uniquely determined by `s`:
$$B_k[s] = \bigl(\text{BLOCK\_MAGIC} \gg (40 - 8k + s)\bigr) \mathbin{\&} \text{0xFF}, \qquad k \in \{1, 2, 3, 4, 5\},\; s \in \{0,\dots,7\}.$$
Because there are exactly 8 shifts (`s in 0..=7`), an 8-bit lane encodes the exact shift mask with zero per-byte false positives via two 16-byte nibble tables `(LO_k, HI_k)`:
$$\text{mask}_k(x) = \text{LO}_k[x \mathbin{\&} 15] \mathbin{\&} \text{HI}_k[x \gg 4] \quad\Longleftrightarrow\quad \text{bit } s \text{ set iff } x = B_k[s].$$
Intersecting `mask_1(data[i]) & mask_2(data[i+1])` (2-byte filter, FP rate `8/65536 = 1/8192`) or `& mask_3(data[i+2])` (3-byte filter, FP rate `8/16777216 = 1/2097152`) across 32 bytes in parallel with AVX2 `_mm256_shuffle_epi8` and `_mm256_testz_si256` locates every `BLOCK_MAGIC` in `[start_byte, end_byte)` with exact bit offset `8*(i - 1) + s` verified against all 48 bits.

**Arms:**
- `M0_pooled`: shipped `src/pooled.rs::block_magics` (64-pattern `BLOCK+END` 8 KiB bitset)
- `M1_f4_block`: `#![forbid(unsafe_code)]` `BLOCK_MAGIC`-only 32-pattern `chunks_exact(32)` 0-spill 8 KiB bitset
- `M2_swar_2b`: `#![forbid(unsafe_code)]` portable exact 8-shift 2-byte table filter (unrolled 8B/iter)
- `M3_avx2_2b`: AVX2 `vpshufb` exact 8-shift 2-byte filter (64B/iter unrolled, B5-audited)
- `M4_avx2_3b`: AVX2 `vpshufb` exact 8-shift 3-byte filter (64B/iter unrolled, B5-audited)

### 1.2 Early Header Pre-Certification & L1d-Budgeted Adaptive Two-Lane Entropy (`entropy2l.rs`)
- **Pre-certification (`certify_header`):** Reads only the block header (`magic`, `crc`, `randomised==0`, `orig_ptr <= 10 + 100_000*level`, `in_use16 != 0`, `n_groups in 2..=6`, `n_sel >= 1`, `read_selectors`, `read_lengths`). Rejects false-positive magics in microseconds before allocating LUTs or decoding symbols, and publishes `active_tables = used_groups.count_ones()` and `n_sel`.
- **Adaptive Two-Lane Interleaved Huffman (`decode_two_blocks_adaptive`):**
  - Given two certified blocks `(A, B)`, if `active_tables(A) + active_tables(B) <= L1_BUDGET` (primary `L1_BUDGET = 7`, i.e., `<= 28 KiB < 32 KiB L1d`) and both have `n_sel >= 64`, build both blocks' `Huff` LUTs and execute a zero-selector-boundary two-lane BMI2-specialized interleaved decode loop (issuing Lane A and Lane B LUT loads in parallel to break the 6-cycle `r.buf -> lut -> shlx` dependency chain).
  - Otherwise, fall back cleanly to standard single-lane `decode_runs` (zero L1d thrashing on 6-table `text` / `random` blocks).
  - Exactness contract: identical `Symbols` (`crc`, `orig_ptr`, `seq_to_unseq`, `syms`, `eob`, `max_len`) and exact `end_bit` matching `block::read_item_with_scratch` on every block.

**Arms (Experiment 2 — full paid entropy acquisition including discovery + header cert + Huffman + reconcile):**
- `E0_serial`: shipped `block::read_item_with_scratch` serial chain (control)
- `E1_cert_1l`: `M3_avx2_2b` + header cert + 1-lane decode + reconcile
- `E2_cert_2l_all`: `M3_avx2_2b` + unconditional 2-lane interleaved (`L1_BUDGET = 12`)
- `E3_cert_2l_adapt7`: `M3_avx2_2b` + adaptive 2-lane (`L1_BUDGET = 7`, primary)
- `E4_cert_2l_adapt6`: `M3_avx2_2b` + adaptive 2-lane (`L1_BUDGET = 6`)

### 1.3 Early-Certificate Bounded-Window Caller-Assisting Pool (`cert_pool.rs`)
- **Incremental `256 KiB` stripe discovery:** emits certified `WorkUnit`s as the delivery cursor advances (time-to-first-certificate `< 0.5 ms`, no whole-file blocking pre-pass).
- **Runt-block coalescing:** consecutive tiny blocks (`n_sel < 64`) within a stripe are batched into one `WorkUnit` to eliminate per-runt lock/wakeup/slot churn.
- **Bounded window (`slots = 2*W`, min 4) + LIFO worker-affinity output buffer reuse:** bounds RSS without starving pipeline overlap.
- **Caller-assist work-stealing:** when the calling thread needs candidate `i` and it is not ready yet, the caller actively helps decode an unclaimed `WorkUnit` (or extend stripe discovery) instead of sleeping idle.
- **Paired `2L-Adaptive` worker execution (`CP2`):** when two unclaimed large blocks `(A, B)` with `active_tables(A) + active_tables(B) <= 7` are adjacent in the window, a worker claims `(A, B)`, decodes both Huffman streams interleaved in 2 lanes, immediately runs BWT on `A` and publishes `A` to `Ready` (zero head-of-line delay for `A`), then runs BWT on `B` and publishes `B`.
- **Exact reconciliation & malformed-input parity:** follows the exact `BZh[1-9] -> BLOCK_MAGIC -> end_bit -> ... -> END_MAGIC -> combined_crc` chain; any gap, error, wrong level, or trailing data falls back to `decode_parallel`, preserving 100% byte and `Error { kind, block, bit }` parity.

**Arms (Experiment 3 — full end-to-end decoder across `{Stock C, Flat+Tour FT}` and `{seq/1W, 2W, 3W, 8W}`):**
- `BZ`: shipped `BzReader::parallel` (`4*W` slots)
- `BZ2L`: serial-scanner `BzReader` upgraded with `M3_avx2_2b` + `E3_cert_2l_adapt7` (isolates faster serial scanning alone)
- `P0`: shipped `src/pooled.rs` (`decode_pooled_with`, blocking scalar `block_magics`, `4*W` window, idle caller)
- `CP1`: `CertPool` with 1-lane entropy (`M3_avx2_2b`, incremental stripes, header pre-cert, runt coalescing, `2*W` window, caller-assist)
- `CP2`: `CertPool` with `2L-Adaptive` entropy (`CP1` + paired `<= 7`-table 2-lane interleaved Huffman with immediate per-block publish)

---

## 2. Corpora & Mandatory Pre-Timing Exactness Gates

1. **Pinned primary corpus:** `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 raw B) and `wikidata_x4.bz2` (1,724 blocks, 838,800,784 raw B, 47,419,732 compressed B, LE `u64` fold `2207528678264994632`).
2. **Secondary/guard corpora:** deterministic `text.bz2` (~18 MiB repo prose/source, 6-table L1d stress test), `random.bz2` (~8 MiB PRNG, `!multi` 6-table), `runs.bz2` (~24 MiB periodic/RLE2 heavy), `multistream.bz2` (8 concatenated streams, levels 1..9 + empty 0-block stream).
3. **Mandatory exactness gates (must pass 100% before any timing):**
   - Exhaustive finder proof: `M1..M4` == bit-by-bit `F0` on all 8 bit shifts × 32 byte alignments × lengths `0..128` + stripe boundary splits + planted literal `BLOCK_MAGIC` inside valid payload + all 5 real corpora.
   - Symbol-for-symbol parity: `E1..E4` == `E0_serial` on all 5 real corpora (exact `syms` hash, `end_bit`, `crc`, `orig_ptr`, `eob`).
   - Full byte-for-byte parity: all end-to-end arms (`BZ, BZ2L, P0, CP1, CP2 × {C, FT}`) match Python `bz2.decompress` SHA-256 and LE `u64` fold on all 5 corpora + edge fixtures (empty, 1-byte, single-run, planted false magic, mixed-level multistream).
   - Malformed-input parity: 100% `Error { kind, block, bit }` equality on >= 45 truncated, bit-flipped, bad-CRC, bad-selector, randomised-bit, and trailing-garbage streams.

---

## 3. Frozen Decision Rules

- **D1 (Discovery gate):** `M3_avx2_2b` or `M4_avx2_3b` PASSES iff (a) 100% exhaustive + real-corpus exactness, (b) `objdump` clean (0 bounds checks / 0 unexpected `vzeroupper`), (c) >= 5.0× throughput vs `M0_pooled` and >= 2.0× vs `M1_f4_block` on `wikidata_x4` (both warm & L3-cold), and (d) total discovery CPU < 0.25% of full decode CPU.
- **D2 (Adaptive 2-Lane Entropy gate):** `E3_cert_2l_adapt7` PASSES iff (a) 100% exact symbol/bit parity, (b) total paid entropy CPU (including discovery + header cert + reconcile) <= `0.94x E0_serial` on `wikidata_x4`, AND (c) <= `1.015x E0_serial` on both `text` and `random` (proving L1d-budgeted gating closes dead-end #96's 6-table regression). Otherwise record exact scoped obstruction and price the cost that ate the gain.
- **D3 (End-to-End Composed Architecture gate):**
  - Compare `BZ2L` vs `BZ` under `FT` to quantify how much faster serial scanning alone moves $W^*$ vs parallel discovery.
  - `CP2` (or `CP1`) PASSES as a paid architectural win over `P0` and `BZ` iff across `wikidata_x4` `{w2, w3, w8}` under `FT`: (a) lower total paid process CPU than `P0` and `BZ` (winning >= 4/5 paired rounds), (b) time-to-first-certificate < 1 ms (vs `P0`'s whole-file pre-pass), (c) peak RSS <= `1.08x BZ(C)` (and strictly below `P0(FT)`), and (d) zero regression (> +2% CPU) on `text` / `random` / `runs` / `multistream`.

---

## 4. Attempt 2 Frozen Rescue Addendum (Appended after Attempt 1 Diagnosis, Frozen Before Attempt 2 Timings)

Attempt 1 (pinned on `master` `4a099ad6`, continuing preserved ref `b85e999a`) ran Experiments 1, 2, and 3 to completion (`results/verify.txt`, `results/exp1_discovery.tsv`, `results/exp2_entropy.tsv`, `results/exp3_e2e.tsv`) and revealed three exact, independently verifiable root causes:

1. **Exp1 measurement bug (`M0_pooled` + sub-tick small corpora):** `src/pooled.rs::block_magics(&data, 1)` spawns a worker thread via `std::thread::scope`, so main-thread `/proc/thread-self/schedstat` captured only `~1 ms` spawn/join overhead instead of the worker's `~45 ms` scan (`ru_cpu_ms` showed `79.96 ms` vs `M3`'s `41.02 ms`). Single-pass scans on `0.8–8 MiB` guard corpora also fell below Linux `schedstat` tick granularity (`0.00 ms`).
   - **Rescue `Exp1-R1`:** Measure exact multi-iteration process-wide CPU (`ru_cpu_ms` minus matched `M_noop` startup+read calibration over `K` repetitions totaling `>= 256 MiB` warm, or `K = 4` L3-cold passes `cold64`) across `M0_pooled`, `M0_pooled_inline` (single-thread `find_blocks` without thread-spawn overhead), `M1_f4_block`, `M2_swar_2b`, `M3_avx2_2b`, and `M4_avx2_3b`. Evaluate unchanged Decision Rule D1.
2. **Exp2 bimodal table-count falsification + 869-spill 2L kernel + 82% unpaired large blocks:**
   - Census proved `wikidata.bz2` is strictly bimodal: `tbl_hist = [190, 7, 0, 1, 0, 233]` (`198` tiny runts `< 64` selectors + `233` large blocks ALL with `active_tables = 6`). Thus `active_tables(A) + active_tables(B) <= 7` fired `0/932` large blocks on `wikidata_x4` (falsifying the "mean 3.73 tables/block -> <= 7-table pairs" premise).
   - `objdump` of Attempt 1's `decode_two_lanes_bmi2` showed `3,321` instructions, `0x488`-byte stack frame, `869` stack spill references, and `16` inlined slow paths, destroying the 2-lane gain.
   - `driver.rs` line 282 refused to pair across stream boundaries or runt gaps, leaving `82%` of large blocks unpaired (`84/466` pairs on `wikidata_x4`).
   - **Rescue `Exp2-R1`:** Replace `decode_two_lanes_inner` with a zero-spill safe-Rust 4-step hot loop (`break 'multi` to a single `#[cold] #[inline(never)]` slow handler outside the loop; `objdump` verified), enable rolling cross-stream/cross-runt large-block pairing, and test both `E2_2l_all_r1` (`budget=12`) and `E6_2l_sel_r1` (selector-locality / `!multi` gate: `sum_tables <= 8 || !multi_a || !multi_b || (sel/run >= 2.50)`). Evaluate unchanged Decision Rule D2 (`<= 0.94x E0_serial` on `wikidata_x4`, `<= 1.015x` on `text` and `random`).
3. **Exp3 `caller_assist` extra `Scratch<OpenCells>` overhead + 0 active 2L pairs:**
   - Attempt 1 proved `caller_assist = true` allocated an extra `~8 MiB` `Scratch<OpenCells>` on the caller thread, adding `+1,400..+2,700` `minflt` page faults and `+2.4%..+8.8%` CPU regressions on guard corpora (`text`, `random`, `runs`, `multistream`) and `+4..+8 MiB` extra RSS, whereas `CP1_noassist`/`CP2_noassist` beat `P0` on both CPU and RSS.
   - **Rescue `Exp3-R1`:** Compare `BZ`, `BZ_2W`, `P0` (shipped `pooled.rs` / `PSHL`), `CP1_r1` (`caller_assist = false`, `M3_avx2_2b` incremental stripes, `2*W` window, runt coalescing, 1-lane), and `CP2_r1` (`CP1_r1` + zero-spill paired 2-lane workers on `l1_table_budget = 12` and `CP2_sel_r1` on selector-locality gate) across `wikidata_x4` (`ft`, `W in {1, 2, 3, 8}`) and all 4 guard corpora (`ft`, `W = 2`). Evaluate unchanged Decision Rule D3 (and explicitly compare against `P0`/`PSHL` per #3183 `tile-mask-pool-arm`).
