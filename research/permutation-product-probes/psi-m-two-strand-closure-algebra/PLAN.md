# Frozen Plan: Two-Strand & Band-Monotonicity Algebra of Psi_m

**Claim:** `permutation-product-discovery--psi-m-two-strand-closure-algebra`
**Mechanism:** `two-strand-band-composition-and-nonlit-quotient`
**Date:** 23 December 2026
**Base:** `0164e72d0` (`origin/master`)

## Question

Using the two-strand partition $S = S_{\mathrm{lit}} \sqcup S_{\mathrm{nl}}$ (forward-literal rows with return time 1 vs non-literal rows entering thick strips) and terminating-$L$-bucket rank coordinates (`D2`: $(b(y), q(y))$ with `FlatQ[b][q] = y`):

1. **Exact mechanism of closure decay:** Verify the Equal-Word Monotonicity Theorem (if $k < k'$ in $S$ share the same $j$-step emitted word $w_m^{(j)}(k) = w_m^{(j)}(k')$, then $\Psi_m^j(k) < \Psi_m^j(k')$ strictly), generalize `LiteralMonotone` to non-literal sealed bands, and decompose *every* descent of $\Psi_m^1, \Psi_m^2, \Psi_m^4, \Psi_m^8, \mathrm{LF}_m$ by exact cause (`same_F_both_lit`, `same_F_mixed`, `same_F_both_nl_same_word`, `same_F_both_nl_diff_word`, `same_F_both_nl_same_L_diff_word`, `diff_F`, and first divergence step $t$). Measure how both `D1` (integer-consecutive) and `D2` (terminating-$L$ queue-rank-consecutive) piece counts evolve under composition.
2. **Non-literal quotient $\Psi_{S_{\mathrm{nl}}}$ & band-space literal composition:** Contract *all* maximal forward-literal chains to obtain $\Psi_{S_{\mathrm{nl}}}$ on $S_{\mathrm{nl}}$ alone (single-cycle check, byte-exact tour check). Measure $|S_{\mathrm{nl}}|/m$, chain-length distribution, distinct return words and dictionary bytes, reuse of literal chains, `D1`/`D2` pieces, and descents. Separately test **band-space** composition of `D2`/literal bands with target bands via `FlatQ[a][q..q+span)` intersecting `F`-order bands: measure exact `pieces_added`, `rows_eliminated`, zero-split fraction, and **integer-consecutive (`D1`) run lengths** inside literal bands.
3. **Upstream `FlatQ` direct-identity pricing & distinct-corpus survival:** Verify the exact identity $\Psi_m(k) = \mathrm{FlatQ}[F_S(k)][\mathrm{rank}_{S_{\mathrm{lit}}, F}(k)]$ for all $k \in S_{\mathrm{lit}}$, compute exact footprint vs `edges[0..m]` (4 B/row) against a 256 KiB 4-way L2 model, and price every operation needed by the constructor *before* designing any consumer. Compare all metrics between the 233 benchmark Open Wikidata blocks (`m/n ≈ 0.127`) and harder distinct Wikidata blocks (`c00..c03.bin`, Open-shaped `n/m >= 4`).

## Predictions (frozen before running data)

- **P1 (Equal-word monotonicity):** 0 descents across *all* blocks and *all* powers $j \in \{1, 2, 4, 8\}$ whenever adjacent rows $k, k+1$ share $w_m^{(j)}(k) = w_m^{(j)}(k+1)$.
- **P2 (Closure-decay cause):** At $j = 2, 4, 8$, $> 95\%$ of descents occur at `diff_word` boundaries and are dominated by `orbit_crossed_F_bucket` (losing same-$F$-bucket) plus `touched_S_nl`.
- **P3 (D2 under composition):** `D2` pieces start ~24× below `D1` at $j = 1$ (2.6k vs 61.6k/blk) and collapse toward `D1` under squaring because composing through $y = \mathrm{FlatQ}[a][q]$ converts `D2`-contiguity into `D1`-contiguity errors (`y_{i+1} - y_i > 1`).
- **P4 (Non-literal quotient obstruction vs surprise):** $|S_{\mathrm{nl}}| \approx 18\%$ of $m$ on Wikidata (84 KiB edges, fits 256 KiB L2) and $\approx 23\%$ on distinct (~190 KiB edges); maximal literal chains have mean length ~5.4; distinct return words of $\Psi_{S_{\mathrm{nl}}}$ blow up dramatically vs Open's ~884/blk (falsifier: if distinct words stay $\le 2\times$ Open, $\Psi_{S_{\mathrm{nl}}}$ is a major compression/dictionary discovery).
- **P5 (Band-space composition):** A literal band can compose in $O(1)$ without splitting only when its image lies inside one target band; we measure the exact `rows_removed / pieces_added` ratio and `D1`-preservation rate. Falsifier for obstruction: if zero-split + bounded-split composition removes $\ge 25\%$ of $m$ at $\ge 8$ rows removed per band operation, it beats `WordIET`'s Pareto cliff and warrants a constructor prototype.
- **P6 (`FlatQ` direct-chase pricing):** Skipping `S_lit` wiring saves at most wiring of literal rows ($\le 0.24$ ns/row) while adding `F(u)` + `nl_rank(u)` lookup on every literal chase hop ($\ge 1$ dependent read + branch unless encoded in 2 bytes); record exact cost balance and byte footprint.

## Exactness & Verification

- `#![forbid(unsafe_code)]` Rust harness on real BWT columns decoded from `corpora/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 Open blocks) and distinct Wikidata blocks (`bench-data:prefix/wikidata-20261214/c00..c03.bin`, filtered by `n/m >= 4`).
- Exhaustive small-alphabet Python verifier for every theorem and counterexample (equal-word monotonicity, non-literal band monotonicity, `D1`/`D2` non-closure counterexample, `FlatQ` identity, periodic/multi-cycle $\Psi_{S_{\mathrm{nl}}}$ edge cases).
- Zero `src/` edits, zero i9 queue usage.
