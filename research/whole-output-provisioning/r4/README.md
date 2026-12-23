# `bench-decode-into-i9`: the `decode_parallel_into` prototype against v0.5.35

Claim `whole-output-provisioning`, arm (c). Written 22 December 2026, before the prototype was timed on any
Wikidata input or on the i9. Owner direction, the same day: prototype `decode_parallel_into` with a
crate-owned `OutputBuffer` on a branch; `decode_parallel`'s contract and default behaviour unchanged;
different-sized inputs without decoding twice; an explicit release; first calls, repeat calls, growth,
teardown and the memory held between calls priced apart; the small-text regression resolved with
measured evidence; hard memory limits, malformed-input parity, an independent B5 review and the
non-Linux fallback. Nothing merges or ships on any outcome: the owner sees the API and this result
first. **This is about calls after the first. It is no evidence about fresh-buffer throughput, or
progress towards 10 GB/s there.**

## What is compared

`src/into.rs` at this commit against `decode_parallel` at v0.5.35 (`de62367f`): two trees, the same
toolchain and profile, one probe source. 10 threads, unrestricted, except where 4 is said.

| arm | tree | what it calls |
|---|---|---|
| `0.5.35` | v0.5.35 | `decode_parallel`, each output freed after its call |
| `api` | prototype | the same: is the existing call left as it was? |
| `into` | prototype | `decode_parallel_into`, one buffer for the process |
| `bare` | prototype | the same without the workers' scratch or the allocator settling: r3's regression |
| `once` | prototype | a new buffer for every call, released after it |
| `plain` | prototype, `--cfg mibz2_plain_room` | `into` with the room of a system without `mremap`; the allocator is still glibc |

**Cells.** Wikidata x4 and 1,200 distinct blocks, six calls; six different files of 250 to 651 MB, twice
over, smallest first, largest first and mixed; 32 files of about 3.6 MB; text of 63.5 and 7.9 MB; 2 MB of
random bytes. Then x4, mixed and text at 4 threads, which take the general route: the one that a
machine with fewer than eight cores, another architecture or another system always takes.

## What is priced, and where

| cost | where |
|---|---|
| first call | the first call of a new process |
| repeat call | the median of calls 2 to 6 |
| growth | the first lap of a sequence, inside the calls; `grows` counts those during a decode |
| teardown | `free_ms` after each call; the kept buffer's `release()` at the end, timed alone |
| a buffer used once | `once`: made, used and released |
| memory | peak RSS; RSS held between calls; RSS after `release()` |

Process wall and CPU are in the table too. 12 paired rounds on the default build, 24 for the two Wikidata
cells and x4 at 4 threads (a process has one first call), then 6 with branches aligned to 32 bytes, in
an order that puts every arm before every other in half the rounds.

## The rule (`score.py`, `test_score.py`)

Ratios to `0.5.35`, paired by round, geometric mean with a 95% t interval; the default build decides.
**Slower** means the interval is above 1 and the ratio above 1.01, or above the figure given.

In rules 1, 3 and 6 some cells **decide** and the rest are **guards**. The class is the good one only if every
deciding interval ends at 1.03 or below; SLOWER if a deciding cell or a guard is slower; else UNCLEAR. The
guards are too noisy to bound (a first call on 2 MB of random bytes varies by half from round to round),
so their intervals are widened to hold together at 95% (Bonferroni), and all of them are printed.

1. **`decode_parallel`: UNCHANGED**, SLOWER or UNCLEAR: `api`'s first calls (by over 1.02) and later calls (1.01).
   Wikidata decides; the four small cells are guards.
2. **Later calls: MATERIAL** if both Wikidata intervals are below 1 and both ratios at most 0.97; **SMALL**
   if only the intervals are; **SLOWER** if either is slower; else **NOT ESTABLISHED**.
3. **First call: NO COST**, SLOWER (by over 1.02) or UNCLEAR: `into`'s first call on Wikidata and on x4 at 4
   threads, and `once` with its release on Wikidata, decide; first calls on the small cells and on text at
   4 threads are guards.
4. **Files in sequence: HOLDS** if the first lap, every growth and free charged, has its interval below 1 in
   all three orders; SLOWER if any is slower; else NOT ESTABLISHED.
5. **Small outputs: RESOLVED** if `into`'s later calls have an upper bound of at most 1.03 on all four guards
   and on text at 4 threads; **NOT RESOLVED** if any is slower; else UNCLEAR.
6. **Fallbacks: NO LOSS**, SLOWER (by over 1.03) or UNCLEAR. Deciding: `into`'s later calls on x4 at 4 threads,
   `into` and `plain` on mixed at 4, and `plain` in the three orders and on x4, distinct blocks and x4 at 4
   threads, first and later. Guards: `plain` on the small cells and on text at 4 threads, first and later,
   and `into`'s later calls on the last.
7. **Peak RSS: WITHIN**, or HIGHER where it is both over 2% and over 8 MiB more.

**How often chance decides** (`chance.py`, `results/chance.txt`: 2,000 draws with the round-to-round spreads of
r3's i9 rows). With no difference anywhere, rule 1 says SLOWER 2% and UNCHANGED 97% of the time, rule 3 2% and
97%, rule 6 1% and 93%. With everything 3% slower they say SLOWER every time. The first version of these
rules, before any i9 row, said SLOWER by chance 21% (rule 1) and 10% (rule 3) of the time, left `plain`
on the small cells and first calls at 4 threads unjudged, and called a slowdown it could not see
UNCHANGED: the independent review found all of that.

A run is void if any output is not libbzip2's (`expected.json`), a route or thread count is not the one
named, the buffer grows during a decode (at 10 threads ever, at 4 on a later lap), decoders are kept where they should not be or are not where they
should, or a round is incomplete. One run; a void one is repeated only for a named, fixed cause.

**What follows.** 1 UNCHANGED, 2 MATERIAL, 3 NO COST, 4 HOLDS and 5 RESOLVED together permit recommending the API to
the owner; 6 NO LOSS, for systems other than 64-bit Linux too. Any other class is put to the owner as it
stands. A production change would still need the
owner's decision and its own acceptance.

## The small-output regression

r3 found later calls 1.109 times as long on 7.9 MB of text with a kept buffer. glibc gives a block its own
mapping above a threshold, and raises the threshold when such a block, up to 32 MiB, is freed.
`decode_parallel`'s caller frees an 8 MB output and so, from the second call, the decoder's own buffers
come from memory the process already has. A kept output is never freed, so they are mapped, faulted
and unmapped in every call. Two changes, one a route:

- **direct:** the workers' scratch and block buffers are kept with the output, and `release()` frees them;
- **general:** a block of the output's size is allocated and freed once, unwritten (`settle`). It costs two
  system calls and leaves the allocator as `decode_parallel`'s caller does, memory included: freed buffers
  then stay in the heap, about 80 MiB of them even after `release()`, as after `decode_parallel`.

On a 4-core VM (glibc 2.39), later calls against v0.5.35, 95% intervals:

| | text, direct, 16 rounds | text, general, 12 rounds |
|---|---|---|
| kept buffer alone (`bare`) | 1.268 [1.228, 1.310] | 1.091 [1.046, 1.139] |
| **`into`** | **0.904 [0.878, 0.930]** | **0.935 [0.894, 0.979]** |
| page faults: 0.5.35, `bare`, `into` | 2,088, 8,206, 166 | 3,864, 5,326, 1,447 |

Before `settle`, `into` was at 1.125 [1.079, 1.173] on the general route. Rule 5 tests both on the i9.

## Running it

`just bench-decode-into-i9`, about 50 minutes with the builds; `just validate-bench-decode-into-i9` is the
dry run. `fuzz.rs`, `limits.py` and `mutate.py` are the other checks; their results are in the journal.
The recipe's row carries no pin on this branch and signals nothing.
