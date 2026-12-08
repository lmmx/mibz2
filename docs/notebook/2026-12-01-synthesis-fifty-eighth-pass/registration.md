# Readback plan: constructor phase boundaries

Frozen before calculating the new ledgers, 1 December 2026. This is a synthesis of
archived observations, not another constructor run or a new acceptance test.

Read synthesis 57, the v6/v7 receipts, v7's complete baseline/native raw rows,
and the timed implementation. Determine what `rank_build_ns` measures and
which phases use the changed directory. Recompute v7's frozen primary verdict
without changing it. For each held-out build/regime/arm, report per-repeat
C+E and two bookkeeping subtractions: remove the full rank-labelled phase;
remove rank plus sorting plus census. Compare their medians with the matched
four-lane control, and retain min/max and all repeat differences. Do not add
phase medians or double-count qdec, a census subphase.

No subtraction predicts an executable optimisation, sets a lower bound on a
redesign, or prices the current default. Do not infer a subphase's contribution
from an enclosing timer. Do not infer causality from unchanged phases moving.
The useful conclusion can be that the available measurements cannot distinguish
candidate mechanisms. Preserve all earlier frozen verdicts and the v7 failure.

Sources at checkout 10a0022c9179be1fb8b0400874b05d2e4ce780ea:

- `data/v7/baseline.txt`: SHA-256 c50a27a224259171733324889a032057128f03e152bcd058554e1dda20f3a6e2
- `data/v7/native.txt`: SHA-256 7f118dd8a8ffee1b20e72020870d577037836e60223655cc36dcbb99486bd252
- `src/band_bipartite.rs`: SHA-256 5006dc1b329ffa0325994359f962524f50e3ab781af397108068c0ad0a894c52
- `src/main.rs`: SHA-256 d89d972fe5dbe193f043e79cf7bf048ded5ec8d582194c937c6adeffa3b23ef7

All source paths above are relative to
`research/permutation-constructor-probes/band-bipartite-f1a/`.
