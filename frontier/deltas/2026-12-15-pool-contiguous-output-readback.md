claim: decoder-composition--pool-contiguous-output
by: codex
outcome: done
verdict: not-adopted
evidence: origin/evidence:590989db976d89b2470e87a8b4cdf2722bc1f73f bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9-batch-0001.tar.gz SHA-256 d70c1ad2ad8ca14dcd61c977442deb5bfaf9b9c48414436daad7771f83f7163d, pin a5ae4b37e3a961a3e2a38b159eeaed4508ca7640, receipts/bench-pool-contiguous-output-i9/20261215T141539Z-a5ae4b37e3a9/

**REDESIGN** under the [frozen development rule](../../research/composition-probes/pool-contiguous-output/README.md).
Verified both batch receipts, archives, sidecars, role, registration,
budget and successful end. Nine scorer tests passed at the dispatch
pin. Its score.py verified the final grid. No rerun. Keep #3430 as a
branch-only benchmark.

| i9 16 pairs | API ms stock → direct | API ratio [95%] | Wall ratio | CPU ratio | Peak MiB stock → direct |
| --- | --- | --- | --- | --- | --- |
| Wikidata 8T | 51.20 → 50.05 | 0.9774 [0.9641, 0.9909] | 0.9986 | 0.7985 | 248.2 → 254.8 |
| Wikidata 10T | 51.76 → 46.73 | 0.9100 [0.8930, 0.9273] | 0.9565 | 0.9135 | 249.5 → 265.7 |
| Wikidata 20T | 50.84 → 46.89 | 0.9128 [0.8965, 0.9293] | 0.9551 | 0.9153 | 248.8 → 264.7 |
| Text ×8 8T | 73.82 → 65.62 | 0.8979 [0.8713, 0.9254] | 0.9117 | 0.8109 | 152.4 → 145.7 |
| Text ×8 10T | 73.87 → 78.48 | 1.0619 [1.0210, 1.1044] | 1.0542 | 1.1936 | 153.1 → 165.5 |
| Text ×8 20T | 73.71 → 78.15 | 1.0570 [1.0331, 1.0814] | 1.0500 | 1.1880 | 152.4 → 166.9 |

At 10T the returned Wikidata Vec reached 4.49 GB/s and won all
16 pairs. Small text and random won all pairs at all three settings
(API ratios 0.789–0.802 and 0.727–0.737). Small text at 10T cost
9.5% more CPU and 14.1 MiB more median peak memory. Both primary
trade-off checks are owner-reserved on the long-text losses.

Test capacity and concurrency together in a new comparison. The
[pressure failures](2026-12-15-pool-contiguous-output-pressure.md)
also stand. The [bounded linear path](https://github.com/lmmx/mibz2/tree/39bc105bb927e1b77f5f3afe54dcfa71df0b08bb/research/composition-probes/pool-contiguous-output/diagnostics)
is a useful independent control. Neither that branch nor the screen
authorises adoption. No queue or production edits.
