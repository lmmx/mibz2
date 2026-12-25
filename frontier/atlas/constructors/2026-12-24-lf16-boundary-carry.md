# Whole records with one boundary correction in LF16

**STOP on both online constructors.** No new best time or catalogue import. Investigation `permutation-constructor-golf--lf16-boundary-carry`. The product is a full-coordinate, byte-labelled LF table, including disconnected cycles. No visits are eliminated. The #3513 fast dynamic constructor is the matched prior comparator. This is an unpriced primitive under the constructor programme. Its actual #3513 bounded consumer is used throughout.

[Protocol](../../../research/permutation-constructor-probes/lf16-boundary-carry/REGISTER.md) · [pre-implementation charge](../../../research/permutation-constructor-probes/lf16-boundary-carry/PRICE.md) · [proof](../../../research/permutation-constructor-probes/lf16-boundary-carry/EXACT.md) · [timings, intervals and guards](../../../research/permutation-constructor-probes/lf16-boundary-carry/README.md) · [inputs and replay](../../../research/permutation-constructor-probes/lf16-boundary-carry/REPLAY.md)

Source 371555799c7d587f57388020af37941104d6e313. PR history has the freeze at 74b0406ce, price at cccec5414, global implementation at af2fe26cb, second freeze at 1d7b404a5 and tile-local implementation at 3aa7b2322. Both builders select certified Runs by a length and primary check. There is no offline index, search or per-input fitting. C includes eligibility, validation under that contract, allocation, record counting, directory construction, fills, repairs and final checks. Those components were timed jointly. E includes the walk and assembly. Every charged block appears with all four clocks and capacities in the raw TSVs. Remaining stream work stays in T. Data is in the accompanying [results directory](../../../research/permutation-constructor-probes/lf16-boundary-carry/results).

Use 32,768-row tiles. Assign an entire record to its starting tile. Even in the worst case there are at most 510 occupied pages. One spare tag repairs a crossing prefix and another remains available for anchors. Global keeps 32 histograms. Tile-local works on successive spans of whole records with one alphabet. Both write a full row vector and reuse 2,162,688 bytes of storage, plus retained ordinary tables. Builder scratch allowance 32 KiB. Global arrays use 18,464 bytes, tile-local 2,560. Whole-process median peak RSS on text for stock / prior / candidate was 80,364 / 76,684 / 76,684 KiB in the first panel and 80,336 / 76,552 / 76,552 KiB in the last.

Five paired fresh processes, serial CPU 0, Xeon 8573C VM, rustc 1.99.1 default locked release. Units are component medians in ms of CPU per input. Ratios use paired joint times with two-sided 95% intervals.

| Input | Method | Prior C + E | Candidate C + E | Joint relative to prior |
|---|---|---:|---:|---:|
| journal ×8 | global | 105.87 + 137.21 | 120.87 + 152.07 | 1.239 [0.920, 1.669] |
| English Wikipedia e | global | 193.68 + 343.07 | 208.59 + 323.27 | 0.939 [0.830, 1.062] |
| journal ×8 | tile-local | 147.72 + 204.82 | 165.32 + 237.56 | 1.060 [0.793, 1.416] |
| English Wikipedia e | tile-local | 214.14 + 324.00 | 217.27 + 364.89 | 1.025 [0.744, 1.411] |

The dense inputs needed joint ratios ≤1 versus prior and ≤1.15 versus stock. Neither passed both comparisons on both inputs or set a faster C record. No further timing. The guard results include the full pattern, all 150 damage-panel cases with identical transcripts, overhang and multiple-cycle checks, and one untimed pass in each placement on seven reserved inputs. Late diagnostic logging on cancellation was isolated by a post-result join. The original difference of one internal completion has no observed effect on delivery and remains unattributed. No hardware request. A reduction in issued expansion bytes alone does not price the repeat traversal of record storage or the second dependent lookup.
