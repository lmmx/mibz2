claim: release-0-5-31
by: claude-release
outcome: done
evidence: [i9 bundle](https://github.com/lmmx/mibz2/tree/evidence/release-scaling), attempt `bench-release-decode-parallel-x4/20261216T205531Z-9b9e18b4ab8e`
verdict: positive

Replicate of the released-version Wikidata ×4 baseline (0.5.31 against 0.5.30), pin `9b9e18b4ab8e`, bundle `decode-parallel-20261216T205538Z` sha256 `f5e5fd73…` (verified against its sidecar), 12 paired rounds, unrestricted, routes verified in `dispatch.txt` (0.5.31 direct, 0.5.30 pool, at 10 and 20 threads).

It ran the baseline, not the intended candidate comparison: a recipe with two queue rows runs its first, and the baseline row was still queued behind the candidate row's addition. The mismatch is mechanical and is repaired by dequeueing the read-back baseline (#3582), not a runner fault.

| Wikidata ×4, 0.5.31 / 0.5.30 | 10 threads | 20 threads |
|---|---|---|
| API time | 0.9262 [0.9129, 0.9397] (170.2 vs 184.5 ms) | 0.9434 [0.9274, 0.9596] |
| wall | 0.9549 [0.9413, 0.9687] | 0.9716 [0.9604, 0.9828] |
| CPU | 0.8676 | 0.8764 |
| peak RSS | +1.9% | +2.1% |

Agreement with the first unrestricted run (pin `13192fb6`, API 0.9362, wall 0.9607, CPU 0.8614): the two independent runs differ by under 1% on API and wall, so the released baseline is reproducible: 0.5.31's direct placement is a 6–7% API and 4–5% wall gain at ×4 on 10 unrestricted threads. Wikidata ×1: API 0.9636 [0.9364, 0.9915], wall 0.9783 (interval reaches 1).

incidents: none (a duplicated recipe row, repaired)
