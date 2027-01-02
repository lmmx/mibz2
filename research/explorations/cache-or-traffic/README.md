# Beside other cores, does a decode pay for lost cache space or for memory traffic?

In 0.5.42 the in-memory pool on five cores takes 14% to 19% more processor time when a separate process decodes on the other five, and none when they only spin ([busy-neighbours](../busy-neighbours/README.md)). What the cores share beyond a clock is the 20 MB cache and the memory behind it. This asks which of the two the cost is in.
It changes nothing that ships.

**Status:** run on the i9 on 2 January 2027, and **NOT SEPARATED** for either half, on both files. It is not run again. The plan below is as it was frozen before the run.

## Result

[report](results/report.txt), [score](results/score.json), from `cache-or-traffic/run-20270102T011437Z.tar.gz` on `evidence` (sha256 200b8eff…). Scored again from the raw rows: the same.

**The question is not answered, because neither neighbour loaded only what it was meant to.** Both failures are of checks written before the run:

| check, at most a third | x4 | c04 |
|---|---:|---:|
| reading: 1 MiB held, over the decode's rise | **67%** [63, 70] | **54%** [48, 59] |
| refetching: what the holders read back, over the decode's added traffic | 13% [8, 19] | 20% [15, 26] |
| taking: misses the movers add, over those the decode adds | **40%** [38, 42] | **44%** [42, 46] |

As measured, holding gives 115% [109, 121] of the rise on x4 (between 8 and 12 MiB) and 90% [87, 94] on c04, and moving gives 72% [60, 93] and 70% [59, 80] (between 10 and 20 GB/s). With leaks that large those are not shares of anything, and no share of the cost is given to either.

**Three things the run does show.** They were not judged, and come from its own columns:

- **Two decodes side by side move far more than two decodes apart.** One on five cores moves 2.5 GB/s on x4 and 3.0 on c04 when it is alone. With the second beside it the machine moves 24.9 and 27.2 GB/s, and the measured one's shared-cache misses go up 12 and 10 times. So most of the traffic is there *because* the two do not fit in the cache together.
- **Traffic is cheap until the memory is nearly full.** With 15 to 16 GB/s in all the decode takes 2.5% to 2.7% more processor time. With 27 to 28 it takes 11% to 14% more, and with 34, the most the movers reached, 68% to 81%. Two decodes side by side are already on the steep part.
- **There is a third cost: a busy shared cache.** Five cores that read 1 MiB over and over add almost no misses (0.08 million) and at most 0.5 GB/s, and the decode still takes 9.2% [8.7, 9.6] and 10.4% [9.4, 11.1] more. Spinning cores cost nothing in the busy-neighbours run. These readers go as fast as they can, and how much faster than a decode was not recorded, so this does not say that a decode's neighbour costs as much this way.

**What follows.** A smaller set of live tables is the better bet of the two: it acts on the misses, and through them on most of the traffic. Moving fewer bytes helps too, and most when the machine is near its limit. For the model, a price that rises in a straight line with the number of busy cores is the wrong shape, because traffic costs little and then a lot.

**A fault in the check of the holders' count.** The neighbour's miss count came to 1.30 to 1.33 times what the memory controller read, where the plan expected it to fall short. The scorer takes such a ratio as 1, so refetching is overstated by up to about a third. It passed anyway, and no verdict turns on it.

## Next, as a successor

- **Prior evidence.** This run's table, and the traffic of one decode against two.
- **Defect.** The cost of a busy shared cache was measured only at full speed, and a ten-thread decode's own traffic was not measured at all.
- **Mechanism, which can be false.** What a decode pays at ten threads follows from how far its live tables overflow the shared cache. Then the same pool on blocks with smaller tables pays less of the rise, in proportion to what it stops missing, without any synthetic neighbour.
- **Exposed gain.** None by itself. The ceiling is still about 14 ms of x4's 103 ms wall.
- **Reassessment.** At 60 minutes of work: is there a build with a smaller live set whose work is otherwise the same. If not, stop: changing the block size changes the work as well. At 90: in review.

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
