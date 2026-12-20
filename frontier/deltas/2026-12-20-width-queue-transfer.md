claim: width-queue-transfer
by: width-queue-transfer
outcome: done
evidence: bench-width-queue-i9/20261220T040318Z-34437afd29b4-batch-0001.tar.gz at a23046813fb8c4c80cf264d724e32cf6c2794c02, SHA-256 5e0945e536383f5fc0c634dcb4e33358668561d91e8eb97cc800b8c9c9f2a9f0, pin 34437afd29b4fe785e1f1d16e3c95a9b0098ddad (#3791, queue #3792), source 31914c851b187893b5a5c183fd20013fd87c66d1

**STOP the three width queues at #3780.** Classify clipped flat-queue
intervals while sealing. Compare full decode at ten threads on the
i9-10900K, Wikidata ×4, Rust 1.99.1. The [independent review](https://github.com/lmmx/mibz2/pull/3791#pullrequestreview-6428034072)
covered construction, wiring, refusals, B5 and the frozen scoring rule.

| Build | Control → trial ms | Trial GB/s | Paired wall | Wins | Time sum | Paired CPU | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Default | 98.310 → 98.539 | 8.512 | 1.002927 | 6/16 | 1.023344 | 1.005208 | 120560 → 124096 |
| JCC32 | 98.900 → 98.804 | 8.490 | 1.000015 | 8/16 | 0.999072 | 0.994845 | 120736 → 121376 |

The required ratios were ≤0.99 and <1. Both missed. Forecast errors
were +1.069 and +1.324 points. Both default batches and both orders
lost. Omitting any one pair leaves the default median above 1.0026.
Two costly rounds affect the sum. All observations remain in the score.
Both archive digests verified. The complete grid passed the original
verifier and scorer, with 64 matching output identities. Charged
285.599 of 1,200 seconds. No production change and no repeat.

The local wire win paid for issuing 842,369 tickets in the diagnostic
but did not transfer. Full-decode timings alone cannot attribute the
difference to cache, layout or another stage. A different implementation
must first bound the issue cost it can actually remove. Return the full
readback to decoder-composition--carried-facts. The retained-rank
prototype is a separate comparison with its own disposition.
