# `decode_parallel_into` on the i9 again: the fallback has no loss, and the call beats the existing reader at 10 threads

23 December 2026. Claim `whole-output-provisioning`, arm (c). The registered result of `bench-decode-into-r5-i9`: #3899 at
`130f39a871f7ef455a20807cb79fd5832f8834d0` against v0.5.35 (`de62367f`), by the rules and predictions fixed before the run
(`research/whole-output-provisioning/r5/` at that commit). **Nothing is merged into the decoder or released.** It is about calls
after the first, and is no evidence about fresh-buffer throughput.

## 1. The run

One attempt, 14:51 to 15:17 UTC, exit 0. 864 rows, none void. The bundle's SHA-256 matches its receipt, and the scorer gives the same verdict offline, byte for byte.

| question | class | figures, ratio to v0.5.35 |
|---|---|---|
| **6. the memory of systems without `mremap`** | **NO LOSS** (was SLOWER) | x4 at 4 threads, first call **1.000 [0.996, 1.004]**, was 3.180; six files at 4 threads 0.912, was 1.247 |
| 1. `decode_parallel`, direct route | UNCHANGED | later calls 0.999 and 0.999 |
| added: `decode_parallel`, general route, 4 threads | UNCHANGED | x4 1.000 first, 1.002 later; six files 0.991, 0.997 |
| 2. later calls, 10 threads | MATERIAL | Wikidata x4 0.845 [0.843, 0.848]; 1,200 distinct blocks 0.898 [0.896, 0.899] |
| 3. first call | NO COST | 0.990, 0.983; 0.998 at 4 threads |
| 4. six different files in sequence | HOLDS | 0.820, 0.808, 0.830, growth and frees charged |
| **5. small outputs** | **UNCLEAR** (was RESOLVED) | text 0.841 [0.582, 1.213]; the other four end at 1.030 or below |
| 7. peak RSS | WITHIN | 908 MiB against 926 on x4 |

**The UNCLEAR is one cell, and stays as registered.** `text` is an 8 MB output whose time at 10 threads falls near 10 ms or near 20 ms from process to process, in every arm,
v0.5.35 included. Its interval was wide in the first run too, and then happened to end below the limit. No slowdown is shown and none is ruled out. It is not repeated: the registration allows that only for a void run.

## 2. Beside what the library can already do

`BzReader::parallel_in_memory` and `read_to_end` into one `Vec`, cleared before each call. The same bytes. No class: a research comparison. Ratio of `into` to it, under 1 being faster:

| | first call | later calls | each file once, with frees |
|---|--:|--:|--:|
| Wikidata x4, 10 threads | **0.472** [0.466, 0.477] | **0.749** [0.747, 0.750] | 0.543 |
| 1,200 distinct blocks, 10 | 0.704 [0.695, 0.713] | 0.879 [0.878, 0.881] | 0.749 |
| six files, smallest first, 10 | | 0.891 | 0.832 [0.826, 0.839] |
| six files, largest first, 10 | | 0.890 | 0.850 [0.844, 0.857] |
| six files, mixed, 10 | | 0.889 | 0.852 [0.845, 0.859] |
| x4, 4 threads | 0.762 [0.754, 0.770] | **1.001** [0.998, 1.004] | 0.804 |
| six files, mixed, 4 threads | | 0.999 [0.994, 1.005] | 1.001 [0.994, 1.009] |

- **At 10 threads the new call is faster than anything a caller can build today.** The reader copies every block into the `Vec` on the calling thread; the direct route writes blocks where they belong.
- **At 4 threads, on later calls, it is not.** Both copy. What is left is the contract: a borrowed input, the exact `Error`, and no partial output.
- **The other systems have only the route measured here at 4 threads,** so no speed advantage over the reader should be expected there beyond the first call.
- Part of the reader's first call is the `Vec` growing by doubling. A caller who knew the size could reserve it; that was not measured.
- Memory held between calls is about the same: 908 against 857 MiB on x4, 1,048 against 1,006 on distinct blocks. Small text holds more: 75 against 40 MiB, and 104 against 28 at 4 threads.
- The reader is compiled in v0.5.35's tree, so gaps of 1 to 2% may be the build.

## 3. Memory and release, for the contract

| 10 threads | Wikidata x4 | 1,200 distinct |
|---|--:|--:|
| held between calls, `into` | 908 MiB | 1,048 MiB |
| held, `decode_parallel` with each output freed | 70 MiB | 192 MiB |
| `release()` | 43 ms | 43 ms |
| held after it | 59 MiB | 134 MiB |

## 4. Predictions that missed

| quantity | predicted | measured |
|---|---|---|
| `into` over the reader, x4, first call, 10 threads | 0.80 (0.70-0.95) | 0.472 |
| the same, later calls | 0.92 (0.80-1.02) | 0.749 |
| class 5 | RESOLVED | UNCLEAR |

The rest were in their ranges.

## 5. A streaming-reader slowdown that is only placement

CI's benchmark of #3899 had the streaming reader 2.5% [0.5, 4.5] slower on `records` at 4 threads. It was first taken for noise. It repeats on another machine: 2.5% [0.9, 4.0] over 48 rounds, with an
identical copy of the old build at 0.6% [-1.0, 2.3]. 457 of the 459 decoder functions common to both programs have the same instruction names in the same order, and the two others are `decode_parallel`'s. With the linker's
order of functions shuffled six ways in each build the difference is 0.1% [-0.9, 1.1]. So it is where the linker puts the code, not what the code does. A release build should be checked on barely
compressible input all the same. Rows: `r5/results/reader-layout-*.jsonl.gz`.

## 6. What stands between this and a merge

- **The owner's decision** on the API and the version.
- **`tests (macos-15)` has never run on this code:** every such job was cancelled with no machine. Performance on macOS and Windows is unverified, and nothing has been timed on either.
- Three sentences of the documentation were corrected after the run (the review's findings). The code is the code measured.
