claim: explore--drop-composition-census
by: claude-code
outcome: done
evidence: research/explorations/drop-composition-census/ (results/census.txt, results/price-vm.txt, results/per-block.tsv, lean/DropComposition.lean); corpus SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915; base origin/master 3b82da11a2

**STOP.** The lead composes at drops while wiring: a row whose target's link is already final absorbs that target, so the target leaves the tour.

What holds:

- **Exactness.** All six variants are exact on 233/233 Open Wikidata blocks. They are two write orders (row, and shipped wiring order) by three caps (literal pair, inline ≤ 16, unlimited).
- **Lean.** `orbitOutput_absorb` and `orbitOutput_absorbAll` are proved for any admissible schedule, using only the three standard axioms.
- **Visits removed.** 26.83% (literal pairs), 43.41% (inline ≤ 16) and 49.56% (unlimited).
- **New combinatorial fact.** The shipped wiring writes literal rows in row order. Its loop is therefore already M-17's Gauss–Seidel schedule for literal pairs.
- **Free-operation bound.** 7.7 ms wall (literal pairs) to 12.4 ms (inline ≤ 16) against S* at 98.64 ms.

Why it stops:

- **Paired price.** On one pinned VM core over 9 rotated rounds, total cost against plain was 1.58× (literal pairs), 1.92× (branch-free) and 2.56× (inline ≤ 16). The literal-pair arm added 76 ms of wiring to save 15 ms of tour per Wikidata ×1.
- **Break-even.** Composition must cost at most 0.71 ns per literal row on the VM and 0.85 ns on the i9 model. That is below the 0.76–1.2 ns independent-gather floor (`packed-pair-walk-l3`).
- **No per-piece rescue.** Only 19.9% of absorbed rows lie in contiguous pieces of 8 or more. Even at zero cost that caps the rescue at about 1.5 ms of wall time.

Not a hardware result; no i9 run is warranted.

Also screened on paper and stopped: deleting the magic scan before Open (≤ about 1 ms wall, and it serialises block starts).

Reopen only on one of these:

- a per-band eligibility certificate;
- a measured i9 gather-plus-lookup at 0.85 ns or less per literal row.

Journal: `docs/journal/2026-12-21-drop-composition.md`.
