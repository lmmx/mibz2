# Closure decay: the retained first-return map is near-monotone once, exactly monotone on literal pairs, and loses it under composition

**Operation:** none (a measured law and a proved lemma). **Disposition:** proved
lemma with exact census on 233 Open Wikidata blocks; design rule for
representations over first-return powers. Not a decoder speed claim: the two
constructors built on it stopped
([pull-form contraction and wiring-internal use](../constructors/2026-12-22-pull-form-literal-pair.md)).

## Contract

Let L be a BWT column, Psi = LF^-1 the forward map, S the retained rows, Psi_m the
first-return map of Psi on S and LF_m its inverse. A row k of S is
**forward-literal** when Psi(k) is in S, so its return word is the one byte
F(k).

**Lemma (Lean, `research/explorations/psi-closure-decay/lean/LiteralMonotone.lean`).**
If k < k' are in S, both forward-literal, and share an F-bucket, then
Psi_m(k) < Psi_m(k'). Also Psi_m(k) = Psi(k) for forward-literal k. Hypotheses:
S arbitrary, linear order on the alphabet; the primary row, thickness and the
mark play no part. Axioms: `propext`, `Classical.choice`, `Quot.sound`.
The lemma is the order half of the existing `bipartite1Elim` validity
(`TwoStepSelection.lean`); nothing there needed to change.

## The law (exact, 233 Open blocks, m = 26,567,581)

| map | descents | share of m | rows per translation piece | merge bits per row |
|---|---|---|---|---|
| Psi_m | 211,711 | 0.797% | 1.851 | 9.84 |
| Psi_m^2 | 881,007 | 3.316% | 1.610 | 11.92 |
| Psi_m^4 | 6,789,112 | 25.554% | 1.474 | 14.88 |
| LF_m | 7,176,377 | 27.012% | 1.851 | 14.95 |

- No descent occurs among 21,571,902 source-adjacent forward-literal pairs of one
  bucket; all 193,479 in-bucket descents involve a non-literal row.
- Of those pairs, 99.4% advance the queue rank by exactly one and 0.6% skip
  forward (mean 11.6 ranks): literal bands are already maximal and break at
  non-literal rows.
- A sweep in k order gathering Psi_m[Psi_m[k]] touches 0.412 cache lines per row.
- With one static byte partition learned on blocks 0-116 (|A| = 43, |B| = 64),
  the literal-pair contraction removes 19.69% of m on held-out blocks 117-232.

Census and checks: `research/explorations/psi-closure-decay/` (`harness/`,
`output-*.txt`, `wirepatch-*.txt`, `wiring-ceiling-*.txt`, `REVIEW.md`).

## Design rule for future representation searches

1. **One composition step, across a forward-literal factor.** Descents grow about
   x4 per squaring (0.80% to 3.3% to 25.6%) while rows per piece fall only
   1.85 to 1.61 to 1.47. A representation over Psi_m^(2^j) pays about +2-3 merge
   bits per row per doubling for ever less coarsening.
2. **Pull, not push.** The forward map is near-monotone, its inverse is not (27%).
   A representation that reads the successor sees the monotone side.
3. **Order, not contiguity.** Monotonicity licenses streaming and merging of two
   sorted sequences. A fused vector fill needs contiguity, and that holds for
   literals only because they are maximal runs; every remaining band is a
   non-literal row, which the lemma does not cover.
4. **Charge the stage you are in.** A change made after induction saves only the
   stages after it. The earlier 17.26 atlas-ms free ceiling for the 1-gram cut
   included induction and wiring; the pull-form patch could save only chase and
   spelling, 0.382 ns per row (4.2 ms wall), against 0.242 spent.

## Lean

The literal-pair order lemma is in the library: `research/lean-bwt/LeanBwt/LiteralMonotone.lean` (`psi_m_eq_psi_of_forward_literal`, `psi_m_strictMono_on_literal_bucket`, `no_descent_between_adjacent_literals`), independently reviewed and brute-forced (journal §8.6). The exploration copy is a frozen snapshot.
