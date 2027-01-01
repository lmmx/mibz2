claim: decoder-composition--stream-critpath
by: claude-code
outcome: done
evidence: `evidence` branch at 49eba2b978253bd0a9c66a98e73e6ccd33a614ac, bench-stream-critpath-i9/20270101T113304Z-3296d63a8804-batch-0001.tar.gz (sha256 cb6968e481a83ad6986b61dd4e52074e5465e9e5e4fed34e3a30d802eaa42529); PR #4233 at 3296d63a88043ac4aedf594cb8c2106e698264b1 (candidate 3eaa17ed17aa89d7811fdbe40ef11064ca636e23); registration digest e66ba1ecf7d2a8f1cb7bf3b612493b2f6a0330fb80de4f1febf6ac706b4352b3; independent review 6582824384; scorer output research/composition-probes/stream-critpath/readback/verdict.json

# The chunk-indexed streaming reader against 0.5.42 on the i9: LOSS

**What was asked:** qualify #4233 once on the i9, with peak RSS in the verdict and the generated pattern file included, and release 0.5.43 only on a valid PASS.

**What I found:** LOSS, on one cell. `pattern-gen` at 10 threads is 9.4% slower, 1.0937 [1.0821, 1.1053], in both code layouts (1.096 and 1.091). The frozen limit is 5%. Policy rule 3 would not have admitted it either: a loss of 5 to 10% needs a primary gain of at least twice its size, 18.7% here, and Wikidata gained 14.7%. Both batches completed (1,286 s of the 2,400 s budget), the bundle verified, and there was no overrun.

Pooled wall time, candidate over 0.5.42, 60 paired rounds in each of two layouts. Peak RSS is the scorer's figure, 0.5.42 to candidate.

| file | 10 threads | 2 threads | peak RSS at 10 threads |
|---|---|---|---|
| wikidata | 0.853 [0.835, 0.872] | 1.002 [0.970, 1.036] | +12.2 MiB, +34.3% |
| wikidata-x4 | 0.873 [0.862, 0.884] | 0.997 [0.993, 1.000] | +9.7 MiB, +21.8% |
| text | 0.842 [0.831, 0.853] | 1.002 [0.994, 1.011] | +6.1 MiB, +10.8% |
| records | 0.860 [0.848, 0.871] | 1.002 [0.996, 1.007] | +0.1 MiB, +0.5% |
| random | 0.870 [0.865, 0.876] | 0.996 [0.989, 1.002] | +2.4 MiB, +10.5% |
| runs | 0.754 [0.744, 0.764] | 0.997 [0.969, 1.025] | +0.3 MiB, +3.3% |
| onebyte | 0.690 [0.680, 0.699] | 0.996 [0.987, 1.005] | -2.8 MiB, -16.7% |
| pattern (six blocks) | 0.993 [0.983, 1.003] | 1.005 [0.997, 1.014] | -0.9 MiB, -2.1% |
| **pattern-gen (44 blocks)** | **1.094 [1.082, 1.105]** | 1.018 [0.987, 1.050] | +34.2 MiB, +65.6% |

Memory at 2 threads grew by at most 0.3 MiB. The memory rule did not fail: every growth above 10% was under 64 MiB with Wikidata at least 5% faster. Text's last byte was 3.2% earlier.

**Against the forecast (unchanged, #4233's `FORECAST.md`):** Wikidata took 33.9 ms, 6.19 GB/s, against 26.5 to 29.5 ms (7.1 to 7.9 GB/s). The fourfold file took 122.6 ms, 6.84 GB/s, against 95 to 106 ms. Both missed. CPU time rose from 236 to 259 ms where a fall to 215 to 228 was forecast, so the speed came from keeping more cores busy (6.1 to 7.6 on average), not from less work. Memory on Wikidata was forecast to grow at most 10% and grew 34%.

**Why `pattern-gen` loses:** this file does not gain from more cores. 0.5.42 takes 24.0 ms at 2 threads and 25.4 ms at 10, while CPU time goes from 53 to 138 ms. The new reader keeps 8.5 cores busy instead of 5.4, and CPU time reaches 236 ms for the same output. The in-memory reader, which also fills the cores, shows the same: 28.2 ms and 238 ms of CPU. On the six-block `pattern` file, where neither reader can decode more than six blocks at once, the two take the same wall and CPU time. So the loss appears to follow from the number of blocks decoded at once. Shared cache or memory bandwidth is the likely limit, which this run did not measure. Four-core VMs did not settle it: one read 9.7% slower with an interval that included 1, the other 9% faster.

**What changed:** the queue row is retired. #4233 stays unmerged at its pin, with its forecast, scorer and samples. 0.5.43's worker-count sweep (#4236) is closed unrun. No release follows.

**What's next:** the smallest distinct rescue is to limit how many blocks are decoded at once when more workers stop raising throughput, decided from a property of the blocks or from observed progress, never from the file. It should bring down this file's memory too. It is a new candidate that needs its own forecast, review and registration; this result is not rerun or waived. It would not reach 8 GB/s: that needs less CPU per block.

**Caveats:** one machine, one attempt. The cause above is an inference from CPU time and thread counts, not from cache counters.

**Incidents:** none
