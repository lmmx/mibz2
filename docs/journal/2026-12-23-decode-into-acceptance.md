# `decode_parallel_into` towards production: the contract, hard memory limits, and what is still open

23 December 2026. Claim `whole-output-provisioning`, arm (c). The owner decided the same day to take the API to production acceptance on
all supported systems (`docs/journal/decisions.md`). **Not merged and not released: both need a further decision.** Before this:
2026-12-22-decode-into-prototype.md (design, safety) and 2026-12-23-decode-into-readback.md (the first i9 run, where the fallback failed).

## 1. The contract

| | |
|---|---|
| result | `decode_parallel`'s bytes, borrowed from the buffer until its next use |
| errors | exactly `decode_parallel`'s value (kind, block, bit). No partial output comes with one, and the buffer can be used at once |
| after an error | a buffer that had not grown keeps its memory; one that had grown gives back all of the output's memory |
| memory refused | the process aborts, as in `decode_parallel` |
| memory held | room for the largest output so far and the decoder's working memory, until `release()` or drop |
| release | takes the time that freeing the output would have |
| `decode_parallel` | its signature, result, errors and default behaviour are unchanged |

**Measured on the i9** (`bench-decode-into-i9`, 10 threads):

| | Wikidata x4, 839 MB | 1,200 distinct blocks |
|---|--:|--:|
| held between calls | 907 MiB | 1,049 MiB |
| the same with `decode_parallel`, each output freed | 68 MiB | 178 MiB |
| `release()` | 44 ms | 46 ms |
| held after it | 58 MiB | 133 MiB |

No decode that succeeds gives the output's room back; `release()`, drop, or a failed decode that had grown the buffer does: a caller who decodes one large file and then many small ones holds the large one's room.

## 2. Hard limits on physical memory

`r5/physical.py`, in a memory cgroup made for the test under the shell's own and removed after it. The least limit, in MiB to 5, under which two
rounds of decoding end as v0.5.35's do without a limit: the same bytes or the very same error. The limit counts everything the process uses.
4-core VM, no swap. 480 runs: each ended so, or was killed by its own group's limit.

| input | route | v0.5.35 | `decode_parallel` here | `into` | `into`, other systems' memory |
|---|---|--:|--:|--:|--:|
| 250 MB, then 63.5 MB | direct | 385 | 380 | 420 | 420 |
| | general | 440 | 445 | 465 | 465 |
| cut short at 95% | direct | 375 | 375 | 370 | 375 |
| | general | 335 | 335 | 340 | 335 |
| a bit flipped at 95% | direct | 380 | 380 | 370 | 380 |
| | general | 335 | 330 | 335 | 335 |
| bytes after the stream | direct | 385 | 395 | 380 | 385 |
| | general | 350 | 345 | 345 | 345 |
| a fault, then 120 bombs (6 KB) | direct | 85 | 85 | 85 | 80 |
| | general | 5 | 5 | 5 | 5 |
| 250 MB, the cut one, 63.5 MB | direct | 430 | 430 | 475 | 520 |
| | general | 470 | 460 | 490 | 505 |

- **Files of different sizes need 20 to 45 MiB more with a kept buffer** (up to 35 with the other systems' memory on the general route, the only one they have; 90 on the direct one): the room of the larger is still held while the smaller is decoded.
- **Damaged input alone needs no more than `decode_parallel` does**, within 10 MiB.
- Out of physical memory, Linux kills the process, with either call. Neither can report it.

The address-space and writable-memory limits, measured again on this code, still end in the right bytes or a clean abort (176 runs, `r5/results/limits.txt`).

## 3. The existing way: the in-memory reader and a reused `Vec`

```rust
whole.clear();
mibz2::BzReader::parallel_in_memory(data, threads).read_to_end(&mut whole)?;
```

This gives the same contiguous bytes in 0.5.35 already, keeps its memory in the same way, and lets the caller own the `Vec`. It differs in three
ways: its input must be `'static`; an error is an `io::Error` and leaves the blocks before it in the `Vec`; and every block is copied into the `Vec` by the calling thread.
**Whether the new API is worth its place depends on how much faster it is than this.** On a 4-core VM at 4 threads it is not faster
(eight paired rounds, `r5/results/vm.jsonl`; ratio of `into` to the reader, under 1 being faster):

| | first call | later calls | each file once, with frees | peak RSS | held between calls |
|---|--:|--:|--:|--:|--:|
| x4 | 0.989 [0.954, 1.025] | 1.039 [0.999, 1.081] | 0.991 [0.956, 1.027] | 1.020 | 899 against 880 MiB |
| six files | 1.002 [0.941, 1.066] | 1.028 [0.969, 1.091] | 1.022 [0.972, 1.075] | 1.021 | 950 against 936 MiB |
| text, 63.5 MB | 0.920 [0.840, 1.007] | 1.067 [0.935, 1.218] | 0.924 [0.843, 1.012] | 1.619 | 85 against 42 MiB |

So there the gain over `decode_parallel` on later calls (0.856 and 0.890) is the reused memory's, and the reader has it too. 4 threads is the general route, where
`into` copies as the reader does. The direct route, which copies no blocks, needs more threads than this VM has: **only the i9 can say whether it separates the two.**
`bench-decode-into-r5-i9` times them side by side at 10 threads and at 4. It decides nothing by itself.

The same rounds on the fallback: first call on x4 1.004 [0.940, 1.072] times v0.5.35's (3.180 on the i9 before the fix), the six files once each 0.904 [0.866, 0.943], and
`decode_parallel` itself 1.000 [0.946, 1.057] and 0.978 [0.920, 1.039]. The VM's intervals are too wide to pass the registered limits; the i9 decides.

## 4. The i9 confirmation

Registered in `research/whole-output-provisioning/r5/`: the first run's rules, applied by its own code, to the fixed fallback, with one rule added for `decode_parallel`
on the general route, whose assembly the fix split into two functions.

**Result, at `130f39a871`: the fallback has NO LOSS** (first call on x4 at 4 threads 1.000 [0.996, 1.004]; it was 3.180), and `decode_parallel` is UNCHANGED on both routes. Later calls are 0.845
and 0.898 of v0.5.35's. Small outputs are UNCLEAR, on one cell that is noisy in every arm. Against the better of the two existing ways, repeat calls on large files are **0.75 to 0.89 at 10 threads and 1.00 at 4**.
In full: 2026-12-23-decode-into-r5-readback.md, on master.

Compiled code: of 355 functions common to v0.5.35's build and this one, 351 have the same instructions in the same order, and none changed vector width.

## 5. Open

- the owner's decision on merging and the version. The independent B5 review accepted `130f39a871` (6477207149); after it only comments and this file changed;
- **macOS and Windows performance is unverified.** The code is compiled for both in CI, the API's own tests pass on Apple silicon (`tests (macos-15)`, which does not run `tests/decode_into.rs`), CI runs no Rust tests on Windows, and nothing has been timed on either;
- Python bindings are not part of this.

## After #3910: the reader is faster at low thread counts

#3910 merged to master on 23 December, after the i9 run. `BzReader::parallel_in_memory` now takes the whole-block pool on 1 to 5 threads pinned one CPU a core, and on 2 or 3 threads with 8 or more unpinned cores.
`decode_parallel` and `decode_parallel_into` do not. The i9 comparison above was unpinned at 4 and 10 threads, which #3910 leaves alone, so those figures stand; the conclusion "level at 4 threads" does not carry to pinned runs.

VM, 4 cores, one CPU a thread, Wikidata x1 (210 MB out), 8 rounds of 4 calls, arms shuffled, the same bytes from all; `into` over the reader into a reused `Vec`, both on a tree with #3910:

| threads | first call | later calls | later, over v0.5.35's reader | first call, over `decode_parallel` |
|--:|--:|--:|--:|--:|
| 1 | 1.660 [1.449, 1.902] | 1.825 [1.665, 2.002] | 0.973 [0.851, 1.112] | 0.948 [0.833, 1.078] |
| 2 | 1.818 [1.740, 1.900] | 1.854 [1.767, 1.945] | 1.029 [0.982, 1.078] | 1.002 [0.939, 1.069] |
| 3 | 1.868 [1.761, 1.981] | 1.959 [1.846, 2.079] | 1.016 [0.969, 1.065] | 1.004 [0.965, 1.044] |
| 4 | 1.251 [1.187, 1.319] | 1.344 [1.305, 1.385] | 1.061 [1.018, 1.106] | 0.950 [0.895, 1.009] |

Exploratory, unregistered, one file, one VM. Not measured: the i9, unpinned 2 and 3 threads, other files, peak memory. Script and rows: `research/whole-output-provisioning/after-3910/`.

**What follows.** In these regimes `decode_parallel_into` is slower than what the library already offers, so it should not be merged as it stands. The same table says `decode_parallel` itself is slower than the reader there, on a first call into a fresh `Vec`:
a contiguous call that ran the same pool could gain without any new API. The next decisive test is that: `decode_parallel`'s general route against the whole-block pool collected into its output, pinned 1 to 4 threads and unpinned 2 and 3, on the i9.
