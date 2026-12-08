# Fragmentation census (swarm task T11)

Investigation `grothendieckian-synthesis--fragmentation-census`, run 20261208T181813Z-ab99f2.
Task T11 of [routing and spelling, 17:01Z](../../../docs/journal/2026-12-08-routing-and-spelling/README.md).

## 1. Registration (frozen before any census output)

**Question.** For the recorded one-cell right-handed Rauzy schedules on all 233 Wikidata blocks
of at least 65,536 rows (`2026-11-15-width-orders`), compute k_d, the number of cells in each
atom A_d of the initial common refinement. Which atoms split; how does a split relate to the
connection length ℓ(γ_{s(c)}) at the paid move and to the atom's width; and does
U = Σ_{d≠d*}(k_d − 1) + k_{d*} reproduce the recorded excess 1.279r − 1.220r?

**Schedules.** Policy 1 (`reducing_then_largest_cell`, the recorded 1.279r schedule), policy 0
(`reducing_then_right`, free first then the right end) and policy 6 (`right_end`, Cells' order),
replayed by the archived simulator `width_orders.rs.txt` with its stepping unchanged.

**Objects (fixed coordinates, rows never renumbered).**
- Atoms: the r₂ intervals of [0, n) between consecutive points of {0} ∪ T₀ ∪ B₀ ∪ {n}, the
  initial top and bottom ends.
- Cell of a step at coincidence c: [c − min(λ_a, λ_b), c). d*: the atom of the terminal row.
- s(c): the start of the narrower tile. ℓ: the number of gaps of the connection through s(c),
  iterated with π from a bottom start to the first top cut, or with π⁻¹ from a top start to
  the first bottom cut, on the exchange current at the move. Not computed for ties.
- Landing p of a paid move; its atom is the atom split.

**Exactness gates (a block failing any is void, and the census is not reported):**
1. the simulator's own checks (final word a rotation of the block; S = floor + not_reducing);
2. every cell lies inside one atom;
3. Σ_{d≠d*}(k_d − 1) + k_{d*} = not_reducing (Theorem 2);
4. per atom, k_d + [d = d*] = 1 + (paid landings in A_d), and each landing's rows p − 1, p lie
   in one atom;
5. every non-tie move has ℓ = 2 iff it is free (Proposition 3).

**Reported.** Per block and pooled: r, floor, S, U, split atoms; k_d distribution; atoms, split
atoms and extra pieces by atom width (powers of two); ℓ at paid moves against ℓ at free
non-tie moves and against the atoms' initial connections; landing-atom width against the
width of all atoms, by atom count and by rows. No decision rule: this is a census of exact
counts, with no timing.
