# Is ten-thread work dearer because of busy neighbours, or because of the path?

At ten threads the in-memory reader of 0.5.42 takes 17% to 22% more processor time than at four, for the same blocks. This asks whether any decode would pay that beside as many busy processors, or whether the ten-thread pool does something the
four-thread one does not. It changes nothing that ships.

**Status:** designed, and rehearsed end to end on a four-processor VM whose times decide nothing. Nothing here has been timed on the i9.

## The successor, as registered

- **Prior evidence.** The [service-cost run](../service-cost-transfer/README.md): at 4 threads streaming and the in-memory reader take the same processor time (x4 835 ms each) with 4.8 processors busy. At ten, streaming keeps about 6 busy and takes 2% more than
  at four, and the in-memory reader keeps 9.5 busy and takes 17% to 22% more. The growth is largest in wiring, spelling and the driver.
- **Defect.** The number of busy processors and the path change together there, so neither can be named. A line through streaming's cells predicts memory at ten threads 12% to 15% too cheap.
- **Mechanism, which can be false.** The rise belongs to the machine: cores that share a clock, a cache and memory slow each other, whoever's work they do. Then four threads beside another, unrelated four-thread decode pay it too.
- **Exposed gain.** None by itself. If the path is the cause, the in-memory reader has up to about 145 ms of processor time on x4 that its four-thread form does not pay, or about 15 ms of a 103 ms wall at 9.5 busy. That is a ceiling.
  If neighbours are, no change to the pool's scheduling recovers it, and only work that touches memory less will.
- **Reassessment.** Work began 1 January 2027, 19:20 UTC. At 60 minutes: is it rehearsed and in review. At 90: if it is not fit to queue, cut it to the in-memory contract.

## What is timed

0.5.42 unmodified, with the service-cost run's [driver](../service-cost-transfer/driver.rs), which reads the process's own processor time. Files: x4, and c04 from the December dump, which has no refused block.

| arm | the decode | its neighbours |
|---|---|---|
| `four` | 4 threads on processors 0-4 | none |
| `four, idle cores open` | 4 threads, not pinned | none: does pinning change the work? |
| `four beside spinning` | as `four` | 5 empty loops on processors 5-9: a busy clock, and no memory |
| `four beside a decode` | as `four` | a separate process decoding the same file in memory on 4 threads, on processors 5-9 |
| `ten` | 10 threads on processors 0-9 | none |
| `ten, unpinned` | 10 threads, not pinned | none |

Two four-thread decodes keep 9.6 processors busy between them where one ten-thread decode keeps 9.5, and each pool may hold 16 blocks ahead and more where the other holds 40. Processors 0-9 are the ten cores, one thread each. Streaming and
`decode_parallel` have `four`, `four beside a decode` and `ten`, reported and never judged. Their neighbour is the in-memory reader too. Eight rounds, in a rotating and then reversed order.

## What the run decides

Written before any timing on the i9 ([plan.json](plan.json), [score.py](score.py)). Judged on the in-memory reader, on x4 and c04. *The rise* is `ten` over `four`, in processor time. An arm's share of it is its own rise over that one. Intervals are 95%, from resampled rounds.

1. **VOID** if an output differs, a neighbour ended or kept under 90% of its processors busy, or leaving the idle cores open changes the work by more than 3%.
2. **NOT REPRODUCED** if the rise is not above 5% with its interval.
3. **NEIGHBOURS** if `four beside a decode` has at least two thirds of the rise with its interval.
4. **THE PATH** if it has at most one third with its interval.
5. **BOTH, OR NOT TOLD APART** otherwise. If the two files do not agree, the verdict says so and names each.

`four beside spinning` shows how much of a rise comes with busy cores that touch no memory, mostly the clock. It is described, and decides nothing.

No outcome changes production, the service-cost verdict or any frozen prediction. NEIGHBOURS would let the next revision price work by what the rest of the machine is doing, which is still to be tested on other contracts.

## Limits

One machine, one release, Wikidata only. A neighbour decoding the same file reads its own copy of it, so the two share no input pages, where a ten-thread pool shares one. NEIGHBOURS would not say which shared thing is short: clock, cache or memory.

## Running it

`just bench-busy-neighbours-i9`, about 12 minutes. `python3 -B validate.py` is its dry run.
