claim: decoder-composition--cross-stage-whole-output-survival
by: claude-release
outcome: done
evidence: [i9 bundle](https://github.com/lmmx/mibz2/tree/evidence/bench-cross-stage-spell-direct-i9), [protocol](../../research/composition-probes/cross-stage-whole-output-survival/TRANSFER.md)
verdict: negative

Readback of `bench-cross-stage-spell-direct-i9` at pin `00c6424c7273` (attempt `20261216T114105Z`, 2/2 batches, exit 0, bundle sha256 `d4e4ed14…`), scored by the frozen `score.py` with the source carry verified: **FINAL VERDICT: HOLD**.

Wikidata ×4, 10 unrestricted threads, complete contiguous `decode_parallel` (838,800,784 B), 16 paired rounds:

| comparison | API | wall | CPU |
|---|---|---|---|
| direct / stock (#3528 reproduction) | 182.22→170.68 ms, 0.9323 [0.9186, 0.9462], 4.603→4.914 GB/s | 0.9627 | 0.8746 |
| spell / stock | 0.9896 [0.9735, 1.0061] | 0.9922 | 0.9861 |
| spell-direct / direct | 170.68→168.65 ms, 0.9882 [0.9843, 0.9921], 4.914→4.974 GB/s | 0.9906 [0.9805, 1.0009] | 0.9900 |
| spell-direct / stock | 0.9213 [0.9091, 0.9335], 4.974 GB/s | 0.9536 | 0.8659 |

The VM's further 9.65% API reduction from safe `B3_movups` spelling on top of direct placement did not transfer: on the i9 it is 1.2% on API, wall is not established (CI reaches 1.0009), and the 2×2 interaction is 0.9985 [0.9814, 1.0159], so there is no super-additivity. Spelling alone is not established on API or wall and carries a text loss (1.0429). Direct placement reproduces its #3528 gain. Spell-direct did not reach 5 GB/s on the API clock (4.974 GB/s) and is 3.03 GB/s on complete wall.

Disposition: `B3_movups` is not adopted and does not by itself justify 0.5.32; the staged port (branch `port/spell-b3movups`, 88 unit tests passing) is preserved, not merged. The ~1% API gain may compose with a larger change and is worth carrying as a constituent.

incidents: none
