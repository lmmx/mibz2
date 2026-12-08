# Dense-anchor architecture crossover: i9 results

Bundle `dense-anchor-crossover/run-20261206T165747Z.tar.gz`, evidence commit 8d6382b5,
SHA-256 a92f7427c9eeceaac21609e46e6f982e6c827676c8158c27d97ee8629d3bc8de (verified), pin
1bed2f389ab0af1b38ea51362e5dea357ea3abb0, one attempt (16:57-17:06Z, nine minutes). Outcome
INCOMPLETE: 46 of 118 cells are INVALID by the frozen IQR <= 0.10 rule, all on the guard
corpora. Every primary cell is valid. The full table is in [summary.md](summary.md). The rule is
in the [registration](../2026-12-03-dense-anchor-crossover.md), frozen before the data.

## Reading under the frozen rule

**Wikidata x4** (candidate/shipped wall, paired median [95% CI]):

| T | pinned | unpinned | shipped effective workers (pinned / unpinned) |
|---:|---|---|---|
| 1 | 0.808 FASTER | 0.822 FASTER | 1 / 1 |
| 2 | 0.751 FASTER | 0.847 FASTER | 2 / 2 |
| 3 | 0.736 FASTER | 0.813 FASTER | 3 / 3 |
| 4 | 0.707 FASTER | 0.925 FASTER | 3 / 4 |
| 5 | 0.683 FASTER | 0.931 FASTER | 5 / 5 |
| 6 | 0.980 FASTER | 0.953 FASTER | 5 / 6 |
| 7 | 1.018 SLOWER | 0.996 UNRESOLVED | 6 / 7 |
| 8 | 0.997 UNRESOLVED | 1.070 SLOWER | 6 / 8 |
| 10 | 1.087 SLOWER | 1.172 SLOWER | 7 / 8 |
| 12 | - | 1.218 SLOWER | - / 8 |

The crossing lies between 6 and 7 requested threads in both placements, and #2422's 1T and 4T
wins are reproduced on this pin. The pinned 4T advantage is inflated by the shipped trim: it runs
3 workers where the candidate runs 4.

**Text (primary) loses at every count**, credibly wherever its cell is valid: 1.43 at 1T, 1.09-1.42
at 2-12T unpinned and 1.11-1.27 pinned. Among the guards, records and random are faster at 5-8T,
but each loses credibly at 2T unpinned (1.16, 1.14). Records also loses at 3T unpinned and random
at 4T unpinned. Runs loses 1.40-1.43 at 1T. Pattern is 3-6x faster wherever its cells are valid.
Onebyte and most runs cells are INVALID (millisecond-scale inputs).

**Disposition:** no requested count qualifies as a prospective dispatch candidate. The frozen
rule requires text to show no credible loss, and text loses everywhere. A minimal guarded
production port is therefore **not justified by this panel**: a low-thread Wikidata-only win would
need corpus-shaped dispatch, which the registration forbids. No rerun: the invalid guard cells
would not change this verdict. Production defaults are unchanged.

**Distinct next lever (not an unchanged retry):** the composition's text deficit is the binding
cost. Its 1T loss (1.43) is larger than its Wikidata gain (0.81). A rescue should first locate
the text-specific phase, for example run-poor, high-entropy MTF/Huffman blocks against the
dense-anchor construction, with a component ledger on text before any port. A block-property
guard fitted on held-out data remains the only admissible dispatch.
