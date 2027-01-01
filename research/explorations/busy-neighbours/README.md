# Is ten-thread work dearer because of busy neighbours, or because of the path?

In 0.5.42 the in-memory reader's whole-block pool takes 20% to 27% more processor time at ten threads than at two, for the same blocks. This asks whether the same pool, kept small, would pay that beside other busy processors, or whether it
comes with being one large pool. It changes nothing that ships.

**Status:** designed, and rehearsed end to end on a four-processor VM whose times decide nothing. Nothing here has been timed on the i9. The first version was reviewed as not fit to queue, because its four-thread and ten-thread arms were two different decoders. This is the corrected one.

## The successor, as registered

- **Prior evidence.** The [service-cost run](../service-cost-transfer/README.md): the pool takes 819 ms of processor time on x4 at two threads with 3.0 processors busy, and 980 ms at ten with 9.5. On c04 it takes 521 and 664 ms. At two it has two workers and the caller, and at ten nine and the caller.
- **Defect.** The number of busy processors and the size of the pool change together there, so neither can be named. That run's four-thread in-memory cell does not help: 0.5.42 gives four threads to the streaming decoder, so it compares
  two decoders and not two loads.
- **Mechanism, which can be false.** The rise belongs to the machine: cores that share a clock, a cache and memory slow each other, whoever's work they do. Then the pool on five cores pays it too, beside another, unrelated pool on the other five.
- **Exposed gain.** None by itself. If the large pool is the cause, what there is to recover is at most the rise this run measures between five cores and ten. Between two threads and ten it is 161 ms of processor time on x4, or about 17 ms of a 103 ms wall at 9.5 busy, and from five cores it should be less.
  If neighbours are, no change to the pool's scheduling recovers it, and only work that touches memory less will.
- **Reassessment.** Work began 1 January 2027, 19:20 UTC. At 60 minutes: is it rehearsed and in review. At 90: if it is not fit to queue, cut it to the in-memory contract. It was not fit, and is cut to that.

## What is timed

0.5.42 unmodified, with [a driver](driver.rs) that reads the process's own processor time and says which decoder the release's dispatch chose. Files: x4, and c04 from the December dump, which has no refused block. The caller reads one byte a cache line.

| arm | the decode | the decoder it gets | its neighbours |
|---|---|---|---|
| `five` | 5 threads on processors 0-4 | pool, 4 workers and the caller | none |
| `five beside spinning` | as `five` | the same | 5 empty loops on processors 5-9: a busy clock, and no memory |
| `five beside a decode` | as `five` | the same | a separate process decoding the same file as `five` does, on processors 5-9 |
| `ten` | 10 threads on processors 0-9 | pool, 9 workers and the caller | none |
| `ten, unpinned` | 10 threads, not pinned | the same as `ten` | none: does pinning change the work? |
| `four` | 4 threads on processors 0-4 | the streaming decoder | none. Reported, never judged |
| `four beside a decode` | as `four` | the same | as `five beside a decode`. Reported, never judged |

Processors 0-9 are the ten cores, one thread each. Five threads have to be pinned to exactly five cores to be given the pool. `four` against `five` shows what changing the decoder costs on the same cores. Eight rounds, in a rotating and then reversed order.

## What the run decides

Written before any timing on the i9 ([plan.json](plan.json), [score.py](score.py)). Judged on x4 and c04. *The rise* is `ten` over `five`, in processor time. An arm's share of it is its own rise over that one. Intervals are 95%, from resampled rounds.

1. **VOID** if an output differs, an arm or a neighbour is given another decoder than the table's, a neighbour ended or kept under 90% of its expected processors busy (5 spinning, 4.7 decoding), or `ten, unpinned` differs from `ten` by more than 3% with its interval.
2. **NOT REPRODUCED** if the rise is not above 5% with its interval.
3. **NEIGHBOURS** if `five beside a decode` has at least two thirds of the rise with its interval.
4. **THE PATH** if it has at most one third with its interval. This means the large pool as one process: its window, its one caller, and its threads' contention with each other for locks, for page faults and for the process's memory map.
5. **BOTH, OR NOT TOLD APART** otherwise. If the two files do not agree, the verdict says so and names each.

`five beside spinning` shows how much of a rise comes with busy cores that touch no memory, mostly the clock. It is described, and decides nothing.

No outcome changes production, the service-cost verdict or any frozen prediction. NEIGHBOURS would let the next revision price work by what the rest of the machine is doing, which is still to be tested on other contracts.

## Limits

One machine, one release, Wikidata only. A neighbour decoding the same file reads its own copy of it, so the two share no input pages, where a ten-thread pool shares one. Two pools also have two callers and two smaller windows where `ten` has one of each, so together they are not the same load. NEIGHBOURS would not say which shared thing is short: clock, cache or memory.

## Running it

`just bench-busy-neighbours-i9`, about 12 minutes. `python3 -B validate.py` is its dry run.
