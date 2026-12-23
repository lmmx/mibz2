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

Until `release()` or drop nothing gives the memory back: a caller who decodes one large file and then many small ones holds the large one's room.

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

- **Files of different sizes need 20 to 45 MiB more with a kept buffer** (up to 90 with the other systems' memory): the room of the larger is still held while the smaller is decoded.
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
**Whether the new API is worth its place depends on how much faster it is than this,** which no run had measured. On the VM at 4 threads the two looked level.
`bench-decode-into-r5-i9` times them side by side: first, repeat and growing-file calls, frees, and memory. It decides nothing by itself.

## 4. The i9 confirmation

Registered in `research/whole-output-provisioning/r5/`: the first run's rules, applied by its own code, to the fixed fallback, with one rule added for `decode_parallel`
on the general route, whose assembly the fix split into two functions. Not yet run.

Compiled code: of 355 functions common to v0.5.35's build and this one, 351 have the same instructions in the same order, and none changed vector width.

## 5. Open

- the independent B5 review of the code since `8b40c17c39`, and the i9 confirmation;
- **macOS and Windows performance is unverified.** The code is compiled for both in CI, the public tests run on macOS when CI has a machine for it, and nothing has been timed on either;
- Python bindings are not part of this.
