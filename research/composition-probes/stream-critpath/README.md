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

## Memory bounds

Every buffer the reader holds is bounded by a constant, a constant per worker, or one block's output. None grows with the input's length. `C` is the worker count with the caller (10 on the i9) and a block's output is at most 46 MiB (ordinary blocks: about 900 KB).

| held | bound | from |
|---|---|---|
| decoded blocks not yet read | 12 MiB, or `C + 2` blocks if they are larger, plus one block in flight on each thread | `READY_BYTE_CAP`, `floor`, `can_claim_locked` |
| spare output buffers | 16 MiB in all, `C + 2` buffers, none over 4 MiB | `free_out_bytes_cap`, `free_out_cap`, `MAX_POOLED_CAP` |
| compressed segments not yet passed | no voluntary pull at 16 MiB or more; a segment is at most 64 MiB, reached only by a block that long | `HELD_HARD_CAP`, `MAX_SEGMENT` |
| spare segments | 6, none over 5 MiB | `MAX_FREE_IN`, `recycle_seg_locked` |
| `queues` and `syms` on the shelves | `C` of each, 1.36 MiB and at most 2 MiB apiece | `Shelf` |
| candidates | 65,536 a segment | `MAX_SEGMENT_CANDIDATES` |
| per-thread decode state | one `WorkerDec` a thread | `worker_loop`, `caller_dec` |

The published reader has the same first and last rows. The i9 verdict checks the sum: see *The i9 verdict*.

## Waiting for input

The reader asks its source for 512 KiB before it returns its first byte, and for 1 to 4 MiB at a time after that, unless the input ends. 0.5.42 asks for 128 KiB, then for 64 KiB to 1 MiB. Throughput from a file is unaffected. A source that trickles, such as a slow network connection, is read in larger steps, so each block is returned later than before.

## The i9 verdict

`i9/score.py` states the rule in full and `bench/cooperative/bench-stream-critpath-i9.json` registers it. Three things changed on 1 January 2027, before any i9 sample and before the recipe was queued. The forecast did not change.

1. **Peak RSS decides.** The first scorer printed peak RSS and never used it: its comment called growth above 1.10x a LOSS, and the code had no such test. It now applies `PERFORMANCE-POLICY.md` section 2 rule 4 at every file and both thread counts, with the release preflight's constants. On StreamPool v2's archived i9 samples (evidence `9312b0cc325d`) the memory rule alone returns LOSS: 1.25x on Wikidata, 1.39x on x4 and 1.11x on `text`, against a 3.1% gain.
2. **The generated `pattern` file is timed.** The checked-in `pattern.bz2` is 4.9 MB and six blocks. `pattern-gen.bz2` is the 39.2 MB file of `ab gen DIR 8`, 44 blocks, on which the VM comparison in `RESULTS.md` read 1.097x [0.930, 1.293] and peak RSS 1.26x; a second VM read 0.86x to 0.89x and about 1.3x (section 6). It is judged as the other secondary files are.
3. **Missing samples are refused.** The first scorer skipped a file with an absent arm and skipped `text`'s last byte if it was not recorded, so it could PASS on part of the grid. It now requires the whole registered grid, the registered output hashes and every field it judges.
4. **Two threads are judged on every file.** Only `pattern` was. Any other secondary file more than 3% slower beyond noise at 2 threads is now a LOSS, and a Wikidata file slower beyond noise there is a STOP that names the cell, because policy rule 2 leaves that loss to the owner. Two threads stays on 0.5.42's reader, so neither is expected.

The candidate is `3eaa17ed1`, which is `2f93974fd` with rustfmt applied (`60924a9ac`) and three attributes that stop unused-item warnings where the x86-64 front end is not compiled. `RESULTS.md` section 6 records the check that all three build the same x86-64 code.

## Files in This Probe

- `FORECAST.md` — Critical-path analysis, algorithm comparison, and frozen forecast committed (`03c2cb050`) prior to any `src/` edits.
- `probe_source.rs` — Per-block structure & single-core decode timing probe across real corpora.
- `wikidata_blocks.tsv` — Exact per-block census of all 431 blocks in `wikidata.bz2`.
- `run_paired_ab.py` — Reproducible matched-layout (`D` + `JCC32`) interleaved paired A/B runner with exact hash parity check.
- `RESULTS.md` — Measured matched-layout `D` + `J` paired A/B results, machine-code parity check, forecast reconciliation, and proportionality assessment.
- `vm-2/` — every sample of the 16-round repeat in `RESULTS.md` section 6, at 4 and 2 threads.
- `differential/` — the differential test against 0.5.42's reader, with each seed's output in `logs/`.
- `i9/` — the registered i9 comparison: `arms.py` builds the four pinned binaries, `child.sh` runs an arm, `score.py` is the frozen verdict, `validate.py` tests it, and `pattern-gen.bz2` is the generated input.
