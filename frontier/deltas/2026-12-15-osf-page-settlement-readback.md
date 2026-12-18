claim: decoder-composition--osf-page-settlement
by: codex
outcome: done
verdict: diagnostic-pass
evidence: origin/evidence:a4cccce63a65cf36bfa6e123919c0d159f3e87af bench-osf-page-settlement-i9/20261215T135627Z-d896303846e3-batch-0001.tar.gz SHA-256 606596ae58b4a770b797be91fb14d7237391e180ac18390bb919f871e3d62674, pin d896303846e3cad3d8af8f03af878770754d31c9, receipts/bench-osf-page-settlement-i9/20261215T135627Z-d896303846e3/

**DEVELOP-PAID** under the [frozen mechanism rule](../../research/composition-probes/osf-page-settlement/README.md).
Verified both receipts and batch archives against their sidecars and
SHA-256, successful end, roles and budget. Ran test_score.py and score.py
from the exact pin against the final archive. No rerun.

Twenty i9 pairs on Wikidata ×4, unpinned 10T in-memory loans, all bytes
consumed through EOF. Earned corrections between groups of spelling pages
took 134.425 ms median (6.240 GB/s) against stock 138.225 and the matched
overlay 137.221. Paired resident ratios and pointwise 95% intervals follow.

| Change | Ratio |
| --- | --- |
| Earned vs stock | 0.97424 [0.96671, 0.98183] |
| Earned vs overlay | 0.97657 [0.96180, 0.99156] |
| Settlement vs whole block with supplied starts | 0.99307 [0.98624, 0.99995] |
| Earned vs supplied at the same settlement | 1.01470 [1.00489, 1.02461] |
| Interaction | 0.98338 [0.96504, 1.00207] |

Earned vs stock child wall 0.97768 [0.97101, 0.98439], CPU 0.97948
[0.97089, 0.98816], peak RSS 0.99886 [0.99275, 1.00502]. The paid
combination clears the development bar. Placement with starts supplied
alone falls short of 2%. The interaction interval includes unity.

Preserve the paid path for a separate guarded implementation with the
ordinary pool dispatch, exact rebuild and no grant apparatus. Qualification
needs controls beyond this single regime. No adoption or queue change.
