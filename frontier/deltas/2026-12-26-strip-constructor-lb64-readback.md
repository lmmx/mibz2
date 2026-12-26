claim: decoder-composition--strip-constructor-lb64-i9
by: claude-code
outcome: done
evidence: `evidence` branch at 91030ed8, bench-strip-constructor-lb64-i9/20261226T225926Z-e332590763d5-batch-0003.tar.gz (sha256 a0ba494460108b3ba20ea23d586d447d289a48429b3fc3bdd906fef9963dd29f); PR #4111 at e3325907; review 6517024703

# One-pass strip construction passes at 0.8%; width-class spelling is 3.3% slower and stops

`bench-strip-constructor-lb64-i9` ran once at the reviewed head, 22:59 to 23:34 UTC: 9,216 decodes, 128 paired rounds in each code layout. The four bundles match their digests, no decode failed, and the frozen scorer was run offline at the pin. Verdicts: **h81 PASS, b2v9 PASS, lb64 STOP; constructor taken, h81**.

`decode_parallel` into a fresh output at ten unrestricted threads. Ratios of `api_s`, both layouts averaged, with 95% intervals (below 1 is faster):

| input | h81 / stock | b2v9 / stock | lb64 / stock | lb64 / b2v9 | b2v9 / h81 |
|---|---|---|---|---|---|
| wikidata-x4 | 0.9918 [0.9884, 0.9951] | 0.9924 [0.9894, 0.9955] | 1.0332 [1.0290, 1.0373] | 1.0411 [1.0369, 1.0452] | 1.0007 [0.9972, 1.0041] |
| wikidata | 0.9956 [0.9901, 1.0011] | 0.9976 [0.9920, 1.0032] | 1.0553 [1.0468, 1.0639] | 1.0578 [1.0517, 1.0640] | 1.0020 [0.9968, 1.0072] |
| wikidata-h06 | 0.9952 [0.9921, 0.9983] | 0.9966 [0.9938, 0.9994] | 1.0116 [1.0080, 1.0151] | 1.0150 [1.0117, 1.0184] | 1.0014 [0.9987, 1.0041] |
| text | 1.0043 [0.9966, 1.0121] | 1.0015 [0.9965, 1.0065] | 1.0005 [0.9935, 1.0075] | 0.9990 [0.9927, 1.0054] | 0.9972 [0.9892, 1.0052] |
| runs | 0.9933 [0.9846, 1.0021] | 0.9913 [0.9802, 1.0025] | 0.9882 [0.9761, 1.0003] | 0.9968 [0.9831, 1.0107] | 0.9980 [0.9852, 1.0109] |
| pattern | 1.0001 [0.9909, 1.0095] | 0.9971 [0.9891, 1.0051] | 0.9983 [0.9897, 1.0069] | 1.0012 [0.9942, 1.0082] | 0.9970 [0.9857, 1.0083] |
| records | 1.0049 [0.9992, 1.0107] | 1.0009 [0.9969, 1.0050] | 1.0041 [1.0004, 1.0079] | 1.0032 [0.9987, 1.0077] | 0.9960 [0.9911, 1.0009] |
| random | 1.0019 [0.9970, 1.0068] | 1.0010 [0.9960, 1.0061] | 1.0052 [1.0016, 1.0089] | 1.0042 [1.0004, 1.0080] | 0.9992 [0.9926, 1.0058] |
| onebyte | 0.9972 [0.9864, 1.0080] | 1.0012 [0.9924, 1.0101] | 1.0039 [0.9948, 1.0131] | 1.0026 [0.9945, 1.0109] | 1.0041 [0.9950, 1.0132] |

Median milliseconds, default layout / 32-byte branch alignment:

| input | stock | h81 | b2v9 | lb64 |
|---|--:|--:|--:|--:|
| wikidata-x4 | 126.83 / 127.27 | 125.88 / 126.26 | 125.69 / 126.12 | 130.71 / 131.50 |
| wikidata | 36.21 / 36.36 | 36.14 / 36.16 | 36.14 / 36.29 | 38.13 / 38.56 |
| wikidata-h06 | 33.56 / 33.73 | 33.52 / 33.47 | 33.51 / 33.62 | 34.08 / 34.12 |
| text | 14.41 / 14.39 | 14.47 / 14.48 | 14.40 / 14.43 | 14.34 / 14.39 |
| runs | 2.88 / 2.90 | 2.87 / 2.90 | 2.88 / 2.87 | 2.85 / 2.84 |
| pattern | 7.98 / 8.02 | 8.01 / 8.00 | 8.01 / 7.98 | 7.95 / 8.02 |
| records | 14.07 / 14.02 | 14.13 / 14.00 | 14.08 / 14.00 | 14.14 / 14.04 |
| random | 14.24 / 14.18 | 14.28 / 14.21 | 14.24 / 14.18 | 14.35 / 14.19 |
| onebyte | 3.38 / 3.40 | 3.39 / 3.38 | 3.45 / 3.39 | 3.42 / 3.39 |

**The constructor.** Both place the RLE1 candidates while the strips are linked, so the later scan of every spelled word goes. Both are faster on x4 in both layouts, and neither loses a guard. The run cannot tell them apart (b2v9 over H81 1.0007 [0.9972, 1.0041]), and the rule then takes the lower mean, H81. H81's CPU time on x4 is 0.9927 [0.9897, 0.9957] of stock's, and its peak memory is within 0.6% on every input. `src/` is now the measured H81 arm.

**LB64.** On x4 it is 1.0332 [1.0290, 1.0373] of stock and 1.0411 [1.0369, 1.0452] of b2v9, with 2.9% more CPU than stock. Apart, as registered: on the distinct blocks of h06 it is **1.0150 [1.0117, 1.0184]** of b2v9, 1.0147 and 1.0154 by layout. Its peak memory is up 1.3% on x4 and 4.2% on x1.

**Predictions missed.** H81 on x4: 0.979 and 0.978 forecast, 0.993 and 0.990 measured. b2v9: 0.977 forecast, 0.990 and 0.995 measured. The forecast carried 60% of the weighted-count saving to elapsed time; about a fifth to a quarter arrived. LB64 over b2v9 had the wrong sign: 0.990 and 0.992 forecast, 1.042 and 1.040 measured. On h06 the model had it 0.1% worse, against 1.5% measured. As forecast, the two constructors were not resolved.

**What it means.** The cache simulation gave LB64 about 415,000 more last-level misses and still priced it as a gain. The larger loss and memory growth are consistent with its cost being in memory at ten workers, but the run did not measure where the time goes. With the page-tape run of the same day (#4104), that is two forecasts from this simulation which missed a slowdown on x4.

**What's next.** #4111 goes to its ordinary gates with H81. LB64 opens nothing. #4105 and #4106 are answered by this run, and can close unrun.

incidents: none
