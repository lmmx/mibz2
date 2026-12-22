# Distinct Wikidata blocks: why they retain twice the rows, and whether that opens a cheaper algorithm

*Pre-registration section, frozen before the counting kernel exists. The full entry follows below.*

## Frozen prediction: collective thin bands (kernel K)

**Idea.** On the distinct prefix the extra retained rows are mostly thin rows of width 2–16
(retained-row share in widths 2–16 rises from 0.075 n to 0.132 n). A thin run of width w is w
consecutive F rows that move together for one ψ step. If the distinct data's retained rows
travelled together further, an earlier stage could identify whole bands of retained rows from
the run records, by interval arithmetic on the move structure of ψ, with no per-row link. Such a
band has one word and an affine successor, so it could be wired and stored once per band.

**Kernel K** (research/explorations/distinct-block-retention/kernel): per Open block (n >= 800k),
(i) the row-by-row reference: the first return of every retained row through ψ, its word, and
`J` pieces as `piecewise-pair-composition` defined them (maximal retained-rank ranges whose target
advances by one, with one word); (ii) the collective constructor: retained-row intervals pushed
through ψ's run intervals, split at F-bucket, L-run and retained/eliminated boundaries, until every
fragment lands on retained rows, counting each interval operation; (iii) exactness: every
retained row's successor and word from (ii) equal (i), and adjacent fragments merged under the `J`
rule reproduce (i)'s pieces exactly.

**Predictions (frozen):**
- P1: rows per `J` piece on the benchmark (group A) lies in [1.7, 2.1], and on the distinct
  prefix (group D) it is **no higher than A's**.
- P2: m / run records on D is within ±5% of A's (census: 1.656 vs 1.628).
- P3: the collective constructor's interval operations W are at least the number of fragments it
  emits, and W / m >= 0.5 on both A and D.
- Decision: the idea survives only if, on D, the shared-model whole-decode upper bound (wiring
  paid once per `J` piece instead of once per row, consumer unchanged) minus W priced at the shared
  model's elimination-step price (10.86 ns, flagged as a stand-in) is at least 10% of D's
  predicted wall (171.0 ms at 10t_par_fused). Predicted: it fails, below 5% even with W free.
