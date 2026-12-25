# Blocks that use all 256 byte values, and short RLE1 pieces

**The i9 comparison passed on 25 December 2026** ([its registration and rule](../wide-symbol-front-i9/README.md);
candidate `0d75dda1` against master at `fbc95900`; evidence `24622f64`). `decode_parallel`, one call a
process, unpinned, ratio of the call's time [95% interval] over 16 paired rounds:

| input | 4 threads | 10 threads | 20 threads |
|---|--:|--:|--:|
| executables | **0.777 [0.769, 0.784]** | **0.829 [0.817, 0.842]** | **0.816 [0.798, 0.834]** |
| shared libraries | **0.715 [0.707, 0.723]** | **0.872 [0.856, 0.889]** | **0.892 [0.875, 0.911]** |
| Wikidata x4 | 0.993 [0.981, 1.005] | 1.001 [0.992, 1.009] | 0.996 [0.984, 1.009] |
| Wikidata x1 | 0.996 [0.990, 1.003] | 0.999 [0.993, 1.006] | 0.997 [0.990, 1.004] |
| `text` | 0.980 [0.963, 0.997] | 0.988 [0.971, 1.006] | 0.981 [0.966, 0.996] |
| Rust source | 0.968 [0.951, 0.985] | 1.014 [0.991, 1.038] | 1.019 [0.993, 1.045] |

`runs`, `random` and `records` lose nowhere, and no cell's peak memory grows by 10%. Wikidata is level,
as predicted. The executables there are the toolchain's `cargo` and the library the first part of
`librustc_driver`, not the VM's files below.

Everything below was measured before that, on a 4-vCPU VM with a 2 MiB L2, against base `8cc3954e`
(0.5.35's code).
Every rule, written before its data, and the first arm's failure are in [PREDICTIONS.md](PREDICTIONS.md).

> **Correction, 24 December, after the review could not reproduce the Rust gain.** The input called
> "Rust source" was a tar of this repository's `src`, `examples`, `tests` and `benches`. It holds six
> `.gz` and some `.bz2` test fixtures, so two of its ten blocks use all 256 byte values, and those two give
> the gain. **On the `.rs` files alone there is no resolved gain: 0.960 [0.935, 1.038] at one thread and
> 0.996 [0.957, 1.135] at four.** The rows below are relabelled "source tree tar". "Mixed binaries" was
> also a poor name: it starts with this checkout's git index. [inputs.tsv](inputs.tsv) says what every input is.

## The answer

The task was the cost of blocks that miss the Open route. Their inversion belongs to another
investigation (`difficult-block-fallback`), so this one priced everything else in the block. On
Wikidata little is left there: the front and the RLE1 finish are 16% of a refused block. On
**executables and shared libraries the front was the largest stage**, 7.9 to 9.7 ms of a 15 ms block,
because of a lost fast path:

- Symbol 256 moves the last of 256 list entries to the front. Only a block that uses every byte value has one.
- Since #3399 the symbols are handed over as bytes. Symbol 256 does not fit, so it is stored as 255 and its place is kept in a side list.
- The front gave the **whole block** to its scalar loop whenever that list was not empty. Between 18 and 3,277 such symbols a block (of some 100,000 or more) decided it. All 13 executable blocks and 13 of 16 library blocks were affected; no Wikidata, Markdown, Python or prose block was.

The vector front now takes these blocks. It asks the side list only when it meets a 255, on the
slow path that symbol already took. Blocks without a symbol 256 run a separate compilation that never asks.

The second change is meant for text and code (no gain on them is resolved through the public API), where RLE1 leaves about 21,000 runs a block (58,000 in the
libraries), nearly all of 32 bytes or fewer. The direct route's finish made a library call for each
piece; it now writes such a piece at a fixed 32 bytes. The run search takes every run in a 62-byte
window from one bitmap instead of reloading after each.

## End to end, committed code

`paired.py`, 25 paired rounds, each a fresh process; all hashes equal. Ratio of the base's time
[95% interval]. `rows.tsv` holds every sample; `summary.txt` has the A/A arm beside each row.

| input | 1 thread, `decode` | 4 threads, `decode_parallel` |
|---|--:|--:|
| executables (`/usr/bin`) | **0.677 [0.662, 0.687]** | **0.698 [0.682, 0.735]** |
| shared libraries | **0.756 [0.743, 0.768]** | **0.796 [0.760, 0.823]** |
| git index, then ELF files | | **0.698 [0.687, 0.723]** |
| source tree tar, with `.gz` and `.bz2` files | **0.839 [0.820, 0.852]** | **0.795 [0.735, 0.850]** |
| Markdown | | 0.952 [0.934, 0.995] |
| Python source | | 0.970 [0.934, 1.011] |
| `text` | 0.993 [0.970, 1.021] | 0.985 [0.937, 1.077] |
| long runs (generated) | | 0.921 [0.883, 0.939] |
| repeating pattern (generated) | | 0.969 [0.907, 1.007] |
| random | | 0.980 [0.897, 1.027] |
| Wikidata x1, whole | | 0.980 [0.962, 1.052] |
| Wikidata x1, first 14 MB | 0.992 [0.968, 1.010] | 0.971 [0.909, 1.079] |
| Wikidata, 150 distinct blocks | | 0.968 [0.924, 0.999] |

No cell is a loss, and both binary corpora pass their 0.85 bar. **No Wikidata gain is claimed.** The
earlier run of the same design read 1.000 [0.990, 1.028] on the 150 distinct blocks at one worker, and
instructions on Wikidata do not change: 643,980,454 to 643,980,397 on 40 distinct blocks, 215,903,752 to
215,905,671 on x1. By construction the effect on Wikidata x4 is nil too. The generated corpora are
made here and are not the bench's `runs` and `pattern`.

On the direct route alone, one worker, output buffer already in memory (an earlier run; medians and
intervals kept, rows not): `text` 0.941 [0.916, 0.954], the source tree tar 0.815 [0.755, 0.835], libraries
0.719 [0.709, 0.764], executables 0.671 [0.646, 0.688], Wikidata 0.988 [0.964, 1.022]. `text` gains
there and not above, because its public single-thread call takes another route and four threads are noisier.
Repeated in 15 rounds with rows kept (`rows-direct.tsv`): `text` 0.940 [0.909, 0.998], the tar 0.846 [0.804, 0.863],
and the `.rs` files alone 0.936 [0.880, 1.038], not resolved.

### Fresh calls only

Some cells above keep the best of two or three calls in one process, and a later call may be given
memory that is already mapped (#4004 found that skewing a paired run). Each build here had its own
process, but the check is cheap: the same design with **one call a process** (`rows-fresh.tsv`,
`summary-fresh.txt`, run after the review asked). The gains hold.

| input | 1 thread | 4 threads |
|---|--:|--:|
| executables | 0.660 [0.622, 0.733] | 0.735 [0.710, 0.786] |
| shared libraries | 0.784 [0.730, 0.792] | 0.800 [0.761, 0.847] |
| source tree tar | 0.830 [0.759, 0.885] | 0.850 [0.824, 0.908] |
| source tree tar, second run | | 0.799 [0.770, 0.855] |
| **`.rs` files only, concatenated** | 0.960 [0.935, 1.038] | 0.996 [0.957, 1.135] |
| `.rs` files only, as a tar | | 0.989 [0.956, 1.064] |
| `text` | 1.014 [0.972, 1.080] | 0.992 [0.962, 1.042] |

## What stopped on the way

The front as first built, one compilation for both kinds of block, **failed its rule**: libraries at 4
threads had an upper bound of 0.879 against 0.85, and `text` ran 1.0026 of the instructions against
1.002. The split and the RLE1 change were registered as the rescue before they were timed.

## Exactness

- `cargo test`, the library without default features, clippy with warnings denied. The AArch64 build was only type-checked here; CI's AArch64 job then ran the NEON change, natively and under Miri, and passed at `27a820d6`.
- Miri with AVX2 on: the front's tests, with the new one for symbol 256, and `find_runs`'s edges.
- 2,400 damaged copies of three full-alphabet streams, through `decode`, `decode_parallel` and the direct route: the same bytes, or the same error, block and bit, as the base (`damaged.rs`).
- Eight deliberate faults in the new code: the tests caught all eight (`mutants.tsv`).
- The new front adds one possible index: `s - 33` reaches 223 in a table of 224.

## Files

`paired.py` with `timer.rs` (public API) and `timer_direct.rs` (the direct route) do the timing.
Inputs are described in `inputs.tsv`, compressed with `bzip2 -9` and not committed. The binaries are the VM's own, so another machine's will differ, and each
set is mostly one file: 71% of the executables' bytes are pandoc, 76% of the libraries' are libLLVM. The reviewer's
own executables read 0.686 at four threads.
