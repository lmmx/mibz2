# Beside other cores, does a decode pay for lost cache space or for memory traffic?

In 0.5.42 the in-memory pool on five cores takes 14% to 19% more processor time when a separate process decodes on the other five, and none when they only spin ([busy-neighbours](../busy-neighbours/README.md)). What the cores share beyond a clock is the 20 MB cache and the memory behind it. This asks which of the two the cost is in.
It changes nothing that ships.

**Status:** designed, and rehearsed end to end on a four-processor VM with made-up counts. Nothing here has been timed on the i9. The first scoring was reviewed as not fit to queue, because it could credit the cache with what the holders' own traffic did. This is the corrected one.

## The successor, as registered

- **Prior evidence.** The busy-neighbours run: a separate decode gives 85% of the rise that five more cores give. For an older decoder, whose tables were larger, the [October scaling study](../../../docs/journal/2026-10-28-workstation-scaling.md) found cache space first and queueing at memory after it, by counters and block sizes and not by loading each on purpose.
- **Defect.** "Cache or memory" is two causes with different remedies. A smaller working set helps with the first, and fewer bytes moved with the second.
- **Mechanism, which can be false.** The cost is lost space in the shared cache. Then neighbours that hold cache and move almost nothing from memory reproduce the rise, and neighbours that move as much memory and leave the cache alone do not.
- **Exposed gain.** None by itself. It says which kind of reduction is worth building, under a ceiling of about 14 ms of x4's 103 ms wall at ten threads.
- **Reassessment.** Work began 1 January 2027, 21:37 UTC. At 60 minutes: can synthetic neighbours be shown, with counters, to load the one and not the other. The i9's counters have to answer that, so the run checks it and says NOT SEPARATED if they do not. At 90: in review, or cut to x4.

The idea of two such neighbours is from Eklov, Nikoleris, Black-Schaffer and Hagersten's Cache Pirating (2011) and Bandwidth Bandit (2013). These are simpler ones of our own.

## What is timed

0.5.42 unmodified, with [a driver](driver.rs). The measured process is always the in-memory pool asked for 5 threads on processors 0-4, which gives 4 workers and the caller. Its neighbour is one process with five threads on processors 5-9. Files: x4, and c04 from the December dump.

| arm | the neighbour |
|---|---|
| `alone` | none |
| `decode` | the same decode, in its own process |
| `hold 1`, `4`, `8`, `12`, `16` | five threads that read one shared buffer of that many MiB over and over, as fast as they can, each page's lines out of order |
| `move 5`, `10`, `20`, `30` | five threads that move that many GB/s between them: reads with non-temporal prefetches in a scrambled order, and half as many bytes of non-temporal stores, over 1.4 GB |

`hold 1` loads the cache's own traffic as the larger ones do and takes little space, so it shows what the reading costs by itself. Each timed call records the process's processor time, its demand loads that missed the shared cache, what the whole machine read from and wrote to memory, and the shared-cache misses on the neighbour's processors (LONGEST_LAT_CACHE.MISS). Before each measured process starts, the machine's
traffic is read for 200 ms with only the neighbour running.

Intel says that last count leaves some misses out. So each round first runs a holder of 64 MiB, which the cache cannot hold, by itself, and compares its count with what the memory controller read. The holders' counts are divided by the share seen. Eight rounds, in a rotating and then reversed order.

## What the run decides

Written before any timing on the i9 ([plan.json](plan.json), [score.py](score.py)). *The rise* is an arm's processor time over `alone`'s. Intervals are 95%, from resampled rounds.

- **Holding** is the rise the `hold` arms give where the measured decode has as many shared-cache misses as it has beside `decode`, over the rise beside `decode`.
- **Moving** is the rise the `move` arms give where the whole machine moves as many GB/s as it does with `decode`, over the same rise.

Both are read off straight lines between the arms, and neither is carried beyond the last one. The report names the arms on either side. Each neighbour may also load the other resource a little, and these **leaks** are measured at the same two points:

- *reading:* `hold 1`'s rise over the decode's, which is what reading the cache costs without taking much of it;
- *refetching:* what the holders read back from memory while the decode runs, over the traffic the decode adds;
- *taking:* the misses the movers add, over those the decode adds.

**The cache's share** is holding, less reading, less refetching times moving. **The traffic's share** is moving, less taking times holding. All of it is done in the same resampled rounds. Each subtracts with the other half as measured, which is never the smaller value, so both lean towards not telling the two apart.

1. **VOID** if an output differs, a decode is given another decoder than the pool, a neighbour ends or keeps fewer than 4.2 processors busy, a counter is missing or did not count all the time, or the holders' miss count sees under half of what the 64 MiB holder reads.
2. **NOT REPRODUCED** if the rise beside `decode` is not above 5% with its interval.
3. **NOT SEPARATED**, naming the half, if a leak is too large to subtract or the arms fall short. For the cache: reading or refetching may be over a third, the holders may move over 2 GB/s before the decode starts, or no holder gives as many misses as the decode. For traffic: taking may be over a third, or the movers move too little.
4. **CACHE SPACE** or **TRAFFIC** if that share is at least two thirds with its interval. **EITHER IS ENOUGH** if both are.
5. **NEITHER ALONE** if both are at most one third with their intervals.
6. **NOT TOLD APART** otherwise. If the two files do not agree, the verdict says so and names each.

No outcome changes production, an earlier verdict or a frozen prediction. CACHE SPACE would point the next work at the size of a block's live tables, and TRAFFIC at the bytes each stage reads and writes.

## Limits

- One machine, one release, Wikidata only, and five cores beside five. At ten threads the pool is one process.
- CACHE SPACE does not mean memory is not involved: a decode that loses cache goes to memory more. It means that the loss of space is enough to bring that about without anyone else's traffic.
- The measured decode's misses are counted for demand loads only. A prefetch that misses is not seen, and a load that finds its line already on the way counts as neither hit nor miss, so the match is on a part of what is lost.
- The traffic is matched on the whole machine's. Beside a decode part of it is the measured decode's own extra misses, so the movers are asked for somewhat more than a neighbouring decode moves, which favours TRAFFIC. So does a straight line between two doses, because queueing gets steeper as it grows.
- Refetching leaves out the measured decode's own added misses, which are a proper part of losing cache. The report also gives the whole machine's added traffic at the holders' match, which includes them.
- The movers' mix of two bytes read to one written is fixed, near what older counts of the decoder gave, and is not fitted to this one.

## Running it

`just bench-cache-or-traffic-i9`, about 10 minutes. `python3 -B validate.py` is its dry run. The machine's memory counters need `/proc/sys/kernel/perf_event_paranoid` at 0 or below, which the busy-neighbours run recorded.
