# Protocol: Public `BzReader` Responsibility Re-Organisation (`reader-responsibility-reorg`)

- **Claim:** `decoder-composition--reader-responsibility-reorg`
- **Mechanisms:** `feederless-readerrunt-symu8-pipeline`, `caller-integrated-scanner-reader-reorg`
- **Base pin:** `origin/master` `cfcee379725c8af1d0a185522785f54496b1ec8e`
- **Draws on:**
  - `docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (PR #3097)
  - `research/composition-probes/pool-vs-reader-regime` (PR #3070)
  - `research/composition-probes/flat-spelling-tour-factorial` (PR #3072)
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe and overlay; zero edits to repository `src/`.
- **Budget:** <= 2 hours local VM execution; zero workstation i9 queue spend.

## 1. Research Question & Hypotheses

PR #3097 (`1607-physical-issue.md`) and PRs #3070/#3072 (`pool-vs-reader-regime`, `flat-spelling-tour-factorial`) separated two distinct costs inside public streaming `BzReader`:
1. **Irreducible serial-scanner compute floor (`H1`):** one serial scanner spends `~151 ms` on i9 (`~315–336 ms` on VM) on Wikidata x4, saturating above `W* ≈ 6.4–7.3` workers.
2. **Pipeline organisation & responsibility overhead (`H2`/`H3` + PR #3097 pending transfer):** `BzReader` spawns `W + 3` threads (including a `91.6%`-idle `mibz2-read` feeder thread and `2 × 4 MiB` channel buffers), wakes workers through `Jobs` mutex+condvars for all `792 / 1,724` (`45.9%`) tiny `~3 µs` runt blocks, widens every block's `u8` Huffman chunk into a `1.80 MiB`-reserved `Vec<u16>` (`MAX_SYMS = 900,100`) on the hot serial scanner, executes `6` mutex acquisitions per block, and leaves the calling thread sleeping for `~122 ms` in `Ready` wait — producing `+30%..+66%` more kernel CPU (`ru_stime`), `2.0x–4.4x` more minor page faults (`minflt`), `+21–27 MiB` higher baseline RSS, `2.6x–2.8x` scanner runqueue preemption under contention, and `+33.99 worker-ms` of pending-issue transfer delay.

**Question:** Without any magic-finder pre-pass, speculation, or whole-file buffering (preserving exact streaming `impl Read` semantics on all levels `1..=9` and malformed inputs), how much of `BzReader`'s CPU, kernel CPU, page faults, scanner preemption, worker starvation, pending transfer, and peak RSS can be eliminated purely by re-organising feeder, scanner, worker, and ordered-reader responsibilities — and how does that compose with both Stock `OpenCells` (`C`) and `Flat+Tour` (`FT`)?

### Pre-Data Hypotheses
- **H_A (`REORG_LEAN`: `DirectSource` + `ReaderRunt` + `CompactSymU8` + piggybacked locks + `slots=2*W`, `W+2` threads):** Eliminating the `mibz2-read` thread/channel, offloading verified tiny runts (`syms <= 1024 && rle2_rows <= 4096`) to the ordered reader (zero worker wakeups, zero scanner BWT cost, immune to 900k-row run-bombs), and replacing `1.80 MiB`-reserved `Vec<u16>` with exact-sized `SymU8` (`Vec<u8>` + sparse `patch256: Vec<u32>`) + piggybacked lock recycling will materially cut `ru_stime`, `minflt`, peak RSS, `Jobs` wakeups (`-46%`), scanner CPU (eliminating `u8 -> u16` widening on the serial scanner), and scanner runqueue preemption across `W = 1, 2, 3, 8` and both `C` and `FT`.
- **H_B (`REORG_CALLER_HELP`, `W+2` threads):** Allowing the waiting caller thread to steal a queued `Job` (preferring head-of-line `taken`) whenever `Ready[taken]` is absent and `Jobs` is non-empty will accelerate below-knee worker-bound regimes (`W = 1..3`) by turning caller sleep into active BWT compute while staying dormant when `Jobs` is empty (scanner-bound).
- **H_C (`REORG_CALLER_SCAN`, `W+1` threads):** Merging feeder + scanner + ordered reader onto the calling thread (`W+1` total threads, matching `pooled.rs`) will further cut thread oversubscription, `ru_stime`, `minflt`, RSS, and scanner preemption on modest thread counts (`W = 1..3`) and small-core hosts, while cleanly exposing the trade-off at high `W = 8` where caller fold CPU shares the scanner's core.

## 2. Matched Arms (All `#![forbid(unsafe_code)]`, Zero `src/` Edits)

Compiled via private overlay fat-LTO binaries in `target/reader-responsibility-reorg/` (one `expr` binary for Stock `OpenCells` `C`, one `flat` binary for `Flat+Tour` `FT`, plus traced diagnostic builds with `/proc/thread-self/schedstat` and lock/wakeup/runt/helper counters never compiled into timed runs):

| Arm | Threads | Slots | Description |
|---|---:|---:|---|
| `BZ_4W` | `W + 3` | `4*W` | Shipped `BzReader::parallel_workers` control |
| `BZ_2W` | `W + 3` | `2*W` | Shipped `BzReader` with `slots = 2*W` RSS control |
| `POOL` | `W + 1` | `4*W` | Shipped `pooled::decode_pooled_with` whole-slice parallel-discovery reference |
| `REORG_LEAN` | `W + 2` | `2*W` | `DirectSource` (`1 MiB` compacting window, no feeder thread) + `ReaderRunt` (`syms <= 1024 && rows <= 4096` decoded inline by reader) + `CompactSymU8` (exact-sized `Vec<u8>` + `patch256`, zero `u8->u16` widening on scanner) + piggybacked lock/buffer recycling |
| `REORG_HELP` | `W + 2` | `2*W` | `REORG_LEAN` + active caller BWT helping (caller steals `taken` or front of `Jobs` when `Ready[taken]` is absent and `Jobs` is non-empty) |
| `REORG_CSCAN` | `W + 1` | `2*W` | `DirectSource` + `ReaderRunt` + `CompactSymU8` with caller thread driving both serial scanner (burst refill to keep `Jobs` fed) and ordered reader (`W+1` total threads) |

## 3. Corpora & Exactness / Malformed-Input Gate (Mandatory Precondition)

### Primary & Guard Corpora
- **Primary:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 11,854,933 B -> 209,700,196 B, 431 blocks, 12 streams); evaluated at `×4` resident (1,724 blocks, 838,800,784 decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).
- **Guards (`ab gen`, seed 1):** `text.bz2`, `random.bz2`, `runs.bz2`, `records.bz2`.

### Mandatory Exactness & Error-Parity Suite (0 failures required)
1. **Byte-for-byte parity:** Every arm (`BZ_4W`, `BZ_2W`, `POOL`, `REORG_LEAN`, `REORG_HELP`, `REORG_CSCAN`) × `{C, FT}` × `W in {1, 2, 3, 8}` reproduces exact byte count, exact fold hash, and (at `×1` / `×4`) byte-for-byte equality with `mibz2::decode_parallel` on `wikidata` (`×1` and `×4`), `text`, `random`, `runs`, `records`.
2. **Streaming chunked-`Read` torture:** All `REORG_*` arms tested under a hostile `ShortReader` returning `137` bytes per `read()` call (forcing cross-read seams across headers, selectors, lengths, payloads, and `END_MAGIC`).
3. **Run-bomb / `ReaderRunt` safety guard:** A synthetic `<= 256`-symbol `RUNA`/`RUNB`-only block expanding to `>= 200,000` rows MUST NOT be misclassified as a `ReaderRunt` (`runt_offloaded == 0`), staying on the worker path under `READY_BYTES`.
4. **Malformed-input `Error { kind, block, bit }` + pre-error byte prefix parity:** Across empty input, non-bz2 magic, truncated stream at 10 cut offsets (header, block 0, mid-block, mid-trailer, post-runt, post-full), flipped block CRC, flipped stream combined CRC, corrupted Huffman payload, mixed-level multi-stream (`BZh1` + `BZh9` + empty stream), and trailing garbage: every `REORG_*` arm must return the exact same `ErrorKind`, `block`, `bit`, and exact delivered bytes prior to the error as shipped `BzReader`.

## 4. Measurement Protocol & Frozen Decision Rules

- **Host caveat:** All measurements execute on a 2-vCPU Intel Xeon @ 2.30 GHz shared Linux VM. They are VM mechanistic & comparative findings, **never** target-machine i9-10900K throughput claims.
- **Primary steal-immune metrics:** Fresh-subprocess `os.wait4` `ru_utime`, `ru_stime`, total CPU (`ru_utime + ru_stime`), `ru_minflt`, `ru_maxrss`, plus wall time (paired by balanced rotated round, `n = 5` rounds on `wikidata ×4` across `W in {1, 2, 3, 8}` × `{C, FT}`; `n = 3` rounds on guards `text`, `random`, `runs`, `records` at `W = 3`).
- **Diagnostic attribution (`n = 3` rounds on traced builds):** Per-thread `/proc/thread-self/schedstat` (`exec_ns`, `run_delay_ns`, `pcount`, `nvcsw`, `nivcsw`), stage timers (`scan_work`, `scan_wait`, `work_decode`, `work_wait`, `caller_wait`, `caller_help`, `caller_runt`), and exact event counters (`jobs_pushed`, `runts_offloaded`, `caller_helped_jobs`, `sym_alloc_bytes`, `worker_wakeups`).

### Frozen Verdict Rules
- **PASS (Reorganisation lever validated):** Across `wikidata ×4` at `W in {1, 2, 3, 8}` under both `C` and `FT`, at least one `REORG_*` arm achieves:
  1. 100% exactness & malformed-input parity (`0` mismatches),
  2. Strict reduction in kernel CPU (`ru_stime <= 0.85x BZ_4W`), minor page faults (`minflt <= 0.70x BZ_4W`), and peak RSS (`<= 0.90x BZ_4W` at `W = 1..3` and `<= 0.92x BZ_4W` at `W = 8`),
  3. Non-regression or win in total process CPU (`<= 1.00x BZ_4W` median across routes) and documented reduction in `Jobs` wakeups (`-40%+` on Wikidata) and scanner runqueue delay (`run_delay_ns`).
- **SCOPED / MIXED:** Exactness passes and memory/kernel/wakeup reductions hold, while total CPU or wall exposes a specific trade-off (e.g., `REORG_CSCAN` wins below knee `W = 1..3` and loses above knee `W = 8`, or `CompactSymU8` worker-side widening offsets scanner widening savings). Record the exact breakdown and boundary conditions honestly without extrapolating to i9.
- **STOP:** Reorganisation fails to reduce `ru_stime`, `minflt`, RSS, or wakeup/starvation overhead, or introduces a net CPU regression across all `REORG_*` arms.
