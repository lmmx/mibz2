# Protocol: Caller-Participative Zero-Extra-Thread Streaming Reader (`CP`)

- **Investigation:** `decoder-composition--caller-participative-streaming-reader`
- **Base commit:** `cfcee379725c8af1d0a185522785f54496b1ec8e` (`origin/master`)
- **Mechanisms:** `caller-participative-zero-extra-thread-reader`, `stage-yielding-caller-work-helping`
- **Safety:** `#![forbid(unsafe_code)]` across all new probe/reader code; zero edits to repository `src/`.
- **Budget:** `<= 2.0` active hours; local 2-vCPU VM only; zero workstation queue spend.

## 1. Question

The physical i9 sentinel experiment (`2026-12-12-1607-physical-issue.md`, PR #3097) showed that absorbing-sentinel touring saved `142.00 worker-ms` of decode CPU yet only `1.27 ms` of wall time with live scanning (vs `14.97 ms` with supplied symbols), because `BzReader`'s single serial scanner (`151.37 ms` CPU) left workers starving in `JobRecv` (`171–228 worker-ms` empty queue) while both `mibz2-read` (`91.6%` idle) and the calling thread (`122.34 ms` waiting in service) did almost no decode work. Meanwhile, `pool-vs-reader-regime` (#3070) and `flat-spelling-tour-factorial` (#3072) showed that:

1. `BzReader(W)` spawns `W + 3` threads (`caller` + `mibz2-read` + `mibz2-scan` + `W` workers), causing `+30%..+66%` kernel CPU (`ru_stime`), `2.0x–4.4x` `minflt`, `+21–27 MiB` baseline RSS, and severe scanner runqueue preemption (`scanner_delay` `183 -> 1,200 ms`).
2. `pooled.rs(T)` removes the serial scanner and cross-core `syms` transfer, but requires the entire compressed input as `&[u8]`, pays an upfront whole-file `block_magics` scan barrier before decoding block 0, buffers `4 * (T - 1)` full block outputs, falls back by re-decoding the whole slice from byte 0, and leaves the calling thread idle on `Condvar::wait` (`T - 1` compute threads on `T` OS threads — wasting `50%` of compute cores at `T = 2`, `33%` at `T = 3`, `12.5%` at `T = 8`, `10%` at `T = 10`).

**Bounded research question:**
Can a **caller-participative zero-extra-thread streaming `impl Read` architecture** — running **exactly `T` total OS threads** (`1` active compute+refill+verify+deliver caller + `T - 1` background workers; zero feeder thread, zero scanner thread, zero cross-core `syms` channel; recycled `Arc<Chunk>` input ring with incremental `#![forbid(unsafe_code)]` `F4` discovery and non-rewinding in-ring exact serial fallback) — eliminate BOTH `BzReader`'s serial-scanner starvation wall / `W+3` over-subscription tax AND `pooled.rs`'s idle-caller core loss / whole-file slice requirement, unlocking full `Flat+Tour` wall transfer without an oracle while preserving exact bytes and malformed-input parity?

And within this architecture, how do **four caller-participation policies** trade off throughput, total CPU, RSS, and inter-block delivery latency:
- `CP-Idle(T, win)`: idle caller control inside the streaming ring (`T - 1` compute threads).
- `CP-BaseOnly(T, win)`: caller decodes unclaimed head-of-line `base` locally, else waits.
- `CP-FullHelp(T, win)`: greedy caller work-helping (`base` if unclaimed, else steals any unclaimed `j` in `[base + 1, base + win)` to completion -> `T` full compute cores).
- `CP-StagedHelp(T, win)`: interruptible stage-yielding caller work-helping (caller runs Stage 1 Huffman scan on stolen `j > base`, checks `results[base]` readiness; if ready, yields pre-scanned `Symbols` into a 1-slot priority handoff and immediately delivers `base`; else finishes Stage 2 on the same core with L2-hot `syms`).

## 2. Exact Semantics & Invariants (Frozen Before Measurements)

1. **Streaming `impl Read` contract:** accepts any non-seekable `R: Read` (tested with `&[u8]`, chunked/1-byte/7-byte/seam-aligned `SlowReader`). Reads `CHUNK_BYTES = 4 MiB` chunks into a bounded ring, releasing each `Arc<Chunk>` as soon as the verified bit-chain advances past it. Peak live compressed input buffer stays bounded (`<= 2` chunks normally; grows only for a single compressed block exceeding `4 MiB`, capped at `MAX_ITEM = 64 MiB` matching `Scanner`).
2. **Exact boundary discovery & reconciliation:** uses `#![forbid(unsafe_code)]` stride-4 aligned `u16` `F4` (`chunks_exact(32)`) per chunk (zero upfront whole-file scan barrier). Workers decode candidates inside `[base, base + win)` with speculative level inferred from preceding `BZh[1-9]` headers. Any candidate whose `read_item_with_scratch` overruns the current chunk returns `Outcome::Overran` without error.
3. **In-ring non-rewinding exact serial fallback:** whenever the caller's exact bit-chain hits a seam-straddling block (`Overran`), an uncovered `expected_bit`, a `spec_level != active_level` mismatch, or any malformed/corrupt/error condition, the caller stitches only the live tail from `expected_bit / 8` onward inside the ring (reading more from `R` if needed, never rewinding or re-delivering earlier blocks) and executes exact `block::read_item_with_scratch` + `decode_owned` + `END_MAGIC` / combined-CRC checks.
4. **Malformed-input & prefix parity:** every valid block before an error is delivered in exact order; every error matches `BzReader` (`Scanner`) on `ErrorKind` and prefix byte count.
5. **Memory & safety:** `#![forbid(unsafe_code)]` for `cp_reader.rs` and the overlay driver; zero root `src/` edits; recycled output buffers capped at `win` (`2 * T` or `4 * T`).

## 3. Experimental Matrix (Frozen Before Measurements)

- **Kernels (identical to `#3070`):**
  - `S`: unmodified stock `mibz2` (`OpenCells` + `lanes::walk`).
  - `FT`: `Flat` spelling + absorbing-sentinel `Tour` overlay (`flat_arena.rs` + `sentinel.rs` from `#3070`).
- **Architectures compared in paired alternating rounds (fresh subprocess per timed trial via `os.wait4`, `n = 7` rounds on `wikidata ×4` primary, `n = 5` on guards, plus separate traced diagnostic runs never mixed with timed wall runs):**
  - `BZ(W, 4*W)` and `BZ(W, 2*W)` — shipped `BzReader` at `W in {1, 2, 3, 4, 8}`.
  - `P(T)` — shipped `decode_pooled_into` at `T in {2, 3, 4, 8}` (`T - 1` workers).
  - `CP-Idle(T, win)`, `CP-BaseOnly(T, win)`, `CP-FullHelp(T, win)`, `CP-StagedHelp(T, win)` at `T in {1, 2, 3, 4, 8}` and `win in {2*T, 4*T}`.
- **Corpora:**
  - Primary: pinned `wikidata.bz2` (`×1`: 11.85 MB -> 209.70 MB, 431 blocks, 12 streams, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `×4`: 47.42 MB -> 838.80 MB, 1,724 blocks, 48 streams, fold `2207528678264994632`).
  - Secondary guards: `text` (repo Rust/Markdown compressed with `bzip2 -9`), `random` (incompressible PRNG), `runs` (repetitive runs), `multistream` (mixed levels `BZh1..BZh9` + empty stream).
  - Exactness / adversarial suite: all levels `1..9`, empty stream, 1-byte block, chunk-seam torture (deliberate small chunk sizes splitting `BLOCK_MAGIC` and block payloads across chunk boundaries), planted real-payload false `BLOCK_MAGIC`, and `15` malformed/truncated/bad-CRC/trailing-garbage streams.

## 4. Metrics & Honest Accounting

Every timed run charges discovery (`F4`), chunk I/O refill, seam concatenation/fallback, Huffman scan, MTF, BWT, RLE1, CRC, bit-chain verification, synchronization, buffer allocation/recycling, and full byte-folding consumption (`sink` XOR/add fold over all `838,800,784` bytes):
- Wall time (`ms`), user CPU (`ru_utime`), kernel CPU (`ru_stime`), total CPU (`utime + stime`), peak RSS (`ru_maxrss` KiB / MiB), minor faults (`ru_minflt`), context switches (`nvcsw`, `nivcsw`).
- Diagnostic traced build: per-thread `/proc/thread-self/schedstat` (`exec_ns`, `run_delay_ns`, `pcount`), caller/worker block counts, Stage-1 yield counts, seam fallback counts, false-magic discard counts, discovery time, and inter-block delivery gap distribution (`p50`, `p95`, `p99`, `max` µs).
- **Host scope:** All measured numbers come from the 2-vCPU x86-64 Xeon VM (`AVX2/BMI2`). Any 10-core i9-10900K implications are reported strictly as derived work-conservation / memory-footprint projections, never as physical i9 measurements. No i9 queue run is submitted.

## 5. Frozen Decision Rules

1. **Exactness Gate (PASS required before any speed claim):** `0` byte mismatches across all valid corpora and seam/false-magic tests; `0` `ErrorKind` or prefix-byte mismatches across all malformed streams.
2. **Gate A (Eliminating `pooled.rs`'s idle-caller loss & whole-file barrier):** At matched OS thread budget `T = 2` (2-vCPU VM), `CP-FullHelp(2)` and `CP-StagedHelp(2)` achieve `<= 0.72x` wall time vs `P(2)` and `CP-Idle(2)` (confirming recovery of the idle caller core) while keeping paid total CPU `<= 1.05x` `P(2)` (charging streaming chunk ring + incremental `F4` + seam fallback).
3. **Gate B (Eliminating `BzReader`'s `W+3` preemption/RSS/minflt tax & unlocking `FT` transfer):** Across `T in {2, 3, 4, 8}`, `CP-FullHelp` / `CP-StagedHelp` (`win = 2*T`) beat `BzReader` on peak RSS (`<= 1.00x` `BZ(slots=4*W)`), kernel CPU (`ru_stime`), `minflt`, and thread preemption (`run_delay_ns`), AND preserve full `FT/S` wall transfer (`FT/S` wall within `<= 2%` of `FT/S` CPU even at `T = 8`, without `BzReader`'s serial-scanner saturation).
4. **Gate C (`CP-StagedHelp` vs `CP-FullHelp` trade-off):** Evaluate whether stage-yielding reduces caller inter-block delivery `p99`/`max` latency vs `CP-FullHelp` while keeping total wall/CPU within `<= 1.02x` `CP-FullHelp`; if `CP-StagedHelp` regresses wall/CPU `> 2%` or fails to reduce tail delivery latency, record that honestly as a scoped negative finding for stage-yielding while preserving `CP-FullHelp`'s verdict.
