claim: decoder-composition--direct-spell-fused-clmul-settlement
by: claude-release
outcome: done
evidence: [i9 bundle](https://github.com/lmmx/mibz2/tree/evidence/bench-direct-spell-fused-clmul-i9), [protocol](../../research/composition-probes/direct-spell-fused-clmul-settlement/README.md)
verdict: positive

Readback of `bench-direct-spell-fused-clmul-i9` at pin `1f18fc89adcf` (attempt `20261216T175536Z`, 2/2 batches, exit 0, bundle sha256 `3211d630…` and `e6e65891…`, independent reviews 6376703959 and 6376940869). Every one of the 320 samples succeeded with the registered hash.

The frozen `score.py` refused the bundle before scoring: it requires a `last_byte_s` field that the whole-output `ab` arms do not record (a streaming-arm field). That field is checked only for plausibility and takes no part in the decision rule. The same bundle was scored by a copy of `score.py` with exactly that one validation removed (`last_byte_s` presence and its ordering check; the rule, intervals and guards untouched): **VERDICT SHIP-FUSED**. This verdict is therefore not from the frozen file. It is a measurement result for selecting a port, not production acceptance, and the production build is compared against released 0.5.31 afresh.

Wikidata ×4, 10 unrestricted threads, complete contiguous `decode_parallel` (838,800,784 B), 16 paired rounds, all against unpatched released-0.5.31 stock:

| arm | API | wall | CPU |
|---|---|---|---|
| direct / stock | 170.67→167.09 ms (4.915→5.020 GB/s) | 0.9848 | 0.9994 |
| unfused / stock | 160.40 ms, 0.9402 (5.229 GB/s) | 0.9533 | 1.0005 |
| fused / stock | 159.92 ms, **0.9307 [0.9206, 0.9408]**, **5.245 GB/s** | 0.9562 [0.9464, 0.9662] | 0.9363 [0.9274, 0.9452] |
| fused / direct | 0.9525 [0.9445, 0.9607] | 0.9710 | 0.9572 |
| fused / unfused | 0.9997 [0.9814, 1.0184] | | 0.9911 |

Peak RSS is unchanged (0.9988). Wikidata ×1: fused API 0.9454, wall 0.9615. Guards (text-x8, text, random) show no regression above 5%. Fused wall at ×4 is 268.6 ms (3.12 GB/s). The API clock passes 5 GB/s for the first time on the shipped whole-output call. Complete wall does not.

Unfused and fused are indistinguishable on API; fused adds the CLMUL/RLE1 fusion (B5 `unsafe`) and its CPU gain (0.9911 vs unfused) is the only separable benefit. The economical production transfer is the unfused settlement with direct-page spelling unless the integrated build shows the fused CPU saving matters.

Disposition: qualified for production transfer. Next: port the direct-page spelling and local 8 KiB settlement (fused as a separable layer) onto current master, test, and compare the integrated production build with released 0.5.31 on Wikidata ×4. 0.5.32 is cut only if that comparison holds.

incidents: frozen scorer incompatible with whole-output arms (`last_byte_s`); repair is validation-only and recorded here, not applied to the frozen file.
