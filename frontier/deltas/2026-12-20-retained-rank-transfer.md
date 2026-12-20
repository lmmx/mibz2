claim: retained-rank-transfer
by: retained-rank-transfer
outcome: done
evidence: bench-retained-rank-i9/20261220T024603Z-2f939084a13d-batch-0001.tar.gz at ae848ebc9b5a973536ec3a6bed29b25c0df615a2, SHA-256 b96652b40291c688a56ccb4740d5f84c23775487fe99e980133d4c12403dabec, pin 2f939084a13dd0a2a54f767e7465065bff2cfdbf (#3786, queue #3787), source b607368cb83d9449b9428da01ed86b6e6b2c4481

**KEEP for integration study.** Carry thin ranks directly into the two labelled orders at #3780.
This measured the full decoder on the i9-10900K, Rust 1.99.1, Wikidata ×4 at ten threads.

| Build | Control → trial ms | GB/s | Paired wall | Wins | Time sum | Paired CPU | Peak KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| Default | 98.614 → 94.494 | 8.877 | 0.962879 | 14/16 | 0.972159 | 0.963592 | 120584 → 121224 |
| JCC32 | 99.295 → 94.980 | 8.831 | 0.955623 | 15/16 | 0.944046 | 0.963756 | 120420 → 117224 |

Both complete eight-pair batches won. Both archive digests, the full grid,
registration and every output identity verified. Charged 287.44 of 1,200 s.
Paired predictions missed by −0.005 and −1.312 points. The conditional
default control was 2.82 ms too fast. [Detailed accounting and raw ratios](https://github.com/lmmx/mibz2/blob/b5ee45f169c076e61514d656bbf95cec0b28b712/docs/journal/2026-12-20-astra-codesign.md).

The reviewed opt-in source stays on its experimental branch. The merged
registration changes no decoder. Contract checks, the independent review and
the unchanged CI rerun are at [#3786](https://github.com/lmmx/mibz2/pull/3786).
Next integration dependency is breadth on the promoted split worker.
Owner decision recorded in the claim. No adoption from this trial.
