# `input-window-rss-trim-rescue`: `strace -f -k` call-site audit on post-`#1594` master

Date: 2026-11-30
Claim: `input-window-rss-trim-rescue` (consolidation)
Binary: `target/release/examples/ab` built on `master` `660d9117` (post-`#1594` `48d1dc4b`, `rustc 1.99.1`, release profile with debuginfo).
Corpora (`ab gen 4`):
- `pattern.bz2`: 2,216 B compressed (1 stream, 39,200,000 B decoded), SHA-256 `322d3789804a350f26b9c1f02b5f861fa04773dbd7f2b30f7b59b78ef9a5b7d1`
- `text.bz2`: 4,765,105 B compressed (31,750,742 B decoded, pinned v0.5.22 tree), SHA-256 `cd4c02f78c474c10f638934567b3665e4ed4bd655da65a7a65ef9adfb599efae`
- `runs.bz2`: 75,119 B compressed (20,000,375 B decoded), SHA-256 `d2c624b98a0b70b94a2141cc574e6e93d638463eddaad751a1d7a6cda295d80c`

## Question checked

The rescue card proposed keeping `#1660`'s 512 KiB input-window constants and removing "per-block free and reallocate at its source" by finding which drop sites miss `free_syms`, `free_out`, and `tt` using `strace -k`. Before admitting or building that rescue, we ran `strace -f -k -e trace=mmap,munmap` on `ab child mibz2 <T>` under default glibc, `MALLOC_MMAP_THRESHOLD_=524288` (matching `#1660`'s 512 KiB chunk ceiling), `MALLOC_MMAP_THRESHOLD_=131072` (fixed-threshold macOS/musl regime), and `MALLOC_MMAP_THRESHOLD_=4194304`.

## Call-site counts (decoder buffers, 128 KiB–60 MiB; concurrent `<unfinished>` pairs reconciled)

### `pattern.bz2` at `t = 8`

| threshold | syscall | count × size | top `ab` stack frame | lifecycle phase |
|---|---:|---:|---|---|
| default glibc / `4194304` | `mmap` / `munmap` | `0` × `tt`/`syms`/`out` | only 4 MiB feeder/`ChannelSource`/`ab::drain` chunks | glibc ratchets threshold to 4 MiB |
| `524288` (and `131072`, identical) | `mmap` | `8 × 3,600,384 B` | `RawVecInner::finish_grow` (`Scratch::tt`) | first-wave worker warmup (1/worker) |
| `524288` (and `131072`) | `mmap` | `24 × 1,802,240 B` | `RawVecInner::finish_grow` (`syms`) | first-wave scanner warmup (`slots = 24`) |
| `524288` (and `131072`) | `mmap` | `22 × 958,464 B` | `parallel::worker` (`out`) | first-wave worker warmup (≤ `slots`) |
| `524288` (and `131072`) | `munmap` | `8 × 3,600,384 B` | `drop_glue::<Scratch<OpenCellsOf<false>>>` | worker exit (**teardown**) |
| `524288` (and `131072`) | `munmap` | `23 × 1,802,240 B` | `drop_glue::<parallel::Shared>` (`free_syms`) | `StreamDecoder::drop` (**teardown**) |
| `524288` (and `131072`) | `munmap` | `1 × 1,802,240 B` | `Scanner<ChannelSource>::next` | EOF (`Event::Done`) |
| `524288` (and `131072`) | `munmap` | `22 × 958,464 B` | `Shared::cancel_locked` (`free_out.clear()`) | `BzReader::drop` (**teardown**) |

At `t = 4`, `thresh = 524288` shows the same pattern: `4 × 3,600,384 B` (`drop_glue::<Scratch>`), `12 × 1,802,240 B` (`11` in `drop_glue::<Shared>` + `1` in `Scanner::next` at EOF), and `17 × 958,464 B` (`16` in `Shared::cancel_locked` + `1` in `ab::drain` / `r.cur` drop).

On `text.bz2` at `t = 8`, `thresh = 524288`: `8 × tt` (`3 × 7,200,768 B` + `5 × 3,600,384 B` in `drop_glue::<Scratch>`), `22 × 1,802,240 B` (`21` in `drop_glue::<Shared>` + `1` in `Scanner::next` at EOF), and `19 × ~1.0–1.15 MiB` `out` buffers (all `19` in `Shared::cancel_locked`). On `runs.bz2` at `t = 8`, `thresh = 524288`: `1 × 1,802,240 B` (`drop_glue::<Shared>`), `1 × 32,534,528 B` (`Shared::cancel_locked`), `1 × 2,035,712 B` and `1 × 540,672 B` (`drop_glue::<Scratch>`).

Chronological `strace -f -tt` on `pattern.bz2` (`t = 8`, `thresh = 524288`) confirms **zero** mid-decode `munmap`s: all 54 `mmap`s occur during initial pool fill and all 54 `munmap`s occur at EOF / `BzReader::drop` / worker exit (inside `ab`'s timed `decode()`).

## Consequence for the rescue

1. **No drop site misses `free_syms`, `free_out`, or `Scratch::tt`.** Block-level pooling already achieves 100% reuse within a single `BzReader` (and `#1594` `48d1dc4b` already landed `syms` reuse across `Item::End`). Searching for or patching missed mid-decode pool returns cannot remove the 54 `mmap` + 54 `munmap` calls.
2. **Why `pattern/8` regressed under `#1660`:** with `CHUNK = 512 KiB`, glibc keeps `M_MMAP_THRESHOLD` at 512 KiB, so one fresh-process `pattern/8` decode pays **108 VMA operations** across 9 threads (warmup fill + concurrent teardown in `BzReader::drop` / worker join) on a 15.8 ms run, contesting `mmap_lock` (explaining pass 42's doubled voluntary context switches).
3. **Concrete levers that actually reduce those 54 VMA pairs** (without touching process-wide `mallopt`):
   - **`syms` (`24 × 1.80 MiB`, 44% of pairs on `pattern/8`):** `src/block.rs:520` unconditionally reserves `MAX_SYMS = 900,002` (`1.80 MiB`) even though `n_sel` (read at line 489) caps block symbols at `min(n_sel * 50, MAX_SYMS)`. On `pattern.bz2` (~50 B/block), bounding the reserve by `min(n_sel * 50, MAX_SYMS)` drops all 24 `syms` allocations far below 128 KiB (eliminating 24 `mmap`/`munmap` pairs on low-symbol blocks, though not on full-symbol blocks like `text`).
   - **`out` (`22 × 958 KiB`, 41%) and `tt` (`8 × 3.60 MiB`, 15%):** require either slab/arena backing (a small number of contiguous slabs instead of 22–46 per-slot `Vec` VMAs), sub-threshold chunked buffers (`<= 128/256 KiB` segments), or bounding warmup buffer count / serialising teardown drops (`Shared::cancel_locked` vs worker exit).
4. **Premise & rebase status on `660d9117`:** `#1573` (`680b75d6`) in `docs/team/PERFORMANCE-POLICY.md` adds a `random`-only 5–6% exception and does not relax `#1660`'s `pattern/8` STOP. `#1660` (`523525ab`) merges cleanly in `src/parallel.rs`, `src/read.rs`, and `src/trace.rs`, with one small conflict in `src/stream.rs` from `#1594` (`48d1dc4b`).
