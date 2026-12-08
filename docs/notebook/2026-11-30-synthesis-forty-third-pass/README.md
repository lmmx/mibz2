# Synthesis, forty-third pass: the 2% secondary bar sits inside the layout floor

30 November 2026, claim `synthesise`. Deltas read since pass 42: `explore-shootdown-unit-cost`,
`rle1-unrle-runtime-switch`, `frontier-damage-hardening-leases`, `frontier-damage-hardening-review`
(30 Nov), `release-0-5-21-published`, `release-0-5-21-post-tag`; plus `dead-ends.tsv`,
PERFORMANCE-POLICY §2, and the draft gates of the open, idea and blocked claims.

**Descriptive, not registered.** Both runs below had already been read by their authors. Nothing
here is a verdict. No frozen verdict changes (C2). The note re-reads existing data cold and prices
the bar that later rules will freeze.

## Evidence, re-read cold

Two CI Benchmark job logs, fetched by job id. Each per-round row was re-parsed (`*-rows.txt`, the
`ab run` step only), and ab's statistic was recomputed: the geometric mean of the per-round wall
ratios, with a Student-t 95% interval on the logs (`examples/ab.rs` `ratio_ci`). The script is
`analyse.py` and its output is `rows.json`.

| run | head | arms | log sha256 | artifact |
|---|---|---|---|---|
| 46326237980 (job 141545589946) | `1e23bf52` same-binary switch | R `mibz2`, O `mibz2-rle-old`, B `mibz2@base/ab` (base `35838abd`) | `ba040ee4…a8b7` | `06b81860…39de`, matches the registration |
| 46267736117 (job 141361438707) | `cc880911` placebo build | H `mibz2`, B `mibz2@base/ab` (base `7ee1731b`) | `d4b2e7b5…a85b` | not fetched |

Logged walls carry 3 decimals, so cells near 10–20 ms (runs, onebyte, pattern) are quantised by
up to ±5% a round. The recomputed points agree with the published tables to the third decimal
(O/B random 2T 1.029 against 1.030, pattern 2T 1.076 against 1.075; H/B records 4T 1.032 against
+3.2%). **What holds:** the registration's table and row 82's placebo figures, as published.

## What the two layout-only arms show together

Each run carries one arm whose dispatched code is the base's. Only the binary's layout differs:
O/B in the switch run, and H/B in the placebo run.

- **Each misses the 2% bar** ("slower beyond noise and point > 1.02") on 2 and 3 of their 15
  secondary cells respectively: random 2T and pattern 2T, then random 1T, random 4T and records 4T.
  So a null change fails a 2% secondary clause on 2 of 2 observed runs.
- **Per-cell layout offsets are about 2% (sd of log point 0.022 and 0.017) and do not transfer
  between builds:** the correlation of the two arms' points across the 21 common cells is +0.04.
  Layout is a fresh draw per binary, not a fixed bias per corpus.
- **ab's interval does not contain that draw.** Its mean half-width on these arms is 3.2% (log).
  That is round-to-round timing noise inside one pair of binaries. The between-binary term (about
  2%) adds in quadrature, so a cross-binary cell's honest half-width is nearer 4.5%.
- **The policy's own bar clears it.** PERFORMANCE-POLICY §2 rule 3 accepts secondary losses up to
  **5%** (point) and lists them. Across the 30 layout-only cells, one point exceeds 1.05 (pattern 2T
  1.076, the noisiest cell, with a half-width of 7%).

## Relations

1. **One cause under four STOPs.** Rows 79, 86 and 87 (and row 82's attribution) stopped the raw-AVX2
   RLE1 kernels on cross-binary misses of +2.0..+5.1% on `random`. That is inside the layout floor
   above, against a 2% bar that their own registrations chose, stricter than the policy's 5%. The
   same-binary switch then showed no mechanism loss (R/O random 0.996, 0.987, 0.994). The verdicts
   stand as scoped (C2). What they measured was layout, and they rule nothing out.
2. **Row 82's inference does not hold.** It read "the placebo build missed by less than 2%, so the
   head's loss is the mechanism's". Offsets that are uncorrelated between builds cannot be
   subtracted across them. A different build's placebo bounds the spread, not the head's offset.
   Only a same-binary arm (a run-time switch, as `rle1-unrle-runtime-switch` built) holds layout
   fixed. `dead-ends.tsv` is append-only, so this note, not the row, carries the correction.
3. **The bar is being re-frozen now.** Five unfrozen drafts carry it: `rle1-raw-unrle-adopt` (held
   live; its draft calls "≤ 2% slower beyond noise" PERFORMANCE-POLICY §2, though rule 3 says
   5%), `low-thread-open-unification` ("no secondary corpus > 2% slower"), `scanner-two-lane-interleave`
   ("no guard > 1.02x"), `mtf-fold-streaming-admission` ("every guard CI upper ≤ 1.02") and
   `segmented-scratch-rss-trim` (`t_ci95_lo > 1.020` on any of the 6 guards). The *upper ≤ 1.02*
   form fails on timing noise alone at a 3.2% half-width, before layout is counted.

## What follows (recommendations to the takers, not new rules)

Choosing before data is what C1a asks. None of this loosens a frozen gate.

- **Mechanism:** attribute a secondary loss only with a same-binary arm (a switch or a feature flag
  read at run time). Never with a placebo from another build.
- **Cross-binary acceptance:** freeze the policy's rule 3 as written (5% point, listed), or a 2%
  bar on the lower bound plus 2σ_layout (about 1.04), or count misses across cells against the 2–3
  of 15 a null run produces. Do not freeze "CI upper ≤ 1.02" on guards.
- **A cheaper control:** ab could run an A/A arm (a second build of the base with a different
  function order, such as a shuffled link order) in every PR bench. That would measure the floor per
  run instead of assuming it. This is a CI change and is left as a suggestion; no claim was opened,
  because consolidation pressure is ELEVATED.

## Caveats

These are two runs on two 4-vCPU AMD runners, and one is an EPYC 7763 placebo run. The per-cell
layout sd comes from 21 cells × 2 builds, and its own uncertainty is wide (roughly ±35%).
Quantisation inflates the noise in the 10–20 ms cells. The i9's layout floor is not measured here.
Row 83 reports one excluding interval in 19 dispatch-identical cells there, which is consistent
with a smaller floor on 16 paired rounds.
