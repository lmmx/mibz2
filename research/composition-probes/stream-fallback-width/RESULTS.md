# Results, 1 January 2027, 12:37 to 12:53 UTC

A 4-CPU cloud VM (Xeon, 2.8 GHz, 33 MiB L3 shared with other tenants). No i9 run. `README.md` holds the test as frozen before its measurements.

## 1. The cause on this VM is memory traffic

0.5.42, 12 interleaved rounds, medians; raw samples in `samples/interference.jsonl`. Ratios are user CPU over the `spin` arm of the same round.

| file | `cap` (reads 8 MiB a core) | `write` (streams 64 MiB a core) | 4 threads' added user CPU | 4 threads' added system CPU |
|---|---|---|---|---|
| pattern-gen | 1.06x | **2.10x**, above 1.20 in 10 of 12 | +62.7 ms | +12.3 ms |
| text | 0.93x | 1.57x, 10 of 12 | +14.3 ms | +12.9 ms |
| random | 1.08x | 1.38x, 9 of 12 | +2.3 ms | +10.3 ms |
| Wikidata | 0.91x | 1.23x, 6 of 12 | +33.9 ms | +18.6 ms |

Both parts of the rule hold, the first exactly at its 10 of 12 bar. Streaming writes on the other cores slow the pattern file most. Reads that only occupy cache hardly do, and 84% of its added CPU at 4 threads is user time, so page faults and unmapping are not the main cause. The VM is noisy: `spin` alone costs 1.15x to 1.48x over idle cores.

This does not measure the i9. It agrees with the i9 thread curve in `README.md`, flat from 2 threads.

## 2. Where the traffic comes from

Every one of `pattern-gen`'s 44 blocks has about one run record in 125 rows. The open kernel refuses blocks below one in 64, so they go to `Segmented`, which writes a table of four bytes a row: 3.6 MB for a 900 kB block, more than the block's own output. [The 30 November crossover note](../../../docs/notebook/2026-11-30-explore-post-lanes-crossover/README.md) had already found the open kernel about 6x faster than `Segmented` on such blocks with one thread, and a shape on which it was 3.6x slower, which is why the floor stayed.

## 3. Two remedies. Only the second was tried

- **Limit how many such blocks decode at once.** Not built and not timed here. It belongs to the separate rescue of #4233. What this record offers it: on the i9, 0.5.42 gains nothing on this file beyond 2 threads, and `text` does gain up to about 8, so a limit that treats every block outside the open kernel alike would cost `text`. The two differ in run density, about 0.008 records a row against 0.19 to 0.27.
- **Send the blocks to the open kernel.** A prototype on #4233's candidate admits a block below the floor when it has at most 64 retained rows and 64 strips. Eight paired rounds at 4 threads, before any forecast was written and without raw samples kept:

| file | against | wall | CPU | peak RSS, MiB |
|---|---|---|---|---|
| pattern-gen | 0.5.42 | 0.197 [0.183, 0.213] | 0.204 | 29.2 to 20.4 |
| pattern-gen | #4233 | 0.222 [0.214, 0.230] | 0.190 | 37.3 to 22.1 |
| pattern, six blocks | #4233 | 0.336 [0.306, 0.369] | 0.331 | 31.2 to 14.2 |
| onebyte | #4233 | 0.934 [0.907, 0.961] | 0.955 | 14.2 to 14.2 |
| runs | #4233 | 0.889 [0.769, 1.029] | 0.975 | 14.2 to 14.2 |

This is an exploratory reading, not a qualification. The route works on the block alone, so it does not depend on #4233's reader.

## 4. The shapes that go wrong

`shapes.py` makes repeated words, alternations, Fibonacci words and near-repeats. With the row and strip limits alone, 241 of 349 blocks were admitted and took 73.7 ms against `Segmented`'s 519.4 in total, but a few were slower: 2.55x on a block of 644,555 rows with 5 retained rows and 8 strips (6.3 against 2.5 ms), and 1.73x on one of 228,056. So a limit on rows and strips is not a safe gate by itself. In these blocks two nodes take turns to shave a narrow width off each other, which can cost close to a step a row.

`prototype.patch` adds a check that runs the elimination on widths alone and refuses a block past one step for 256 rows. On 800 new inputs (929 blocks, least of three readings, one of them with the order reversed), the blocks inside the row and strip limits took 503 ms against 1,360. Their worst ratio on a full block fell to 1.62x. Blocks outside the limits, which run the same code in both columns, reach 1.67x on this VM, so these readings cannot show whether any slow shape is left. That needs a count of steps or instructions, which is next.

`samples/shapes-*.tsv` columns: file, route label, rows, records a row, the route's ms, `Segmented`'s ms, estimated retained rows, strips, and a bound the probe prints. The label predates this admission and calls these blocks `RunsNotOpen` whichever kernel took them. The probe checks every output byte for byte.
