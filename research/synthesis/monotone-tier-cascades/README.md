# One cut per queue for descending literal chains

## Pre-data contract, 23 December 2026

Investigation `grothendieckian-synthesis--monotone-tier-cascades`, form (d).
Base 0164e72d0a7fc7e0924d649e4dd2917b80239f30. Can one threshold on
a sorted literal stream certify the domain of recursive composition,
while a static mixed-radix vocabulary replaces online interning?

* Sources at base are `research/lean-bwt/LeanBwt/LiteralMonotone.lean`,
  `docs/journal/2026-12-22-psi-closure-decay.md` §§2,6,
  `docs/journal/2026-12-19-atlas-paper-pricing.md`,
  `docs/journal/2026-12-20-{decoder-algebra,bulk-operation-synthesis,cegis-superoptimisation-and-lean-costs}.md`,
  `docs/site/stages/wiring.md` and `research/cost-map/{plan.py,results/block-costs.tsv}`.
  Also #3869 at 639d5fec7c7496935415424a232991ac8d7cdfd9,
  `docs/journal/2026-12-21-drop-composition.md`.
* Compare ordinary Open visits to ordered tiers of 12, 16, 24, 32, 48,
  64 most frequent literal labels on the first 117 Open blocks. Try
  all contiguous partitions in ascending and descending byte order
  into two through five nonempty tiers with product of (size + 1)
  at most 4096. Protect mark and 15 spaced anchors. Search by exact
  adjacent-pair counts, then count actual queue and table work for
  the best coverage per depth (ties by smaller table then enumeration).
  Validate unchanged on last 116. No per-block policy fit.
* Compare every selected program to the finite n-byte plain tour,
  RLE1 output and BZIP2 block CRC on all 233 Open blocks, canonical
  `bench/wikidata.json` SHA-256. Check all binary columns up to 8 and
  every primary with small alphabets and short retained-run limits,
  including multiple cycles, errors, clipped words and refusal.
  Reject on any mismatch. Keep all failed conjectures. The other 198
  blocks stay on the original path. No changes before Open admission.
* Screen only. For 99.13 ms S* from §1 take the §6.5 linear 1.39 ns
  chase and at most the working hypothesis 0.52 ns short spell per
  removed visit. No credit for wiring, induction, settlement, output
  or CRC. Charge 0.104 × 4 × 0.8359 wall ms per CPU ms ×1 saved across
  stages. Report the necessary constructor budget for 3% wall, and a
  sensitivity at the prior patch's gather-and-blend increment
  (0.097 ns per retained row / 0.1979 gathered fraction) plus explicit
  split and storage costs. Never treat these transfers as measurements.
  Only a held-out projected 3% with all charges and exact semantics
  can justify an engineering probe. Report unknown costs as such.
* Up to 40 minutes local research, no workstation spend, production
  edits, target-machine claims or adoption. A negative price ends this
  implementation. Preserve the laws, exact counterexamples, executable
  reference, counts and one delta under ordinary gates.
