# A tape and arena sized in their types, in safe Rust: priced, and it does not pay

**Closed as STOP by the owner, 24 December 2026. No further sized-tape or separate-arena experiment, and no i9 run.**

24 December 2026. Research only: nothing in `src/`, CI or the workstation queue changed, and no production change is
proposed. A VM screen, not an acceptance result.

**Verdict: STOP for this design.** [blood-induction](../blood-induction/README.md) observed a safe-Rust elimination at
0.970 of the shipped kernel. On 173 blocks it had not seen, in two builds, the same kernel is level (0.985 to 1.013) even
with its memory free. The memory it assumed does not exist in the block's scratch. The version that does fit is 3% to
6% slower alone, and no version was faster than the shipped kernel inside the decoder in every cell.

## Observed, and tested

| | what it is | result |
|---|---|---|
| Observed | `rust-owned-sized`, one binary, 89 blocks, not registered, buffers free | 0.970 |
| The same blocks and machine code, relinked into this harness | exploratory | 0.991 |
| Tested | registered here ([PREDICTIONS.md](PREDICTIONS.md)), 173 new blocks, two builds, buffers free | 1.005, 1.013; 0.985, 1.000 with 32-byte branch targets |

The compiled function is the same 332 instructions in both binaries. So a relink moves this ratio by about two points,
which is most of what was observed. One binary cannot support a claim of 3% on this kernel.

## Does the existing scratch hold it?

The first record said the tape was the obstacle. The arena is the larger one: the array type `[Node; 65536]` needs 1 MiB,
and `edges`, which holds production's arena, is never that long.

| needed | development (233) | h07 (89) | c02 (89) | c05 (84) |
|---|---|---|---|---|
| arena of 2^16 nodes | 0 | 0 | 0 | 0 |
| tape of 2^19 + 32 bytes in the output's tail | 183 | 0 | 1 | 0 |
| **the kernel as observed (both)** | **0** | **0** | **0** | **0** |
| arena of 2^14 nodes, ids masked | 233 | 89 | 89 | 84 |
| tape of 2^18 + 32 bytes in the tail | 233 | 89 | 89 | 84 |
| the block's words fit that tape | 232 | 89 | 89 | 84 |

Arena rows count `edges` as grown by the blocks before. The smaller sizes fit, narrowly: the shortest tail is 263,088
bytes against 262,176 needed, and the largest block has 15,718 nodes against 16,384. A production version would keep the
shipped kernel as its fallback, so it would add a kernel and remove no unsafe code.

## The full price

**The kernel alone** (constructor and elimination, buffers free, ratio to shipped):

| arm | c02 | c05 | c02, 32-byte | c05, 32-byte |
|---|---|---|---|---|
| 2^16 nodes, 2^19 tape (as observed) | 1.005 | 1.013 | 0.985 | 1.000 |
| 2^16 nodes, 2^18 tape | 1.008 | 1.013 | 0.974 | 0.992 |
| 2^14 nodes, 2^19 tape | 1.025 | 1.053 | 1.013 | 1.034 |
| 2^14 nodes, 2^18 tape (fits) | 1.032 | 1.055 | 1.029 | 1.043 |

The smaller tape costs nothing. The smaller arena costs 2% to 4%: below 2^16 nodes a `u16` is no longer an index by
type, so each of the arena's accesses needs a mask, and the function grows from 1,271 to 1,434 bytes.

**In the decoder.** The kernel runs inside a copy of v0.5.35, timed from before the tape is made to after the
elimination. That includes allocating and first touching the arm's own memory, once a worker, and redoing any block
whose words do not fit. Range of the median stage ratio over two inputs and two builds:

| arm | 1 thread | 4 threads | cells faster / level / slower |
|---|---|---|---|
| budget: 2^14 nodes in `edges`, 2^18 tape in the tail | 1.017 to 1.041 | 1.008 to 1.031 | 0 / 8 / 0 |
| own-tape: 2^19 tape allocated | 1.019 to 1.050 | 1.012 to 1.082 | 0 / 7 / 1 |
| own-arena: 2^16 nodes allocated, 2^18 tape in the tail | 0.985 to 1.025 | 1.014 to 1.047 | 0 / 8 / 0 |
| own-tape-arena: both allocated | 0.966 to 1.030 | 1.016 to 1.040 | 0 / 6 / 2 |

These cells are noisy: interquartile ranges run from 6% to 22%, so "level" here means not shown either way, not shown
equal. But 30 of the 32 medians are at or above 1, and an arm needed all eight below 0.98. The stage is 8% to 9% of a
one-thread decode, so a real 3% would be 0.3% of one.

A separately allocated tape has also failed before, for a cost this VM cannot show: `frontier/dead-ends.tsv` row 168
records a per-worker 512 KiB tape on the i9 at 9 workers, level in time and 19% more memory traffic.

## What is left

* Nothing is queued or planned. The remaining argument for this kernel would be safety, not speed: it is safe Rust at
  about the shipped speed, but only with an arena of its own (1 MiB of addresses a worker, about 0.2 MiB touched).
* Any later claim about this kernel of under about 3% should use more than one link or alignment.

## Limits

One 4-vCPU cloud VM, no hardware counters, Wikidata only. The overlay needs one `unsafe` cast from `edges` (`u32`s) to
nodes. The 25- and 41-round runs were the one attempt the rule allowed.

## Running it

`./run.sh`, or by stage: `setup inputs check screen`. `overlay.patch` goes on a copy of v0.5.35, after
`../blood-induction/capture.patch`; `budget.py` prints the census. Raw rows and `score.py`'s output are in `results/`.
Every arm passed `blood-induction`'s orbit-word oracle on both inputs, in both builds, and every decode's output was
compared with the shipped arm's.
