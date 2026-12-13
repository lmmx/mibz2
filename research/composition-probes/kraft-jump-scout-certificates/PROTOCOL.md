# Frozen Pre-Data Protocol: Header-Only Kraft Jump-Scout & Pre-Parsed Work Certificates

- **Investigation:** `decoder-composition--kraft-jump-scout-certificates`
- **Programme:** `decoder-composition`
- **Mechanisms:** `kraft-header-jump-boundary-scout`, `preparsed-cert-inline-pull-decoder`
- **Status:** Frozen before any timed benchmark or code execution
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to root `src/`, `Cargo.toml`, `tests/`, or `bench/`.
- **Hardware & Evidence Boundary:** All runs execute on a shared 2-vCPU Intel Xeon @ 2.30 GHz Linux VM. All timing results are VM diagnostics only, never target-machine i9-10900K evidence. No workstation queue entry is created or requested.

## 1. Research Question & Prior Art

Recent physical i9-10900K evidence (`docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md`, PR #3097; `tour-release-readback.md`) shows that in shipped `BzReader` (1 serial scanner + 8 workers, 32 slots), absorbing-sentinel touring saves `145 core-ms` of worker CPU yet reduces elapsed wall time by only `1.27 ms` (vs `14.97 ms` when symbols are supplied), because the single serial Huffman scanner burns `151.4 ms` and leaves workers idle in `JobRecv` for `173 worker-ms`. Conversely, whole-slice `pooled.rs` (`pooled-division-equal-cores-i9`, #2793) removes the serial scanner and wins at 4T (`0.813x–0.934x` wall, `0.52x` RSS, `-15%` CPU) but loses at 10T (`1.138x` wall, `1.50x` RSS, `1.29x` CPU) due to unoverlapped full-stream `F4` pre-pass scanning (`100%` of compressed bytes streamed through cache), whole-file slice buffering, `WINDOW_PER_WORKER` output retention, and concurrent BWT L3 thrashing.

Prior parallel discovery probes (`research/parallel-bitstream-scan`, `research/fused-scan-mtf`, `src/pooled.rs`) and concurrent sibling investigations (`streaming-parallel-entropy-reader`, `simd-cert-adaptive-two-lane-entropy`, `idle-worker-speculative-entropy-helping`, `sparse-seed-hungry-entropy`) all locate boundaries either via full-stream `F4`/AVX2 magic scanning (touching 100% of compressed bytes) or spatial stripe seeding, and re-parse block headers when workers begin entropy decoding.

**Our distinct question:**
1. Can **Header-Only Kraft-Expected-Length Jump Discovery (`JumpScout`)** — parsing each block header once to read `(runs, code_lens)`, computing the Kraft expected payload length
   $$\hat{L}_{\text{payload}} = \sum_{g=0}^{n_{\text{groups}}-1} 50\, c_g\, H_{\text{Kraft}}(g) - 25\, H_{\text{Kraft}}(g_{\text{last}}), \qquad H_{\text{Kraft}}(g) = \sum_{s=0}^{\alpha-1} \ell_{g,s}\, 2^{-\ell_{g,s}}$$
   and probing bidirectionally outward from `header_end + round(E_kraft * cal_ratio)` with a scan-budget guard and cheap header pre-filter — discover all compressed block boundaries in stream order while scanning `< 5%` of `wikidata.bz2` bytes (vs `100%` in `F4`) and zero missed blocks?
2. When `JumpScout` runs **inline on demand** (zero dedicated scanner thread) and publishes compact **Pre-Parsed `BlockCert`s** (carrying `runs`, `code_lens`, `seq_to_unseq`, `orig_ptr`, `crc`, `payload_bit`, `n_sel` — eliminating both worker header re-parsing and `116 KiB` `Vec<u16>` cross-thread symbol handover), composed with **runt-block coalescing** (`n_sel < 64`), **bounded byte-window pull execution** (both `&[u8]` slice and bounded 4 MiB `impl Read` streaming window), and **exact bit-chain reconciliation with inexpensive speculative rollback**, how do discovery traffic, handover traffic, worker starvation, paid CPU (per-thread `schedstat` exec vs delay), and peak RSS compare against shipped `BzReader` and `pooled.rs`?

## 2. Exact Semantics & Adversarial Contract

Every decoder arm MUST produce:
- **Byte-exact output** (verified by full-stream SHA-256 and 8-byte wrapping fold matching `mibz2::decode` and Python `bz2`) across every valid corpus and thread count `W in {1, 2, 3, 4}`.
- **Exact malformed-input parity:** identical `mibz2::Error { kind, block, bit }` (matching `mibz2::decode_parallel`) on every malformed case: `Empty`, `BadMagic`, `Truncated` (header, selector, code-len, payload, trailer), `BadBlockMagic`, `BadSelector`, `SelectorOverrun`, `BadCodeLength`, `NoSymbols`, `BadGroups`, `BadSelectors`, `Randomised`, `BadOrigPtr`, `BlockTooLong`, `BadBlockCrc`, `BadStreamCrc`, `TrailingData`.
- **Adversarial speculation-stress exactness:**
  - **Planted false `BLOCK_MAGIC` (`0x3141_5926_5359`):** valid bzip2 streams whose compressed payload literally contains 48-bit `BLOCK_MAGIC` at every bit alignment `0..8` (and specifically planted near `header_end + E_kraft`). Must decode 100% byte-exact with bounded wasted work and zero leaked false blocks.
  - **Adversarial early-EOB spare-selector stream:** valid bzip2 block declaring `n_sel = 2,000` selectors while emitting `EOB` inside group 5 (`actual_bits << E_kraft`), deliberately defeating Kraft length prediction. Must recover cleanly via exact bit-chain rollback (`actual_end_bit != next_cert.start_bit`) and produce byte-exact output.

## 3. Planned Arms (All `#![forbid(unsafe_code)]`, Single Binary)

### A. Boundary Discovery Micro-Arms
- `D_F4`: Full-stream stride-4 aligned `u16` 8 KiB bitset (`chunks_exact(32)`, outlined `#[cold]` confirmation), scanning 100% of compressed bytes for `BLOCK_MAGIC` and `END_MAGIC`.
- `D_JS_Raw`: Uncalibrated `JumpScout` (header parse -> `E_kraft` -> bidirectional expanding `F4` probe from `header_end + E_kraft` with header pre-filter -> `BlockCert`).
- `D_JS_Cal`: Calibrated `JumpScout` (online per-stream large-block EMA ratio clamped to `[0.5, 1.5]` + scan-budget guard at `25%` of predicted payload switching that block's probe to forward `F4` from `payload_bit`).

### B. Full Paid End-to-End Decoder Arms (Matched `OpenCells` Backend)
All arms charge discovery, header parsing, prediction/probe, reconciliation/rollback, entropy decoding, MTF, `OpenCells` inverse BWT, RLE1, CRC, ordered consumption (8-byte wrapping fold over every decoded byte), and teardown:
- `BZ` (control 1): Shipped `mibz2::BzReader::parallel_workers(Cursor, W, 4*W, Kernels::detect(), true)` (1 serial scanner + `W` `OpenCells` workers + 1 feeder + `Vec<u16>` handover).
- `BZ2` (control 1b): Shipped `mibz2::BzReader::parallel_workers` with `slots = 2*W` (tight RSS control from PR #3070).
- `PL` (control 2): Shipped `mibz2::pooled::decode_pooled` (`W` workers, full-stream striped `F4` pre-pass + whole-slice `&[u8]`).
- `JS_RawH` (ablation): Inline on-demand `JumpScout` handing `(start_bit, level)` to unmodified `mibz2::block::read_item_with_scratch` + `decode_owned::<OpenCells>` (isolates discovery + zero-`Vec<u16>` without zero-reparse `BlockCert`).
- `JS_Pull` (challenger 1): Inline on-demand `JumpScout` publishing pre-parsed `BlockCert`s (zero header re-parse! zero `Vec<u16>` handover!) + runt-block coalescing (`n_sel < 64`) + bounded decoded byte window (`READY_BYTES`) + `W` pull workers (`decode_from_cert` -> `decode_owned::<OpenCells>`) + exact bit-chain reconciliation & speculative rollback.
- `JS_Stream` (challenger 2): Streaming `impl Read` `JumpScout` over a bounded `4 MiB` sliding compressed input buffer (never holds the whole compressed file in memory!) + inline `JumpScout` + `W` pull workers + bounded decoded byte window + exact serial error fallback.

## 4. Corpora

1. `wikidata.bz2` (pinned Wikimedia corpus, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B -> 209,700,196 B, 431 blocks, 12 streams) + `wikidata_x4.bz2` (4× concatenation, 47.42 MB -> 838.80 MB, 1,724 blocks).
2. `records.bz2` (`research/pooled-division/corpora/records.bz2`, 2.40 MB -> 2.40 MB).
3. `random.bz2` (`research/pooled-division/corpora/random.bz2`, 1.77 MB -> 2.00 MB).
4. Deterministic `text.bz2` (~6 MiB distinct repository Rust/Markdown source files compressed with `bzip2 -9`), `runs.bz2` (~6 MiB variable-length structured runs compressed with `bzip2 -9`), and `multistream.bz2` (mixed levels `BZh1`..`BZh9` including an empty stream).
5. Adversarial streams: `false_magic.bz2` (planted 48-bit `BLOCK_MAGIC` inside valid Huffman payloads) and `early_eob.bz2` (valid block with 2,000 declared selectors and early EOB at group 5).

## 5. Frozen Decision Rules (Pre-Data)

1. **Exactness Gate (Mandatory):** 0 byte mismatches across all valid and adversarial corpora at `W in {1, 2, 3, 4}`, and 100% exact `Error { kind, block, bit }` parity across the malformed-input suite. Any mismatch is **FAIL/VOID**.
2. **Discovery Economy Gate (Deterministic, noise-free):**
   - `PASS` if `D_JS_Cal` inspects `<= 5.0%` of compressed bytes on `wikidata.bz2` (`>= 20×` fewer bytes than `D_F4`), misses `0` true blocks, and scans `<= 1.05×` `D_F4` bytes on every guard/adversarial corpus (verifying the scan-budget guard).
   - Also report net marginal discovery CPU = `T(D_JS_Cal) - T(header_parse_saved)` vs `T(D_F4)`.
3. **Architecture & Starvation Gate (VM Diagnostic):**
   - **Deterministic handover & starvation:** `JS_Pull` transfers `<= 5%` of `BZ`'s cross-thread symbol handover bytes (`BlockCert` vs `Vec<u16>`) and cuts scanner-induced `JobRecv` worker wait by `>= 90%` at `W = 4` and `W = 8` on `wikidata`.
   - **Paid CPU & RSS (`n >= 7` paired rotated rounds, per-thread `/proc/thread-self/schedstat` `exec_ns` + `delay_ns`, `VmHWM`, `minflt`):**
     - `GO-CANDIDATE` (for future i9 qualification, not an i9 claim) if `JS_Pull` paired process CPU `exec` ratio `<= 0.95` vs `BZ` at `W in {2, 3, 4}` on `wikidata` with `JS_Stream` peak RSS strictly below both `BZ` and `PL` on `wikidata_x4`, and no guard CPU regression `> 1.05`.
     - `MIXED / DIAGNOSTIC` if discovery/handover/starvation gates pass while VM CPU or RSS misses a bar (quantifying exact attribution and naming the remaining bottleneck).
     - `STOP` if `JS_Pull` fails exactness, fails discovery economy, or increases paid CPU above `BZ` without RSS or starvation benefit.
4. **Budget:** At most 3 active hours; local VM compute only; zero workstation spend.
