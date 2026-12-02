# Synthesis sixty: the constructor needs more than rank and wiring savings

1 December 2026. This connects the two research results merged after synthesis 59: the prebuilt return-band consumer witness (#2060) and the transposed-elimination constructor (#2064). It reads their primary records and timing code, without running another benchmark or changing their frozen verdicts.

## The remaining cost is outside the most recently improved phases

The `v8` constructor is an exact improvement over `v6`. Its next suggested levers target the remaining L-order elimination and rank lookup inside wiring. Those can improve the independent constructor record. They cannot, **with every other measured phase unchanged**, bring this product to the matched decoder-kernel control, even if both measured phases become free.

For each retained repeat, let `R` and `W` be the complete rank and wiring timers. Compute

```
remainder = candidate(C + E) - candidate(R + W)
gap       = remainder - control(C + E)
```

Use `ctrl_fwd` for single-lane candidates and `ctrl_fwd_4lane` for four-lane candidates. Subtract within each repeat before taking the median. This deliberately generous accounting removes the entire wiring cost, including wiring a real implementation must still perform. `qdec` is already inside census and is not added again.

| Native cell | Measured candidate C+E (ms) | Matched control C+E (ms) | Paired residual after free rank **and** wiring: median [min, max] (ms) |
|---|---:|---:|---:|
| B2 compact, warm | 389.88 | 256.84 | +21.49 [15.10, 27.46] |
| B2 compact, evict64 | 386.03 | 260.88 | +16.79 [12.41, 20.97] |
| B3 compact, four lanes, warm | 392.51 | 253.32 | +29.21 [22.87, 45.13] |
| B3 compact, four lanes, evict64 | 388.65 | 252.48 | +25.55 [10.06, 31.80] |
| B4 literal-only, warm | 379.37 | 256.84 | +17.67 [8.23, 39.64] |
| B4 literal-only, evict64 | 376.22 | 260.88 | +14.55 [10.33, 20.51] |
| B4 literal-only, four lanes, warm | 373.31 | 253.32 | +18.00 [15.33, 28.68] |
| B4 literal-only, four lanes, evict64 | 372.21 | 252.48 | +18.01 [6.33, 38.43] |

All **56/56 native paired residuals are positive**. Baseline medians are also positive (+0.47 to +25.08 ms), but four of eight baseline cells contain a negative paired residual; the original jitter is retained, not filtered or rerun. The JSON includes all sixteen cells.

This is a conditional accounting result, not a new timing experiment, statistical confidence interval, lower bound on every constructor, or revised STOP verdict. A redesign can change the other phases, product, cache behavior or emission. The actionable implication is that a plan aimed at paid decoder benefit must name savings beyond rank/wiring, or a changed consumer/product; an isolated rank optimization remains worthwhile only on its independently justified constructor-record merit. This preserves the `v8` PASS and the obligation to rescue credible opportunities.

## The new consumer witness makes a different construction target concrete

The second result supplies that changed-product possibility. The single contiguous top-three-gram anchor interval has a direct-edge consumer near the RePair F1b witness, while avoiding RePair in its *offline* construction. It is not the sampled-cut product that `v8` constructs: the receipts report about 2.83 million visits versus 10.64–11.03 million on the same held-out blocks, and different word and reuse contracts. No measured online constructor for the new product exists in these records.

Within the consumer experiment, direct edges and balanced bands share the same anchors and dictionary. Their measured time difference therefore sets a useful conditional construction target. With those consumer times unchanged, a band constructor must save **more than** `E_band - E_edge` against the direct-edge constructor to win total C+E:

| Anchor family | Band minus edge bytes | Baseline warm / cold saving required (ms) | Native warm / cold saving required (ms) |
|---|---:|---:|---:|
| top two-gram | −3,631,760 | >41.45 / >24.97 | >40.14 / >25.04 |
| top three-gram | +2,570,320 | >25.01 / >20.44 | >26.49 / >19.80 |

These thresholds are differences of the published two-decimal medians, with up to 0.01 ms rounding error, **not paired confidence intervals**. For top-three-gram, direct edges dominate this measured consumer time/retained-byte comparison. Balanced bands can still be useful if a future online construction advantage exceeds that threshold, or under a different measured memory/consumer regime. For top-two-gram, the 3.63 MB space saving remains a real trade-off. A band witness passing its gate against the Open control does not establish superiority over the direct representation of the same product.

## Why the two experiments cannot supply a combined price

The equal corpus, held-out split and nominal Haswell machine do not make the cells interchangeable:

- The product probe warms each **prebuilt** block immediately before its warm consumer timing; its cold pass evicts once, then consumes all prebuilt blocks.
- The constructor probe times successive **construction followed by emission** for each block. Its evict64 sweep precedes the whole pass, so construction itself warms the product before emission.
- The product control is its `DictReturnMap` consumer, with the production Open anchor set. The constructor control runs the copied `OpenCore` construction/emission path. Their names and decoded bytes do not make their implementations or working sets identical.

Thus one must not attach the new roughly 32/52 ms prebuilt consumer to `v8`'s constructor cost, substitute its control emission into a current model, or count the roughly two-second offline product build as an online constructor. The present evidence supports two separate advances, not their numerical composition.

The existing `permutation-constructor-golf` claim can pursue a first exact online constructor for the interval product, charging interval discovery, words/dictionary, direct edges and peak scratch. `permutation-atlas-valuation` can then compare that actual constructor and consumer against a matched control and register a current price only when its requirements hold. The current ideal-parts renewal remains separate. No duplicate claim, new hardware run, catalogue price, surface percentage or production change is introduced here.

## Audit and reproduction

Run from the repository:

```
python3 docs/notebook/2026-12-01-synthesis-sixtieth-pass/verify.py --check
```

The verifier reads immutable blobs on merged master commits, checks seven SHA-256 digests, validates the shape and repeat identity of the phase records, recomputes the sixteen conditional residual cells and eight representation comparisons, and byte-compares `summary.json`. It checks 580 constructor RAW rows (280 held-out timing rows, 300 guard rows counted but not used in the residual) and 30 consumer summary rows. It does not rerun Rust exactness or timings, independently reproduce consumer medians from unavailable per-repeat rows, or certify adoption.

Primary identities:

- Constructor implementation `093eb476756a1ab644fdb5ec682e8cd420a228c6`; registration `a563f12683a1b57007b32717e03417f0d7d764b6`; raw records and identical implementation on merged commit `b7c881dc938752213c6699e140144d0560b7620a`, under `research/permutation-constructor-probes/band-bipartite-f1a/`.
- Consumer registration `62c5a35045e9591239f067a10e41928ec667efaf`; implementation/data `a8aa7bd326899ad5b83661fb1f6ec2e419d2a28f`; identical primary files on merged commit `6c6cb151ab9874eb71934e934ed35100cfc4dc21`, under `research/permutation-product-probes/return-bands-consumer-bench/`.
- Exact source paths and SHA-256 digests are in `summary.json`. Original receipts: `frontier/atlas/constructors/2026-12-01-band-bipartite-v8-transposed-elim-fused-wire.md` and `frontier/atlas/products/2026-12-01-return-band-consumer-witness.md`.
- Prior synthesis: `frontier/deltas/2026-12-01-synthesise-59.md`. Other new deltas read: `2026-12-01-queue-sensor-missing-ready-objects-consolidate.md` and `2026-12-01-segmented-fused-postwalk-powered-consolidate.md`. `frontier/surface.tsv` remains a historical local-lever map; none of these calculations refreshes its decoder rooms.
