# T17: binary family at scale

The record, scripts and data live in the investigation's own directory,
[`research/synthesis/binary-family-at-scale/`](../../../../../research/synthesis/binary-family-at-scale/README.md)
(investigation `grothendieckian-synthesis--binary-family-at-scale`, run 20261208T181813Z-ab99f2).

**Answer.** On L_k up to k = 200 (n = 40,602), with observable-attached bands:

- c ≥ 1 neutral rounds grow almost linearly in k: median 22 → 162.5 rounds from k = 16 to 200, log–log slope 0.92.
  The cause is a long window in which the corner-adjacent mass is below 0.1.
- Stretch rounds take about 6.4 log₂ k rounds.
- Phase rounds take about 3.5 log₂ k (12 → 25 rounds).
- Translation bands made c ≥ 1 look logarithmic (about 3.2 log₂ k), an artefact of the band model.

`binary_family_check.py` runs to k = 200 with every assert holding. On this family, free-first largest-cell induction
pays U ≈ 0.48 k log₂ k.
