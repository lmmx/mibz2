# `bench-output-reuse-i9`: what is fresh output memory worth on the i9, and does a growing buffer keep it?

Claim `whole-output-provisioning`. Written 22 December 2026, before any i9 measurement of a kept
buffer on `decode_parallel`'s direct route. Owner direction, the same day: isolate output-buffer
reuse from thread-pool and scratch reuse; first and later calls separately; distinct Wikidata
blocks and sequences of differently sized files; charge every allocation, growth and copy; API
time, process wall and peak RSS. Research only: no public API, default or production change follows
from any outcome.

## What is compared

Source: v0.5.35 (`de62367f`), staged by `stage.py`, which adds an entry point beside the direct route
and changes nothing inside it. The public function gains only a route marker and a forced worker count
that a VM sets, once a call each. One binary holds every arm. 10 workers, unrestricted.

**Study 1, one file decoded six times in one process.** Wikidata x4 (838.8 MB out) and 1,200 distinct
blocks (853.2 MB out).

| arm | output buffer | scratch and block buffers | threads |
|---|---|---|---|
| `0` | new | new | new |
| `B` | **kept** | new | new |
| `S` | new | **kept** | new |
| `W` | new | new | **kept** |
| `SW` | new | **kept** | **kept** |
| `BSW` | **kept** | **kept** | **kept** |
| `api` | the public `decode_parallel`: is `0` a fair stand-in for it? | | |

`B` against `0` is the matched cost of fresh output memory: same binary, entry point, worker count and
work, and the destination's pages are the only difference. `BSW` against `SW` is the same difference
with everything else kept.

**Study 2, six different files decoded once each, twice over.** Consecutive runs of 331 to 926 blocks
from the pinned dump (250 to 651 MB out), smallest first, largest first and mixed. Arms: `0`; `map`, a
kept buffer that grows; `roomy`, a kept buffer that starts at 1 GiB, the ceiling. The first lap is what
a caller sees with new files; in the second every file fits.

**Guards.** 32 small files of 4 blocks (all arms); text-x8, text and random (`0` and `B`).

## How it is timed

- **API time:** the call alone. Everything an arm makes, grows, copies or zeroes happens inside it.
- **Frees** are timed apart. `0` frees each output and a kept buffer is freed once at the end. Study 1's
  verdict leaves them out, which favours `0`; the table also gives the ratio with them. Study 2's
  verdict includes them, with the final free.
- **Process wall:** spawn to exit, including start-up, 100 ms of spinning to wake the cores, reading
  the input and hashing every output. These are the same in every arm and pull its ratio towards 1.
- **Peak RSS:** `VmHWM`. It includes the compressed inputs, the same in every arm, which also pulls its
  ratio towards 1. The table also gives resident memory after the last output is released, which
  is what keeping a buffer costs between calls.
- **First call:** the first in a new process, one per process. **Later call:** the median of calls 2 to 6.
- 12 rounds on the default build, then 8 on Wikidata with branches aligned to 32 bytes. A round runs a
  cell's arms back to back, with 0.5 s between processes. Rounds come in pairs, an order and its
  reverse, so every arm runs before every other in exactly half of them.

## Growing without decoding twice

`attempt_room` (`kept.rs`) follows #3628: when a block does not fit, the workers join with that block
decoded and unwritten, the buffer grows, and the next epoch continues from the same plans and buffers.
What was open is the growth itself. `room.rs` has four, compared on a VM in `results/growth.md`:

| arm | growth | charged |
|---|---|---|
| `resize` | #3628's: reserve in place, zero the new bytes on one thread | the zeroing |
| `copy` | a new lazily zeroed vector, the finished prefix copied by the workers | the copy, two buffers alive |
| `replace` | a buffer below the route's estimate is dropped for a new one before decoding | the lost warm pages |
| `map` | an anonymous mapping extended by `mremap` to the estimate before decoding | the system call |

`map` costs address space, not memory: the kernel moves page tables, not bytes, and new pages read as
zero. It is Linux only and needs `unsafe`, outside the route. `PREDICTIONS.md` part A fixed how the
arm for the i9 is chosen, before the repeated runs.

## Every row must prove its arm

libbzip2's length and hash for every output (`expected.json`); `decode_parallel` on the direct route in
`api`; no forced route; 10 workers decoding on the Wikidata inputs (the route itself uses fewer on small
or dense ones); one epoch and nothing copied or zeroed in `map` and `roomy`; one epoch in every `B` arm
outside the small files; every round complete. The arms are told apart by what they did:

- `S`: decoders kept in every call but the first, and in no other arm.
- `W`: jobs on kept threads, and in no other arm.
- `B`, `map`, `roomy`: on the Wikidata inputs and the sequences, later calls take under half of `0`'s
  page faults; arms with a new buffer take more than half. The other guards are left out: their output is
  small enough for the workers' scratch to be as many pages.

Any failure voids the run.

## The rule (`score.py`, `test_score.py`)

Ratios to `0`, paired by round, geometric mean with a 95% t interval, default build only.

1. **Staged route: REPRESENTATIVE** if `api`'s later calls are within 3% of `0`'s on both Wikidata
   corpora. Otherwise 2 and 3 describe the staged route and not `decode_parallel`.
2. **Kept destination** (`B`, later calls): **MATERIAL** if both intervals are below 1 and both ratios
   are at most 0.97, and the same holds against `api`; **SMALL** if both intervals to `0` are below 1 but
   the rest fails; **SLOWER** if either
   interval is above 1; otherwise **NOT ESTABLISHED**.
3. **Growing sequence** (`map`, first lap with every free): **HOLDS** if all three orders' intervals are
   below 1; **SLOWER** if any is above 1; otherwise **NOT ESTABLISHED**.

**WITH GUARDS** is added to 2 or 3, with the reason, for: a first call slower beyond noise; peak RSS more
than 2% higher; or, in 2, a guard corpus slower beyond noise by more than 3%.

`S`, `W`, `SW`, `BSW`, `roomy`, the second lap, process wall, CPU, other processes' load and the aligned
build are reported and never decide. One run; a void run is repeated only for a named, fixed cause.

**What follows.** MATERIAL and HOLDS together permit putting a buffer API before the owner, with these
numbers. They ship nothing: production would still need B5 review, malformed-input and
memory-pressure checks on the production code, a story for systems without `mremap`, and its own
acceptance run. MATERIAL without HOLDS supports reuse only for files that fit, and growth goes back to
research. SMALL, NOT ESTABLISHED or SLOWER in 2 ends the buffer API on this evidence.

## Queue

*Run on 22 December 2026 at `67c0573e918e`; the result is in section 5 of the journal. The text below is the
registration as it stood before the run.*

Not queued. The owner sees the reviewed design first. It goes behind #3884's
`bench-direct-prefault-128k-i9`, and the row is not merged until that recipe has run or its holder
says otherwise: a row whose turn comes before an unsignalled one runs first, which is how
`bench-direct-prefault-r2-i9` overtook the release runs.

This branch's queue file lists the recipe without a pin so that CI's `ab-recipe-validation` covers it.
That row signals nothing.
