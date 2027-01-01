# What do the in-memory pool's idle threads wait for at ten threads?

#4243's candidate does about 11% less work than 0.5.42 at ten threads and finishes no sooner. This counts what its threads wait for, and changes nothing that ships.

**Status:** ran once on the i9 on 1 January 2027, at 6c982b7a. Verdict: **NAMED, but its lever does not give the time back: a limit on running ahead** (the recording's cost is not shown to be within 2%:
it is 1.4 ms [-0.7, 3.2] of 109 in 0.5.42). What follows the result is the plan as it was reviewed.

## Result

[report](results/report.txt) and [score](results/score.json), from `wait-reasons/run-20270101T185800Z.tar.gz` on `evidence` (sha256 b1173455…). Scored again from the raw rows: the same, to rounding.

**The calling thread is the bottleneck, and what it is doing is the benchmark's hash.** On x4 with hashing the candidate's threads idle 78 ms [65, 89] more than 0.5.42's, summed over ten. 94% [92, 96] of what grew (96% of the net) is workers
stopped at the window, and all but 0.2 ms of that is with the front block *finished and not yet taken*. The caller spends 96.2 of its 104.9 ms hashing. 0.5.42's spends 85.5 of 109.4 hashing and 18 decoding blocks of its own. The candidate's workers
finish sooner, so its caller decodes 3 ms and then only hashes. A thread that reads every byte of 839 MB in 96 ms cannot return it sooner than that.

**When nothing reads the bytes, the saving reaches the wall at ten threads.** These cells were timed and reported as planned, and not judged:

| ten threads | 0.5.42 | candidate | ratio |
|---|---:|---:|---:|
| x4, nothing read | 96.1 ms | 87.9 ms (9.5 GB/s) | 0.915 [0.900, 0.933] |
| c05, nothing read | 65.4 ms | 59.4 ms | 0.908 [0.900, 0.916] |
| x4, hashed | 109.4 ms | 104.9 ms | 0.958 [0.935, 0.979] |
| c05, hashed | 70.1 ms | 67.7 ms | 0.966 [0.952, 0.979] |

**A bigger window makes it worse.** With both limits fourfold, hashed x4 takes 14.1 ms longer in 0.5.42 and 18.6 in the candidate, and the caller's hash itself goes from 86 and 96 ms to 112 in both. More finished blocks wait, so they have probably left the 20 MB
cache by the time they are read. That was not tested. All threads' work under the lever rose from 993 to 1,035 ms and from 869 to 911. On c05 the lever changes nothing in 0.5.42 and costs the candidate 1.4 ms.

**What follows.** As registered this stops, and no scheduling limit changes. It does not change #4243's LOSS, and says nothing of the files that lost there. Two things should be known wherever a ten-thread in-memory time is read:
the harness's hash is in that wall, and near 9 GB/s it is most of it. A successor to #4243 should be timed with a caller that does not read every byte beside one that does, with its output checked outside the clock.

## The successor, as registered

- **Prior evidence.** In [#4243](https://github.com/lmmx/mibz2/pull/4243)'s i9 run, on x4 through the lent in-memory reader, with the benchmark's own reading of the file taken out:
  0.5.42 decodes in 105.5 ms with 9.36 processors busy, and the candidate (c72a380f) in 104.8 ms with 8.39 busy. At two threads both keep 3.00 busy, and the candidate's saving reaches the wall.
- **Defect.** At ten threads about one processor's worth of the saving becomes idle time. Processor time and a wall cannot say which wait it goes to.
- **Mechanism, which can be false.** One reason holds more than half of the added idle time. The likeliest is a limit on running ahead. A thread may not start a block more than four blocks a worker (here 40)
  ahead of the next one to be handed over, nor while 32 MiB of finished blocks are unread, so one late block or a busy caller stops everyone. The others are the caller waiting for its next block,
  the pool's lock, starting up and the search for blocks, and ending.
- **Exposed gain.** At most the added idle time over ten threads, about 10 ms of 105 on x4. That is a ceiling and not a forecast: removing a wait may only move it to another.
- **Reassessment.** Work began 1 January 2027, 16:43 UTC. At 60 minutes: is it rehearsed, can the scorer fail, and is it in review. At 90: if it is not fit to queue, cut it to x4 with hashing.
  After the run: if no single reason holds half, this stops, and the next question is the blocks' order and size.
  **At 60 minutes:** rehearsed, and reviewed once as [not fit to queue](https://github.com/lmmx/mibz2/pull/4257#pullrequestreview-6584899416). With the limits forced to bind, lifting one moved the wait to
  the other; the scorer could name the wrong reason; and its check that time adds up could not fail. All are corrected here.

## How it is measured

[instrument.py](instrument.py) patches `src/pooled/par_fused.rs` in a tree of each build. Each edit must match exactly once. A thread records a span for each block it decodes, with its processor time, and for each wait.
It keeps its own spans, so closing one takes no lock. What a span does not cover is `start`, `end` or `between`. A wait nested in a decode is the wait's. The scorer refuses a call unless all its threads are there, no time is
counted twice, and the blocks decoded in the pool are the file's (1,724 for x4 and 462 for c05), so a hand-over to another decoder cannot be scored.

**A limit's name is the limit that stopped the thread, and not always the cause.** So it is recorded with the state of the front block, the next one to be handed over, when the wait began. If that was *unfinished*, a slow
block is holding everyone. If it was *unread*, the caller is: it is hashing, or decoding a block of its own. This is reported and never judged.

The reader is made with the numbers the public one picks at ten threads, nine workers and a caller that also decodes. `hash` hashes each byte on the calling thread, as the qualification does. `ends` reads nothing.

**Reasons, as they are judged** ([plan.json](plan.json), `reasons`):

| reason | its parts |
|---|---|
| a limit on running ahead | both limits, with the front block unfinished or unread |
| starting and the search | time before a thread's first span, and the candidate's wait for its search. 0.5.42 searches before its workers begin and the candidate's workers wait for it, so apart they would differ when nothing had changed |
| the caller's next block | the caller, when it has nothing to decode and its next block is not ready |
| the lock | the pool's lock |
| a block under way, off the processor | a decode's or the hash's time that was not processor time |
| between spans, ending | what is left |

Counting a wait does not show that removing it helps. So levers change a limit and the wall is compared:

| lever | use |
|---|---|
| `both limits x4` | the test of *a limit on running ahead*. More blocks are held in memory, so it is a test and not a proposal |
| `window x4`, `unread bytes x4` | reported: which of the two binds |
| `unrecorded` | what the recording itself costs. The lock's first attempt without waiting stays in, so its cost is not in this |
| `two workers` | reported: the same builds where little idling is expected |

On x4 as shipped only the window should bind: its blocks average 487 kB, and no 40 in a row within one of its four copies hold more than 22.3 MiB. On c05, 10 of 423 such runs pass 32 MiB.
With the window at 160 blocks the other limit can bind on x4 too, so the test raises both (the counts are the [second review](https://github.com/lmmx/mibz2/pull/4257#pullrequestreview-6584992317)'s).

The report also gives the waits on the limits that are left under each lever, which shows whether it removed them. No other reason has a lever: none was found that shortens the caller's wait and keeps ten threads.

Two files (x4, 839 MB, and c05), both sinks, both builds: 48 cells, each one process making an untimed call and then four timed ones, for eight rounds in a rotating and then reversed order.

## What the run decides

Written before any timing on the i9 ([plan.json](plan.json), [score.py](score.py)). It is judged on x4 with `hash` alone, the case #4243 was judged on. The other three are reported. Intervals are 95%, from resampled rounds.
Idle time is a thread's time that was not processor time inside a decode or the hash, added over the ten threads.

1. **VOID** if the recording moves either build's wall by more than 2% with its interval, an output differs, or a call is refused as above. If the interval only crosses 2% the verdict stands and says so.
2. **NOT REPRODUCED** if the candidate's added idle time is not above zero with its interval.
3. **NO SINGLE WAIT** if no reason's share is above half with its interval. A share is of the growth of the reasons that grew, so one that fell cannot lift another past the whole, and two cannot both pass.
4. **NAMED** otherwise. *Its lever gives the time back* if the lever saves the candidate more wall than it saves 0.5.42, by at least half of (the added time over ten threads), with its interval. A gain common to both builds
   is not the added time, and is reported apart. If it falls short, *its lever does not*: the wait is where the time shows, and not why it is lost. A reason with no lever is *named, with no lever here to test it*.

No outcome changes production, #4243's verdict or any frozen prediction. A limit that pays would need its own design, with its memory counted, and its own qualification.

## Limits

One machine, two builds, Wikidata only, the lent in-memory reader only. Time between spans includes the threads' own bookkeeping as well as being off the processor, and the two are not told apart.
A decode's stalls on memory are processor time here, so this says nothing of them.

## Running it

`just bench-wait-reasons-i9`, about 15 minutes. `python3 -B validate.py` is its dry run.
