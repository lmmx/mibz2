# `decode_parallel_into` on the i9 again: the fallback has no loss, and repeat calls gain at 10 threads but not at 4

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

A caller has two documented ways today: `decode_parallel`, freeing each output; and the reader arm, `BzReader::parallel_in_memory` with `read_to_end` into one
`Vec`, cleared before each call. The same bytes from all. No class: a research comparison. **The gain is over the better of the two in each cell**, and calls after the first are charged
with their frees:

| | first call: `into` / `decode_parallel` | later: `into` / `decode_parallel` | later: `into` / reader | better today, and `into` over it |
|---|--:|--:|--:|--:|
| Wikidata x4, 10 threads | 0.990 | 0.647 | 0.749 | reader, **0.749** [0.747, 0.750] |
| 1,200 distinct blocks, 10 | 0.983 | 0.757 | 0.881 | reader, **0.881** [0.879, 0.882] |
| six files, three orders, 10 | 0.966 to 0.983 | 0.746 to 0.758 | 0.889 to 0.891 | reader, **0.89** |
| small-32, 10 | 0.942 | 0.810 | 0.967 | reader, 0.967 [0.961, 0.973] |
| text-x8, 10 | 0.912 | 0.951 | 0.773 | `decode_parallel`, 0.951 [0.938, 0.964] |
| random, 10 | 1.067 | 0.811 | 0.673 | `decode_parallel`, 0.811 [0.756, 0.870] |
| text, 10 (noisy) | 0.698 | 0.747 | 0.625 | `decode_parallel`, 0.747 [0.529, 1.055] |
| **x4, 4 threads** | 0.998 | 0.833 | 1.001 | either way reused, **1.001** [0.998, 1.003] |
| **six files, mixed, 4 threads** | 0.994 | 0.879 | 0.999 | reader, **0.999** [0.994, 1.005] |
| text, 4 threads | 1.023 | 0.925 | 0.778 | `decode_parallel`, 0.925 [0.909, 0.942] |

- **At 10 threads on 64-bit Linux, repeat calls on large files take 11 to 25% less time than the better way available today.** The reader copies each block into the `Vec` on the calling thread; the direct route writes blocks where they belong.
- **At 4 threads, on large files, there is no gain in speed at all, the first call included.** A caller can keep the `Vec` that `decode_parallel` returns for the first file and give it, cleared, to the
  reader for the next: 198.2 then 195.9 ms on x4 from these rows, against 198.0 then 195.9. (The reviewer ran that composition on a VM and found the same.) What the call adds there is the contract: a borrowed input, the exact
  `Error`, no partial output, and one call instead of two.
- **First calls are `decode_parallel`'s.** The reader's own first call is slow, 2.1 times `decode_parallel`'s on x4 at 10 threads, so a ratio to it says little. Why was not established; reserving the `Vec` made no clear difference on the reviewer's VM.
- **Other systems** keep the general route at any thread count. It was timed only at 4 threads, on Linux. Above that nothing is known, in either direction.
- On small outputs part of the gain over the reader may be glibc's: `into` raises its threshold for returning memory, and a kept `Vec` does not.
- Memory held between calls is about the same: 908 against 857 MiB on x4, 1,048 against 1,006 on distinct blocks. Small text holds more: 75 against 40 MiB, and 104 against 28 at 4 threads.
- The reader is compiled in v0.5.35's tree, so gaps of 1 to 2% may be the build.

An earlier version of this section, corrected on review (6482180064), compared first calls with the reader alone and said that nothing a caller can build is faster.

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
- **Native tests.** `tests (macos-15)` first ran later the same day, at #3899's `4263bf0907`, and passed: 11 of the API's own tests on Apple silicon. That job does not run `tests/decode_into.rs`, the tests through
  the public API, and CI runs no Rust tests on Windows. Performance on macOS and Windows is unverified: nothing has been timed on either.
- A few sentences of the documentation were corrected after the run (the review's findings). The code is the code measured.
