# Frozen Experimental Protocol: 2×2 Factorial of Immediate Flat Spelling (`Flat`) and Absorbing-Sentinel Batched Ordering (`Tour`) across Public `BzReader` and Archived `decode_pooled`

**Investigation:** `decoder-composition--flat-spelling-tour-factorial`  
**Mechanism:** `open-flat-spelling-sentinel-tour-factorial`  
**Base pin:** `origin/master` `1f7a547d533ac73fb84e9f828a551867108e0e19`  
**Draws on (provenance only):**
- `0fd17c492740fb1ea2543d244810ddcab31744ec:research/synthesis/widths` (immediate flat spelling, 512 KiB bump tape)
- `8f1419c90f98c65706196ce15c6250258fa03d82:research/synthesis/replication` (absorbing-sentinel tour in archived `pooled`)
- `6c65738016f404c58a8fcaa6a8a9b575f0e73739:research/composition-probes/sentinel-tour-paid` (absorbing-sentinel tour in public `BzReader`)

## Research Question

Two recent Persistent discoveries have shown substantial local savings on `OpenCells`, but were evaluated on different architectures and never separated into a matched factorial:

1. **Immediate flat spelling (`Flat`, `0fd17c49`)** eliminates `Open`'s expression DAG arena, dictionary hash/comparison deduplication, and recursive expansion stack by realizing every binary contact immediately on a 512 KiB flat tape. It was measured only **on top of** `Tour` and only inside the archived `decode_pooled` decoder (`Flat+Tour / Tour = 0.950..0.964`, `-97M` induction instructions). It was never tested **alone** on stock `Open`'s 4-lane `lanes::walk`, nor on public `BzReader`.
2. **Absorbing-sentinel batched ordering (`Tour`, `8f1419c9` / `6c657380`)** replaces the 4-lane 16-anchor `lanes::walk` with an 8-lane 96-anchor fixed-quantum (`32`-step) self-looping sentinel walk. It showed a `~9%` parallel wall win at 3 workers in archived `decode_pooled` (`0.9091`), a `~8.7%` serial win on `OpenCells` (`0.9126`), yet an unresolved `0.9939` wall (`1.0078` CPU) at 3 workers in public `BzReader::parallel_workers(3)` alongside `+10.8%` peak RSS at 8 workers (`2.2 MiB/worker` tape).

This investigation answers three coupled questions in a single matched binary with zero modifications to production `src/`:

1. **Standalone `Flat` value (F1):** Does immediate flat spelling (`F`) beat stock `Open` (`C`, `U`) **without** `Tour` (using stock 4-lane `lanes::walk` / `emit` / `emit_bidirectional`), charging all construction, spelling tape, validation, RLE1/CRC, and delivery, without `Tour`'s RSS bloat?
2. **Matched 2×2 interaction (F2):** Across `{C, F, T, FT}` (plus independent unpatched stock binary `U`), are `Flat` and `Tour` additive (`(FT/C) ≈ (F/C) × (T/C)`), sub-additive, or super-additive across both serial and parallel routes?
3. **Pooled vs `BzReader` discrepancy (F3):** What architectural mechanism separates archived `decode_pooled` from public `BzReader::parallel`? Specifically, discriminate:
   - **H1 (Serial scanner / Amdahl bound):** In `BzReader::parallel`, one scanner thread runs Huffman+MTF+RLE2 serially while `W` workers invert BWT; once the scanner saturates (or approaches saturation), cutting worker CPU moves wall time sub-linearly or not at all, whereas `decode_pooled` parallelizes Huffman+MTF+RLE2 across all workers.
   - **H2 (Retained working-set / allocator / cache / RSS contention):** `Tour`'s `2.2 MiB/worker` 96-vector tape vs `Flat`'s `512 KiB/worker` tape alters minor page faults, peak RSS (`VmHWM`), or L3 contention differently when combined with `BzReader`'s `4*W` inflight channel slots vs `decode_pooled`'s pool window.
   - **H3 (Admission / route / scheduling divergence):** Whether `BzReader` and `decode_pooled` admit identical `OpenCells` blocks (`932/1724` on ×4), or differ in worker wakeups, voluntary/involuntary context switches, or runqueue wait.

## Arms (Same-Binary 2×2 Factorial + Unpatched Control)

All builds compile cleanly with `#![forbid(unsafe_code)]` on every new/modified file, identical Rust toolchain (`rustc 1.99.1`), and release flags (`-C opt-level=3 -C lto=fat -C codegen-units=1`, generic x86-64 with runtime `Kernels::detect()`). All patches are applied to a scratch copy of `src/` under `target/flat-tour/build/`; the repository's `src/` tree is untouched.

| Arm | Binary | `Flat` spelling | `Tour` ordering | Description |
|---|---|---|---|---|
| `U` | `stock` | off | off | Unmodified repository `src/` (control for binary layout/instrumentation bias) |
| `C` | `factorial` | off | off | Same-binary stock control (exact stock `induced_with` + stock `lanes::walk`) |
| `F` | `factorial` | **on** | off | Immediate flat spelling (512 KiB tape) + stock 4-lane `lanes::walk` (`FLAT_LONG=true` on cold `LONG` branch only) |
| `T` | `factorial` | off | **on** | Stock expression-store spelling + 96-anchor 8-lane absorbing-sentinel `Tour` (`FLAT_LONG=false`) |
| `FT` | `factorial` | **on** | **on** | Immediate flat spelling + 96-anchor 8-lane absorbing-sentinel `Tour` (`FLAT_LONG=true`) |

Both `Flat` and `Tour` preserve 100% fallback safety:
- If `Flat`'s 512 KiB tape overflows (`failed == true`), `Kernel::finish_with` returns `None` and `OpenCells` falls back seamlessly to `Segmented`.
- If `Tour` refuses a block (e.g. `m < 96`, `words > stop`, `n < 65536`, secondary cycle, XOR links, overflow), edges are restored verbatim and execution falls back to stock `lanes::walk` / `emit` / `emit_bidirectional` with the matching `FLAT_LONG` const generic.

## Workload & Exactness Contract

- **Primary corpus:** Pinned `wikidata.bz2` (11,854,933 B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), concatenated ×4 in memory (`47,419,732` B compressed, `838,800,784` B decoded, `1,724` blocks, ordered little-endian `u64` fold `2207528678264994632`). Independent single-copy raw reference (`209,700,196` B, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`) produced by Python `bz2.decompress`.
- **Mandatory pre-timing exactness gates (must pass 100% before any timed run):**
  1. Full byte-for-byte parity against `wikidata.raw` across all 5 arms × all 7 routes (`35` full ×4 decodes).
  2. Exact engagement parity: `932` Open admissions per ×4 pass across all routes and arms (`C`, `F`, `T`, `FT`), `0` `Flat` overflows on Wikidata, `932` tours and `106,270,324` visits in `T` and `FT`, `0` in `C` and `F`.
  3. Edge-case & malformed-input parity (`test_edge`): empty streams, 1-byte streams, single-symbol runs, high-entropy random blocks, multi-stream concatenations, block levels 1..9, truncated/corrupt/bad-CRC streams (exact error equivalence across `U`, `C`, `F`, `T`, `FT`), forced `Flat` 512 KiB tape overflow fallback on a synthetic doubling block, forced `LONG` words crossing 4 KiB slab boundaries in `lanes::walk`, and forced `emit_bidirectional` (XOR) and `emit` (single-cursor) paths under `FLAT_LONG = true`.

## Routes & Timed Grid

Seven routes covering serial, public `BzReader::parallel_workers`, and archived `decode_pooled_with`:

| Route | API | Threads | Purpose |
|---|---|---|---|
| `seq` | `Scanner` + `decode_block::<OpenCells>` | 1 (calling thread) | Pure single-thread baseline (no threading/channels) |
| `bz_w1` | `BzReader::parallel_workers(1, 4, k, true)` | 1 scanner + 1 worker | Isolates scanner/worker pipeline split at 1W |
| `bz_w2` | `BzReader::parallel_workers(2, 8, k, true)` | 1 scanner + 2 workers | Matches 2-vCPU VM core count |
| `bz_w3` | `BzReader::parallel_workers(3, 12, k, true)` | 1 scanner + 3 workers | Direct comparison with `1029`'s `W3` and `1013`'s `3W` |
| `pool_w1` | `decode_pooled_with(data, 2, 1, sink)` | 1 worker + main chain | Archived pool 1W baseline |
| `pool_w2` | `decode_pooled_with(data, 3, 2, sink)` | 2 workers + main chain | Archived pool matching 2-vCPU VM |
| `pool_w3` | `decode_pooled_with(data, 4, 3, sink)` | 3 workers + main chain | Direct comparison with `1013` & `1037`'s `3W` |

- **Balanced randomized rounds:** 7 rounds (seed `2026121212`). Each round shuffles route order and rotates/shuffles the 5 arms (`U`, `C`, `F`, `T`, `FT`).
- **Fresh child process per observation:** Loads ×4 compressed input in RAM, executes 1 untimed warmup pass, then 1 timed pass measuring wall (`ms`), process CPU (`cpu_ticks` via `/proc/self/stat` and exact `schedstat_ns` on `seq`), minor page faults (`minflt`), voluntary/involuntary context switches (`vcsw`, `nivcsw`), peak RSS (`hwm_kib` via `/proc/self/status` `VmHWM`), and per-worker peak retained capacities (`spelling_cap`, `edges_cap`, `inline_cap`, `tour_cap`). No stage clocks or per-step counters in the timed binary.
- **No i9 workstation dispatch** from this investigation unless a clear, fully paid win is established and admitted separately through the normal reviewed queue procedure.

## Separate Diagnostic Dissection Build (`--cfg diag`)

Strictly isolated from the timed binaries (`diag` binary, never mixed with timed wall ratios):
1. **Per-stage breakdown on `seq` (`wikidata.bz2` ×1, 431 blocks / 233 Open):** Exact wall/CPU nanoseconds in Scan (Huffman+MTF+RLE2), Open First-Pass/OutQ, Open Induction (`induced` vs `induced_flat`), Open Wiring, Open Walk (`lanes` vs `tour`), and Finish (RLE1+CRC), plus per-block census of `lens.len()`, `spelling` occupied & capacity, `edges` capacity, `lanes::fits`, and `tour` capacity.
2. **Per-thread nanosecond CPU & runqueue-wait dissection (`/proc/thread-self/schedstat` read once at thread exit):** Exact nanoseconds on CPU (`run_ns`), waiting on runqueue (`wait_ns`), and context switches (`slices`) separately for:
   - `bz_w1`, `bz_w2`, `bz_w3`: Scanner thread vs Worker threads (sum & per-worker) vs Main/Consumer thread!
   - `pool_w1`, `pool_w2`, `pool_w3`: Worker threads (sum & per-worker) vs Main/Chain+Sink thread!

## Frozen Decision Rules

- **F1 (Standalone `Flat`):** `F` is a confirmed standalone win if `F/C` (and `F/U`) paired median wall is `<= 0.98` on `seq` AND `F/C` process CPU is `<= 0.98` on `bz_w2`/`pool_w2` with paired median `VmHWM` ratio `<= 1.02` and `0` Wikidata fallbacks.
- **F2 (Factorial interaction):** Report exact multiplicative interaction `I = (FT/C) / ((F/C) * (T/C))` for wall, CPU, and RSS on every route. Classify as additive (`0.985 <= I <= 1.015`), sub-additive (`I > 1.015`, overlapping/contending gains), or super-additive (`I < 0.985`, synergistic).
- **F3 (Pooled vs `BzReader` discrimination):** Accept H1 (serial scanner bound) if the scanner thread accounts for a large, arm-invariant fraction of `BzReader` wall time (blocking parallel wall speedup even when worker CPU drops in `F`/`T`/`FT`), whereas in `decode_pooled` worker threads carry both scanning and BWT so worker CPU drops transfer directly to wall time. Separately quantify H2 (RSS / `minflt` / retained capacity differences between `Flat` and `Tour` on `BzReader` vs `pooled`) and H3 (admission / context-switch / runqueue-wait differences).
- **Host caveat:** This VM has 2 Intel Xeon vCPUs (`2.30 GHz`, AVX2, no SMT). Wall measurements at `w3` oversubscribe the 2 vCPUs; we therefore pair wall medians with exact per-thread CPU (`schedstat`) and process CPU so hardware-independent CPU elimination is cleanly separated from 2-vCPU oversubscription.
