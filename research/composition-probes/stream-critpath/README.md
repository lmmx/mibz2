# Chunk-Indexed Composed Streaming Decoder (`stream-critpath`)

**Goal:** Substantially accelerate the ordinary public `BzReader::parallel` (`std::io::Read`) streaming reader from published `mibz2 0.5.42` (`5.36 GB/s` / `39.10 ms` on Wikidata x1 at 10 threads on i9-10900K) toward `8 GB/s`, while preserving exact bytes, exact `Error { kind, block, bit }` parity, bounded memory, ordinary `Read`/`BufRead` semantics, C4 fresh-output performance (`src/placed/contiguous.rs` untouched), and zero net new `unsafe`.

## Why Previous Attempts Failed (`#4218`, `#4229`, `#4219`)

1. **Shipped `v0.5.42` `StreamDecoder`:** A single serial `mibz2-scan` thread is busy for `135.56 / 137.89 ms` (**98.3% of wall**) on Wikidata x4 decoding Huffman symbols serially (`33.26 ms/x1`), and then workers re-read all 25 MB of `SymBuf` in `runs::ranks::try_front` (`43.40 ms/x1`) — `76.66 ms/x1` total front-end CPU and only `6.04x` occupancy on 10 cores (`39.10 ms` / `5.36 GB/s`).
2. **StreamPool v1 (`#4218`, LOSS):** Hit `5.93 GB/s` on x1, regressed `pattern` (+8.7%) and `text` last-byte (+1.51 ms), and had an EOS repair bug (`rep=11/47`).
3. **StreamPool v2 (`#4229`, LOSS):** Collapsed worker occupancy to `6.45x`/`6.52x` (`5.52 GB/s` x1) because `READY_BYTE_CAP = 4 MiB` with `floor = 1` starved 9 workers behind an in-flight head block, and bloated peak RSS to `44.4–58.8 MiB` (`1.21–1.39x`) because `ROOM = 1.36 MiB` queue buffers were retained inside `Done.bytes` and `free_out`.
4. **Decoder-footprint experiment (`#4219`):** Showed that removing the caller copy (`fill_buf`) alone does not cure the serial Huffman + double-pass front-end bottleneck, and that retiring `queues` promptly matters for peak RSS.

## Mechanism Implemented Here (`src/stream_composed.rs`)

Instead of reviving StreamPool v1/v2, this branch eliminates the serial Huffman dependency and cross-core double pass through four interlocking mechanisms:

1. **Self-feeding progressive chunk index (zero dedicated scanner or feeder thread):**
   - The first `FIRST_CHUNK = 512 KiB` is read synchronously on the first `read()` / `fill_buf()`. Single-block files (`onebyte`, `runs`) decode synchronously on the calling thread with **0 background threads**.
   - Multi-block streams spawn `min(threads, phys) - 1` workers (`min(threads, phys)` total compute threads including the caller; zero SMT oversubscription).
   - Whenever unclaimed candidates drop below watermark, one worker atomically pulls the next chunk (`1 MiB` steady-state, scaling adaptively up to `4 MiB` on incompressible `records`/`random` streams), runs AVX2 stride-2 `find_blocks` inline (`~0.14 ms/MiB`, 0 false positives across 947 real blocks), carries only the seam tail from the last candidate, and publishes an `Arc<Segment>` + candidate spans in one lock.
2. **Single-pass composed front-end (`joined::Front::read_lazy`) with bounded LIFO `Shelf` + early `queues` release (`OpenCells::invert_ranks_release`):**
   - `Front::read_lazy` (`src/joined/front.rs`) defers borrowing `queues` (`1.36 MiB`) and reserving `ranks.strips` until after `head::read` + `perhaps()` accept, so non-Open blocks (`text`) skip `queues`/`strips` completely while still gaining the faster Huffman `Lane` (`-27%` Huffman time).
   - Workers return `syms` to the LIFO `Shelf` immediately before rank construction, and `OpenCells::invert_ranks_release` (`src/open.rs`) releases `queues` back to the LIFO `Shelf` immediately after `construct_ranks` — before borrowing the exact-size `~900 KiB` output buffer or running chase/spell.
   - Output buffers use exact-size `n + n/16 + 64` capacity with `reserve_exact` (never `1.36 MiB` `ROOM` and never exponential `Vec::reserve` doubling).
3. **Starvation-free bounded scheduling + single-pass sysfs discovery:**
   - `READY_BYTE_CAP = 12 MiB` with `floor = total_cores + 2` (matching shipped `StreamDecoder` so workers never starve behind an in-flight head block), `HELD_CAP = 6 MiB` (`HELD_HARD_CAP = 16 MiB` when `unclaimed < workers + 1`), and tiny-block non-blocking `Read::read` coalescing (`< 64 KiB`, eliminating 197 tiny flush-block round-trips on Wikidata while preserving progressive streaming).
   - `MachineCache` (`src/parallel.rs`) deduplicates per-CPU sysfs discovery into a single pass.
   - Admission (`composed_workers`) uses strictly general properties (`threads >= 4`, `phys >= 4`, AVX2+PCLMULQDQ, `Quota::Unlimited`, no forced plan, no instrumentation features; zero CPU identity).
4. **Exact ordered chain verification & exact error parity:**
   - The calling thread walks the exact bzip2 stream/block/CRC chain, handling concatenated `END_MAGIC` + `BZh[1-9]` boundaries directly with zero repairs on valid streams.
   - Any false-positive magic, level mismatch, dense-magic overflow (`> 65,536` candidates/segment), truncated, or malformed block falls back cleanly to shipped `block::read_item_compact_with_scratch` + `decode_owned` over the immutable `Arc<Segment>` window, preserving byte-exact output, valid prefix delivery before errors, and identical `Error { kind, block, bit }`.

## Safety & Invariants

- **`src/stream_composed.rs`:** `#![forbid(unsafe_code)]`.
- **Net new `unsafe` across `src/`:** `0` (`src/joined/front.rs` only indents the pre-existing B5-reviewed `self.dense.beside(...)` call inside `read_with`; `src/open.rs::run_ranks_release` and `invert_ranks_release` are 100% safe Rust).
- **C4 fresh whole-output (`src/placed/contiguous.rs`):** `0` lines changed.
- **CPU identity:** `tests/cpu_identity.rs` passes 4/4.

## Files in This Probe

- `FORECAST.md` — Critical-path analysis, algorithm comparison, and frozen forecast committed (`03c2cb050`) prior to any `src/` edits.
- `probe_source.rs` — Per-block structure & single-core decode timing probe across real corpora.
- `wikidata_blocks.tsv` — Exact per-block census of all 431 blocks in `wikidata.bz2`.
- `run_paired_ab.py` — Reproducible matched-layout (`D` + `JCC32`) interleaved paired A/B runner with exact hash parity check.
- `RESULTS.md` — Measured matched-layout `D` + `J` paired A/B results, machine-code parity check, forecast reconciliation, and proportionality assessment.
