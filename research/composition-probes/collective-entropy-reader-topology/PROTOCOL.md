# Frozen Protocol: Collective Canonical Entropy Actions and Streaming Reader-Scanner-Worker Topology

**Investigation:** `decoder-composition--collective-entropy-reader-topology`  
**Mechanisms:** `collective-zerostreak-tail-huff-entropy`, `zero-feeder-caller-scanner-reader-topology`  
**Branch:** `research/collective-entropy-reader-topology`  
**Safety & Scope:** `#![forbid(unsafe_code)]` across the entire probe crate; zero root `src/` edits; zero workstation queue entries or spend; finite budget <= 3.5 active hours on the local 2-vCPU Xeon VM.

---

## 1. Question and Non-Overlap

The physical i9-10900K sentinel-tour experiment (`2026-12-12-1607-physical-issue.md`, PR #3097, `2026-12-12-tour-release-readback.md`) showed that saving 145 core-ms on 8 workers moved `BzReader` wall time by only **1.27 ms** with live scanning (`157.12 -> 155.65 ms`, serial scanner CPU **151.37 ms**, empty-queue `JobRecv` starvation **171–229 worker-ms**) versus **14.97 ms** with supplied symbols (`143.65 -> 128.57 ms`). Meanwhile, PR #3070 (`pool-vs-reader-regime`) and PR #3072 (`flat-spelling-tour-factorial`) showed that shipped `BzReader` spawns `W + 3` threads (`feeder + scanner + W workers + caller`) and allocates `4 * W` slots, incurring `+30%..+66%` kernel CPU, `2.0x–4.4x` minor page faults, `+21..+27 MiB` higher baseline RSS, and severe OS runqueue preemption of the serial scanner (`183 -> 1,200 ms`).

This investigation tests two complementary, 100% safe (`#![forbid(unsafe_code)]`) levers that remain orthogonal to parallel `BLOCK_MAGIC` discovery pools, multi-lane Huffman interleaving, zero-syms Huff+RLE2+MTF fusion, and equivariant intra-block MTF/OutQ16 packetisation:

1. **Part A — Collective Canonical Huffman Entropy Actions (`E0..E6`):**
   - `E0_shipped`: Exact baseline (`src/block.rs` + `src/huff.rs` `B=10 K<=3`, 2-pass `fill_lut`/`fill_triples`, 5-step non-overlapped `K=1`, out-of-line `SubLut`, `chunk: [u8; 1042]` -> `Vec<u16>`).
   - `E1_zstreak`: `E0` + **`lut[0]` `ZERO_STREAK` collective 1-bit `lzcnt` decoding**. In canonical Huffman coding, whenever `min_len == 1`, the unique 1-bit codeword is `0`, so LUT index `0` (`10` consecutive zero bits) guarantees `>= 10` consecutive copies of `s_zero`. Tagging `lut[0]` with `ZERO_STREAK` (`cnt == 0` slow-branch tag -> zero extra instructions on the other 1,023 LUT entries) decodes `10..=56` consecutive copies of `s_zero` in one `r.buf.leading_zeros()` step. First run an exact census of `min_len == 1` tables, `lut[0]` hits, and streak lengths across all corpora before scoring.
   - `E2_build_gate`: `E0` + **100% safe single-write `K=3` table builder + per-table selector-count gating** (`K=2` gated on `group_sel[g] >= T_PAIR`, `K=3` gated on `group_sel[g] >= T_TRIPLE`, writing each `lut[0..1024]` entry once instead of `fill_lut` + `fill_triples`).
   - `E3_tail_ov4_sub`: `E0` + **cross-run persistent `Reg`** (skipping redundant entry `r.refill` when `r.live >= 46` across coalesced runs), **1-refill 50-symbol run tail** (`rem_syms < 12` decoded without per-step `r.live < 10` checks), **4-step overlapped `K=1` refill** (`!self.multi`), and **inline `SubLut` hit** (avoiding `#[inline(never)] decode_entry_slow` call on `SUB_PTR` hits).
   - `E4_u8_direct`: `E3` + **direct `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }`** output (removing `chunk: [u8; 1042]` staging and `u8 -> u16` widening).
   - `E5_full_u16`: Composed `E1 + E2 + E3` preserving the exact `Vec<u16>` `Symbols` contract (drop-in compatible with shipped `src/block.rs` / `StreamDecoder`).
   - `E6_full_u8`: Composed `E1 + E2 + E3 + E4` emitting compact `SymBuf` (`u8 + pos256`).

2. **Part B — Alternative Streaming Reader / Scanner / Worker Responsibility Splits (`R0..R4 + P`):**
   All streaming arms (`R0..R4`) implement exact streaming `impl Read` + `BufRead` block lending with bounded memory and exact `(ErrorKind, block, bit)` malformed-input parity (zero whole-file `&[u8]` requirement, zero whole-file fallback):
   - `R0_bz_shipped`: Shipped `mibz2::BzReader::parallel_workers` (`W + 3` threads: feeder + scanner + `W` workers + caller; `4 * W` slots).
   - `R1_zero_feeder`: **Zero-Feeder Direct-Read Scanner (`W + 2` threads, `2 * W` slots)**: eliminates the `mibz2-read` feeder thread and its `2 x 4 MiB` `sync_channel` copy; the scanner reads directly from `R: Read` into a single compacting `4 MiB` sliding buffer, uses `2 * W` slots capped by `READY_BYTES`, and returns `Symbols` buffers immediately after MTF/decode. Maps **1:1 to 10 cores at `W = 8` on the i9-10900K** (removing the 11th oversubscribing thread).
   - `R2_caller_scanner`: **Caller-Is-Scanner (`W + 1` threads, `2 * W` slots)**: eliminates *both* `mibz2-read` feeder and dedicated `mibz2-scan` thread. The caller's `fill_buf()` / `read()` drives scanning directly whenever `Ready[next]` is absent or `Jobs` drops below `low_water = W`, keeping workers fed during service wait and self-pacing memory to caller demand. Maps to **9 threads at `W = 8` (or 10 threads at `W = 9`) on the i9-10900K**.
   - `R3_zf_collective`: `R1_zero_feeder` composed with **`E5_full_u16`** collective entropy scanner (`W + 2` threads).
   - `R4_cs_collective`: `R2_caller_scanner` composed with **`E5_full_u16`** collective entropy scanner (`W + 1` threads).
   - `P_pooled`: Non-streaming whole-slice `mibz2::pooled::decode_pooled_with` reference (`W` workers + caller, `&[u8]` input).

3. **Part C — Interaction with Faster Workers (Stock `OpenCells` `C` vs `Flat+Tour` `FT` / Simulated Fast-Worker Knee) and i9-10900K Trace-Grounded Coupling Model:**
   - Compare `R0..R4` across `W in {1, 2, 3, 4, 8}` with exact per-thread `CLOCK_THREAD_CPUTIME_ID`, `/proc/thread-self/schedstat` (user/kernel CPU + OS runqueue wait), `Jobs` empty-queue starvation wait, `minflt`, and `VmHWM` peak RSS.
   - Explicitly test the **critical falsifier on `R2`/`R4` (`Caller-Is-Scanner`)**: at high `W` when scanner-bound, coupling `caller_fold` onto the scanner core raises the critical-path thread duration by `+caller_fold` (`~15 ms` on i9), predicting `R1`/`R3` (`W + 2`) wins in scanner-bound high-core regimes while `R2`/`R4` (`W + 1`) wins on low-core / oversubscribed / low-RSS regimes.
   - Ground the 8-worker / 10-core i9-10900K projection strictly in the pinned i9 receipts (`2026-12-12-1607-physical-issue.md`, `2026-12-12-tour-release-readback.md`), explicitly labeled as a **trace-grounded model**, never as a physical i9 measurement.

---

## 2. Exactness & Malformed-Input Parity Contract (Mandatory Gate)

Every arm (`E0..E6`, `R0..R4`) must pass with **0 failures** before any timing is accepted:
1. **Symbol & bit-pos exactness (`E0..E6`):** Every block's `crc`, `orig_ptr`, `seq_to_unseq`, `eob`, `max_len`, `end_bit`, and every symbol `syms[0..len]` must match `mibz2::block::read_item_with_scratch` identically across all blocks of `wikidata.bz2` (431 blocks, 24,979,299 symbols), `text.bz2`, `random.bz2`, `records.bz2`, `runs.bz2`, and `multistream.bz2`.
2. **LUT bit-exactness (`E2` single-write builder):** For every active table on all corpora, the single-write `K=3` LUT must match the 2-pass `build_into` LUT entry-for-entry when `build_pairs` and `build_triples` match.
3. **Byte-exact full decode (`R0..R4`, `P`):** Exact SHA-256 and `u64` fold parity against `mibz2::decode` (and `wikidata_x4` fold `2207528678264994632`, 838,800,784 bytes, 1,724 blocks) across all corpora and all `W in {1, 2, 4, 8}`, including small-chunk `Read::read` (1 B, 7 B, 4096 B, 65536 B) and `BufRead::fill_buf` lending.
4. **Malformed-input & edge-case parity (`E0..E6` and `R0..R4`):** Exact `(ErrorKind, block, bit)` and prefix-bytes-before-error parity against shipped `mibz2::BzReader` across >= 25 adversarial/malformed cases:
   - empty input (`Empty`), bad header (`NotBz2`), bad level (`BZh0`, `BZh:`),
   - truncated mid-header, mid-bitmap, mid-selectors, mid-code-lengths, mid-payload, mid-trailer (`Truncated`),
   - bad block magic (`BadBlockMagic`), randomised flag (`Randomised`), bad `orig_ptr` (`BadOrigPtr`), zero symbols (`NoSymbols`), bad group count (`BadGroups`), zero selectors (`BadSelectors`), invalid selector unary code (`BadSelector`), selector overrun (`SelectorOverrun`), invalid code length (`BadCodeLength`), invalid Huffman prefix (`BadHuffmanCode`),
   - bad block CRC (`BlockCrc`), bad stream combined CRC (`StreamCrc`), trailing garbage after valid stream (`TrailingData`),
   - valid empty stream (`BZh9` + `END_MAGIC`), mixed-level concatenated multi-stream (`BZh1`..`BZh9`), `alpha == 258` with frequent `sym == 256`, non-injective `seq_to_unseq`, and extreme `min_len == 1` all-zero-bit streak blocks (including streaks crossing 50-symbol selector boundaries and terminating at `EOB`).

---

## 3. Measurement Protocol & Frozen Decision Rules

- **Hardware:** Local 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2, 32 KiB L1d, 256 KiB L2, shared cloud host). VM timings are explicitly distinguished from i9-10900K target-machine evidence.
- **Builds:** Portable fat-LTO (`opt-level = 3, lto = "fat", codegen-units = 1`) in both **default** and **JCC-32B** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds.
- **Pairing & Order:** `n = 11` paired alternating rounds per experiment (ABBA / reversed order on odd rounds) to cancel shared-host drift, with 1 untimed warmup round before measurement. Both **warm** and **L3-cold** (64 MiB buffer flush) passes for Part A.
- **Statistics:** Median and non-parametric 95% CI on paired within-round ratios (`arm / control`, order statistics `[2, 10]` for `n = 11`), plus exact `clock_gettime(CLOCK_THREAD_CPUTIME_ID)`, `/proc/thread-self/schedstat`, `getrusage` (`ru_utime`, `ru_stime`, `ru_minflt`), and `/proc/self/status` `VmHWM`.

### Frozen Decision Rules
1. **Part A (`E1..E6` vs `E0_shipped`):**
   - **Individual mechanism PASS:** paired median `<= 0.985x` (CI upper `< 1.000x`) on `wikidata` or `<= 0.920x` on `records`/`random`/`runs`, with zero guard regressions (`<= 1.015x` across all 5 corpora). Otherwise record **NEUTRAL/STOP** honestly (in particular, if `E1_zstreak` triggers too rarely on `wikidata` to register, report its exact census and scoped verdict — e.g. runs-only or STOP — without hiding it).
   - **Composed `E5_full_u16` PASS:** paired median `<= 0.960x` on `wikidata` (both default and JCC-32B) and `<= 0.920x` on `records`/`random`, with `<= 1.010x` on every guard corpus.
2. **Part B (`R1..R4` vs `R0_bz_shipped` and `P_pooled`):**
   - **Topology PASS:** `R1_zero_feeder` and/or `R2_caller_scanner` reduce peak RSS (`VmHWM`), `minflt`, kernel CPU (`ru_stime`), and OS runqueue preemption (`schedstat` wait) vs `R0_bz_shipped` with `<= 1.00x` total process CPU and exact streaming `impl Read` parity.
   - **Coupling Falsifier (`R2` vs `R1`):** Explicitly measure `caller_fold + scan` coupling in `R2`/`R4` vs decoupled `R1`/`R3` across `W in {1, 2, 4, 8}`, reporting where `R2` (`W + 1`) dominates and where `R1` (`W + 2`) dominates.
