# What do the in-memory pool's idle threads wait for at ten threads?

#4243's candidate does about 11% less work than 0.5.42 at ten threads and finishes no sooner. This counts what its threads wait for, and changes nothing that ships.

**Status:** designed, and rehearsed twice end to end on a four-processor VM whose times decide nothing (ten threads share four processors there, and its verdict was VOID). Nothing here has been timed on the i9.

## The successor, as registered

- **Prior evidence.** In [#4243](https://github.com/lmmx/mibz2/pull/4243)'s i9 run, on x4 through the lent in-memory reader, with the benchmark's own reading of the file taken out:
  0.5.42 decodes in 105.5 ms with 9.36 processors busy, and the candidate (c72a380f) in 104.8 ms with 8.39 busy. At two threads both keep 3.00 busy, and the candidate's saving reaches the wall.
- **Defect.** At ten threads about one processor's worth of the saving becomes idle time. Processor time and a wall cannot say which wait it goes to.
- **Mechanism, which can be false.** One wait holds more than half of the added idle time. The likeliest is the window: a thread may not start a block more than four blocks a worker ahead of the one the caller
  must hand over next, so a slow block at the front stops everyone. The others are the 32 MiB limit on unread bytes, the caller waiting for its next block, the pool's lock, the candidate's wait for the
  parallel search, and threads starting and ending.
- **Exposed gain.** At most the added idle time over ten threads, about 10 ms of 105 on x4. That is a ceiling and not a forecast: removing a wait may only move it to another.
- **Reassessment.** Work began 1 January 2027, 16:43 UTC. At 60 minutes: is it rehearsed, can the scorer fail, and is it in review. At 90: if it is not fit to queue, cut it to x4 with hashing.
  After the run: if no single wait holds half, this stops, and the next question is the blocks' order and size.

## How it is measured

[instrument.py](instrument.py) patches `src/pooled/par_fused.rs` in a tree of each build. Each edit must match exactly once. A thread records a span, with its processor time, for each block it decodes and each wait, and
a wait takes its name from the condition that caused it. What a span does not cover is reported as `start`, `end` or `between`, so that **each thread's time adds up to the call's wall**, and the scorer
refuses a call where it does not. A wait nested in a decode is the wait's.

The reader is made with the numbers the public one picks at ten threads, nine workers and a caller that also decodes. `hash` hashes each byte on the calling thread, as the qualification does. `ends` reads nothing.
With hashing the caller has less time for blocks, so the two can differ in what they wait for.

Counting a wait does not show that removing it helps. So levers change one limit at a time and the wall is compared:

| lever | tests |
|---|---|
| `window x2`, `window x4` | the window. More blocks are held in memory, so this is a test and not a proposal |
| `cap x4` | the limit on unread bytes |
| `caller apart` | the caller waiting: ten workers, and a caller that never decodes |
| `unrecorded` | what the recording itself costs |
| `two workers` | the same builds where no idling is expected (reported, not judged) |

Two files (x4, 839 MB, and c05), both sinks, both builds: 56 cells, each one process making an untimed call and then four timed ones, for eight rounds in a rotating and then reversed order.

## What the run decides

Written before any timing on the i9 ([plan.json](plan.json), [score.py](score.py)). It is judged on x4 with `hash` alone, the case #4243 was judged on. The other three are reported. Intervals are 95%, from resampled rounds.
Idle time is a thread's time that was not processor time inside a decode or the hash, added over the ten threads.

1. **VOID** if the recording moves either build's wall by more than 2%, an output differs, or a thread's time does not add up.
2. **NOT REPRODUCED** if the candidate's added idle time is not above zero.
3. **NO SINGLE WAIT** if no reason's share of the added idle time is above half with its interval.
4. **NAMED** otherwise. *Its lever gives the time back* if a lever for that wait saves the candidate at least half of (the wait's added time over ten threads), with its interval. If not, *no lever gives the time back*:
   the wait is where the time shows, and not why it is lost. The lock, the search, and threads starting and ending have no lever here, so they can be named and not confirmed.

No outcome changes production, #4243's verdict or any frozen prediction. A window or limit that pays would need its own design, with its memory counted, and its own qualification.

## Limits

One machine, two builds, Wikidata only, the lent in-memory reader only. Time between spans includes the threads' own bookkeeping as well as being off the processor, and the two are not told apart.
A decode's stalls on memory are processor time here, so this says nothing of them.

## Running it

`just bench-wait-reasons-i9`, about 15 minutes. `python3 -B validate.py` is its dry run.
