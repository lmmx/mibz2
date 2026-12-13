# Pre-Data Protocol: Starvation-Triggered Opportunistic Speculative Entropy Helping (`IdleHelp`)

**Investigation:** `decoder-composition--idle-worker-speculative-entropy-helping`  
**Mechanisms:** `starvation-triggered-speculative-entropy-help`, `two-stage-self-certified-end-bit-publication`  
**Base pin:** `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e` (`origin/master`)  
**Host (VM diagnostic):** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2), Linux x86-64, Rust `1.100.0` (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, `#![forbid(unsafe_code)]` for all new probe code, zero edits to repository `src/`).  
**Diagnostic scope notice:** All timings in this investigation are 2-vCPU VM diagnostics (paired steal-immune process CPU, per-thread nanosecond `/proc/thread-self/schedstat`, event-ledger `JobRecv` starvation attribution, memory/RSS, and cross-thread traffic counters). They establish mechanism, exactness, memory discipline, and VM efficiency, and do not substitute for a registered i9-10900K C6 adoption run.

---

## 1. Research Question

The physical sentinel experiment (PR #3097, `2026-12-12-1607-physical-issue.md`) proved that on 8 workers (`BzReader`), absorbing-sentinel touring (`Tour`) saves 142 worker-ms of decode CPU and 14.97 ms wall when symbols are supplied, but only **1.27 ms wall** with live scanning because the single serial scanner (`151.37 ms` CPU) leaves workers idle in `JobRecv` for `171–228 worker-ms`. Meanwhile, `pooled-division-equal-cores-i9` (`src/pooled.rs`) eliminated the serial scanner via a whole-file blocking `block_magics` pre-pass and an uncapped 9-worker pool, but received **STOP** at 10T on the i9 (`1.138×` wall, `1.50×` RSS, `1.29×` CPU) due to L3 thrashing, `Vec<u16>` + uncapped window RSS growth, and whole-file pre-pass / fallback constraints.

**Question:** Can **starvation-triggered opportunistic speculative entropy helping** inside `BzReader`'s streaming architecture—where idle workers (instead of sleeping on an empty `Jobs` queue) perform incremental `BLOCK_MAGIC`-only discovery, cheap 15 ns header pre-filtering, and **two-stage self-certified early `end_bit` publication** (publishing a 24-byte `EntropyDone` certificate after verifying `read48(end_bit) ∈ {BLOCK_MAGIC, END_MAGIC}`, then immediately executing MTF + BWT + RLE1 + CRC in-core on L1/L2-warm local symbols with zero cross-core `Vec<u16>` handover)—eliminate `BzReader`'s serial-scanner saturation and `JobRecv` starvation across `{Stock C, Tour T, Flat+Tour FT}` while preserving:
1. streaming `impl Read` compatibility (bounded `4 MiB` chunk ring, zero whole-file buffering),
2. bounded `READY_BYTES` + `slots` RSS (no `pooled.rs` window explosion),
3. exact trimmed worker count (`0` extra scanner threads), and
4. 100% byte-exact output and exact per-block malformed-input error parity **without** whole-file fallback re-decoding?

---

## 2. Experimental Arms & Factor Design

All arms compile into isolated scratch directories under `target/idle-help/` with zero edits to repository `src/` and `#![forbid(unsafe_code)]` on all new modules (`idle_help.rs`, `sentinel.rs`, `flat_arena.rs`, `thread_stats.rs`).

### Architecture Axis (5 architectures)
1. **`BZ` (Control 1 — Shipped `BzReader`):** Unmodified streaming `BzReader::parallel_workers` (`1` feeder + `1` serial scanner + `W` workers + `1` ordered reader; `SLOTS_PER_THREAD` / configurable `slots`, `READY_BYTES = 12 MiB`).
2. **`P` (Control 2 — Archived `pooled.rs`):** Unmodified `decode_pooled_with` (whole-file blocking stride-4 `block_magics` pre-pass + `W` workers decoding `Scan + BWT` + calling thread chain + whole-file fallback).
3. **`H1` (`IdleHelp-Scan` — Speculative Entropy-Only Help):** `BzReader` streaming architecture (`0` extra threads) + starvation-triggered idle-worker incremental `BLOCK_MAGIC`-only discovery (`256 KiB` batches) + header pre-filter + `EntropyDone` self-certification (`read48(end_bit) ∈ {BLOCK_MAGIC, END_MAGIC}`), returning `Symbols` to the authoritative scanner to isolate **scanner offloading alone** (keeping `Vec<u16>` handover).
4. **`H2` (`IdleHelp-TwoStage` — Zero-Handover 24B Early-End-Bit Certificate):** Same starvation-triggered discovery & pre-filter as `H1`, but upon self-certification the idle worker publishes only a **24-byte `EntropyDone` certificate** (`bit, end_bit, level, crc`) so the chain validator advances immediately (`~20 ns`), while the **same worker** immediately executes MTF + BWT + RLE1 + CRC in-core on its L1/L2-warm local `syms` (zero cross-core `Vec<u16>` transfer) and delivers directly into the ordered `Ready` slot. Evaluated in two modes:
   - **`H2s` (`H2-Slice`):** zero-copy `&[u8]` streaming window (matches `P`'s input contract).
   - **`H2r` (`H2-Read`):** true `impl Read` chunked `4 MiB` `Arc<Vec<u8>>` feeder ring (`INPUT_QUEUE = 2`, zero chunk-copy for speculative workers; cross-chunk boundary blocks fall seamlessly to the authoritative serial `Scanner`).
5. **`H2e` (`H2-Eager` — Proactive Low-Water Trigger):** Same as `H2r` (`impl Read`) but allows a worker to take a speculative block whenever `jobs.len() <= 1` (proactively avoiding `Vec<u16>` handover and preventing queue emptiness before starvation begins), capped strictly by `READY_BYTES` and lookahead horizon `H`.

### Kernel Axis (3 BWT kernels, reusing exact PR #3070 overlays)
- **`C`:** Stock `OpenCells` (with `lanes::walk`).
- **`T`:** Absorbing-sentinel `Tour` (96 anchors × 8 lanes).
- **`FT`:** Immediate `Flat` spelling + `Tour`.

### Concurrency & Window Regimes
- Primary concurrency grid: `W ∈ {1, 2, 3, 8}` workers (`slots = 4*W` default, plus `slots = 2*W` memory check at `W = 8`).
- Every run explicitly charges and reports:
  - Total process CPU (`ru_utime + ru_stime` in ms) and timed-pass ticks,
  - Wall clock (ms),
  - Peak RSS (`ru_maxrss` KiB) and minor page faults (`ru_minflt`),
  - Per-thread nanosecond `schedstat` (`main_run`, `feed_run`, `scan_run`, `scan_wait`, `work_run`, `work_wait`, `nvcsw`),
  - Explicit `IdleHelp` accounting:
    - `magic_discover_us` (total CPU µs spent in `BLOCK_MAGIC` discovery),
    - `magic_hits`, `prefilter_rejected`, `endcert_rejected`, `false_bwt_wasted`, `level_mismatch_evicted`,
    - `blocks_serial_scanned` vs `blocks_spec_helped` (speculative offload share `%`),
    - `syms_handover_mb` (actual `Vec<u16>` bytes transferred across threads),
    - `job_recv_empty_worker_ms` (summed worker-ms waiting on an empty queue while chain validator is active, matching PR #3097's metric),
    - Effective serial chain ceiling `T_chain` and implied worker crossover `W* = T_work / T_chain`.

---

## 3. Corpora & Exactness / Adversarial Contract (Mandatory Pre-Timing Gate)

1. **Primary Corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `11,854,933 B`, `431` blocks, `209,700,196` raw bytes). Timed workload: `×4` concatenated resident (`47,419,732 B` compressed, `838,800,784 B` decoded, `1,724` blocks, ordered little-endian `u64` fold `2207528678264994632`).
2. **Guard & Synthetic Corpora (Exactness + Overhead Verification):**
   - Mixed-level concatenated multi-stream (`BZh1` + `BZh9` + `BZh5` + `BZh9`, testing level-guess mismatch eviction and exact recovery),
   - Small/edge streams: empty (error), 1-byte, single-run, periodic, high-entropy random (`3 MiB`), `alpha == 258` all-bytes-used block,
   - **Adversarial False-Magic Stream:** valid multi-block `.bz2` with crafted false `BLOCK_MAGIC` (`0x3141_5926_5359`) and `END_MAGIC` (`0x1772_4538_5090`) injected at all 8 bit offsets `0..8` inside compressed payloads, plus a crafted false `BLOCK_MAGIC` carrying a plausible header (`orig_ptr`, `in_use16`, `n_groups`, `n_sel`) to stress Stage-1 `end_bit` rejection (`false_bwt_wasted == 0`).
   - **Malformed-Input Parity Suite (12+ failure modes):** empty input, non-bzip2 magic, bad level (`BZh0`), truncated stream header, truncated mid-block (at 9 byte offsets including across chunk boundaries), corrupted payload byte, corrupted stored block CRC (`BadBlockCrc` — verifies exact prefix bytes delivered before error!), corrupted stream combined CRC (`StreamCrc`), bad selector, randomised bit set, bad `orig_ptr`, trailing garbage after valid stream. Every arm (`H1`, `H2s`, `H2r`, `H2e`) must match `BzReader`'s exact `ErrorKind` **and exact prefix bytes delivered before error**, with **zero whole-file fallback**.

---

## 4. Frozen Pre-Data Decision Rules

Timing proceeds **only** after 100% pass on the exactness, adversarial false-magic, and malformed-input gates. All timed comparisons use balanced paired rounds (rotated arm order within each round; `n = 5` rounds for the main regime/kernel grid, `n = 3` rounds for traced `schedstat` + `slots` sweeps).

1. **D1 (Serial-Scanner Ceiling Elimination):** At `W = 8` on Wikidata `×4` under `FT`, `H2r`/`H2e` must offload **>= 70%** of blocks off the serial chain validator, cutting serial chain-validator CPU (`scan_run`) by **>= 65%** vs `BZ` (raising implied crossover $W^* = T_{\text{work}}/T_{\text{chain}}$ from `~6.7` to **`>= 20`**) and cutting empty-queue `JobRecv` worker starvation by **>= 60%**, with total discovery + reconciliation + false-magic waste **`<= 2.0%`** of total process CPU.
2. **D2 (Zero-Handover Causal Payoff — `H2` vs `H1` and `BZ`):** On paired steal-immune process CPU (`ru_utime + ru_stime`) across `W ∈ {2, 3, 8}` on `{C, T, FT}`, **`H2e`/`H2r` must beat `BZ` cleanly** (`<= 0.96×` total process CPU on `FT`, `5/5` paired rounds, with `syms_handover_mb` reduced by `>= 60%`) and beat `H1` (proving zero-handover 24B certificate publication outperforms returning `Vec<u16>` symbols to the scanner).
3. **D3 (Bounded Memory vs `BZ` and `P`):** At `W = 8` under `FT` (`slots = 2*W`), `H2r`/`H2e` peak RSS must stay **`<= 1.05×` of `BZ` default (`slots = 4*W`)** and strictly below `P` (`pooled.rs` at `W = 8`), with **0** leaked speculative buffers across both normal and adversarial false-magic streams.
4. **D4 (`Flat+Tour` Unlocking):** `H2` must preserve the full `FT/C` CPU advantage (`<= 0.91×` total CPU vs `BZ-C`) while eliminating the scanner-induced downward shift of $W^*$, yielding a strictly positive net architectural case for a future C6 i9-10900K evaluation (or a clear scoped STOP naming the exact mechanism that failed).

**Budget:** Local VM compute only (<= 90 minutes active compute, zero workstation queue spend, zero root `src/` changes).
