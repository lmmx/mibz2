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

## Round 1 outcome and round 2, frozen before the held-out corpora were built

**P1 missed.** The model gives 2.38 B a byte on x1 (floor was 3) and 8.1 on distinct blocks
(inside 7 to 11). **P2 is not decided by its arm**: a reused 900 KB buffer brings in as many new
lines as a fresh one, so it does not remove the output stream. H is not supported; eviction arms
are not run.

**What the model showed instead.** On distinct blocks 85% of last-level read misses are in
`room_segments`, the fallback walk. x1 has no full block on that route. In the 1,200-block corpus
21 full blocks (2.22% of bytes) are refused by `OpenCells::cap` at m/n 0.270 to 0.302, against a
cap of 0.27 n set in November. Forced through Open they cost 49.2 ms against 123.6 (0.31 to 0.52
each), 3.5% of the corpus's block work on one VM core. These 21 blocks chose the hypothesis, so
they do not test it.

**Round 2 question.** At what m/n does the 0.5.35 Open stop beating `Segmented`?

| | prediction | falsified if |
|---|---|---|
| R1 | blocks of other corpora (source code, documentation, JSON) with m/n in 0.27 to 0.33: Open at most 0.75 of `Segmented`, block by block median | median over 0.90 |
| R2 | break-even lies above m/n 0.36 | any band at or below 0.36 has median at or above 1 |
| R3 | the later 2,332 blocks of the distinct corpus: refused full blocks 1 to 3% of bytes, Open at most 0.55 on their sum | sum ratio over 0.75 |
| R4 | `text` never gets slower than 1.01 at a cap chosen below its lowest m/n | it does |

**Rule for the new cap.** The largest multiple of 0.01 n at or below which every 0.02-wide band
with at least five held-out blocks has a median ratio at most 0.90. Bands from Wikidata do not
vote.
