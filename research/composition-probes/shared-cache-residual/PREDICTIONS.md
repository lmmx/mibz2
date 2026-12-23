# Predictions, frozen before any simulation or timing in this investigation

Source: v0.5.35 decoder at `0164e72d`. Input evidence read first, all from the i9 bundles
`direct-prefault-128k-i9/run-20261222T203020Z` and `decode-into/run-20261223T021718Z` and the
stage counters in `research/cost-map/results/i9-prices.json`.

**Observed, not explained by the cost map.**
- `LONGEST_LAT_CACHE.MISS` on the plain direct route: 78.2 M a call on Wikidata x4 (5.96 B a
  decoded byte), 127.0 M on 1,200 distinct blocks (9.53 B). The output is 1 B a byte.
- The same stage on the same units costs more cycles on the direct route than on the recycled
  one: wiring 2.21 to 3.76 a row, induction 86.7 to 97.6 a step, chase 6.81 to 7.82 a row.
  None of these stages writes the output.

**Hypothesis H.** The finished output is a stream of lines that will not be read again. In a
20 MB L3 shared by ten workers it evicts each worker's construction scratch, which the next
block then fetches again. The cost is billed to the stages that touch the scratch.

| | prediction | falsified if |
|---|---|---|
| P1 | cache model, one worker, last level 2 MB (a tenth of the i9's), direct route: 4 to 7 B of misses a byte on Wikidata x1 blocks, 7 to 11 on distinct blocks | under 3 on x1 |
| P2 | same model, the destination replaced by one reused block buffer: misses outside the emitter fall by at least half | they fall by under a quarter |
| P3 | native VM, one worker, L2 (2 MB) standing in for the share: evicting each finished tile makes planning (everything but the emitter) at least 5% faster | under 2% |
| P4 | native VM, four workers, fresh `decode_parallel`: evicting finished tiles gives call time at most 0.97 | interval includes 1 |

**Stop rule.** If P2 is falsified the output stream is not the evictor: H is rejected and the
misses are the scratch's own. If P2 holds and P3 and P4 both fail, the misses are real but
overlapped, and no eviction arm goes to the i9.
Budget: this session, VM only. An i9 arm needs its own registration.
