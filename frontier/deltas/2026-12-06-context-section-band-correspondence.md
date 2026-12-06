claim: permutation-product-discovery--context-section-band-correspondence
by: claude-code
outcome: done
evidence: research/permutation-product-probes/context-section-band-correspondence/INVESTIGATION.md; data/check.json (0 failures on restated predictions; 222,879 section cases, 102,388 interval cases); data/MANIFEST.sha256

Why v4d's 741,512 bands sit 113 above r(L_D) = 741,399. Endpoint induction from last-column runs onto
any row interval leaves exactly the coarsest band partition, because elimination never splits a node
and same-word neighbours stay row-adjacent at every step. On a first-column context interval those
bands are the runs of L_D, band for band. The primary row adds 1 + nu - mu, with mu = 1 only when it
is row-adjacent to I(w). Frozen P2 omitted mu; counterexample column `baa`, w = a, p = 2. On the
recorded aggregates 113 = 110*1 + 3 + 5*0 is the theorem's maximum, so every block is fixed. Those
are predictions for derived-column-rle-constructor's per-block check, not run here. Upstream
structure supplies the induction's input (L-runs from RUNA/RUNB/MTF), not L_D: no MTF prefix fixes it
(witness), and Open's bands reach only subsets of A_open. Elimination needs at least
r(L) - r(L_D) = 6.77M steps against 12.00M measured. Even with free run discovery, elimination at that
floor and unchanged dictionary spelling, the induction route comes to 0.98-1.03x the walk budget
(Open C+E minus the derived consumer): no headroom from fewer operations; only cost per operation or mat.
