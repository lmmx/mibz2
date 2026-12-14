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

## 2. Material and how to regenerate

- Corpus: `bench/wikidata.json`'s `wikidata.bz2` (SHA-256 `82f65ace…9915`), rebuilt from the
  `bench-data` windows; the 233 blocks of at least 65,536 rows, exactly those of
  `2026-11-15-width-orders`.
- `fragmentation_census.rs`: the archived simulator's stepping and schedules, plus the census.
  `cp fragmentation_census.rs examples/ && cargo run --release --example fragmentation_census --
  corpora/wikidata.bz2 1 65536 1,0,6 > census_wikidata.jsonl` (about 3 minutes on 4 cores).
- `census_wikidata.jsonl.xz`: one line per block and schedule (699 lines). `summarise.py` pools
  it and cross-checks S, U and the floor against the recorded `wikidata.jsonl`; its output is
  `summary.txt`.

## 3. Results (C: counted, exact for this input)

**Every gate passes on 233/233 blocks under all three schedules.** The simulator's S, U and floor
equal the recorded `width-orders/wikidata.jsonl` on every block. Every cell lies inside one
atom; every atom except d*'s holds at least one cell; per atom, pieces = 1 + paid landings, and
each landing is interior to one atom. Every one of the 3,336,099 strict free moves per schedule
has ℓ = 2 and every paid move ℓ ≥ 3 (Proposition 3). In every block, ties = r − 1 and strict free
moves = r₂ − r, for every schedule (the 17:01Z corollary F_strict = r₂ − r): schedules differ
only in their paid moves.

### 3.1 U reproduces the excess exactly

| schedule | S/r | floor/r = (r₂ − 1)/r | U/r = Σ(k_d − 1) + k_{d*}, over r | U |
|---|---:|---:|---:|---:|
| free first, else largest cell (recorded) | 1.2788 | 1.2203 | **0.0585** | 886,071 |
| free first, else right end | 1.4555 | 1.2203 | 0.2352 | 3,561,421 |
| right end (Cells') | 1.8122 | 1.2203 | 0.5919 | 8,962,255 |

U equals the 886,071 geometrically paid moves of 17:01Z (ChatGPT §2) and S − floor on every block.

### 3.2 Which atoms split

| schedule | atoms split | atoms whole | rows in split atoms | extra pieces per split atom | max k |
|---|---:|---:|---:|---:|---:|
| largest cell | 407,454 (2.21%) | **97.79%** | 14.06% | 2.17 | 1,564 |
| free, right end | 503,492 (2.72%) | 97.28% | 12.53% | 7.07 | 3,058 |
| right end | 1,061,097 (5.74%) | 94.26% | 27.18% | 8.45 | 5,656 |

- **The 17:01Z bound (at least 95% of atoms whole) is met with room:** 97.8% under the recorded
  schedule. 75.2% of all atoms have width 1 and cannot split (a landing is interior to its atom).
- **A bad schedule fragments the same atoms again, not more atoms.** Right end against largest
  cell: U is 10.1× larger, but split atoms only 2.6× more. Extra pieces per split atom rise from
  2.2 to 8.4; atoms of width ≥ 8,192 carry 931 extra pieces each under the right end.
- **Under the recorded schedule the residue is concentrated but has a long tail.** 278,052
  atoms split once (31.4% of U); the 11,492 atoms with k ≥ 10 (0.06% of atoms) carry 28.7% of U,
  and the 788 with k ≥ 50 carry 9.0%.
- **d\*.** The terminal row's atom has width 1 in 162 of 233 blocks; Σ k_{d*} = 372.

### 3.3 Atom width

Recorded schedule, by width bucket [2^i, 2^(i+1)):

| width | atoms | share split | extra pieces per atom | share of U |
|---|---:|---:|---:|---:|
| 1 | 13,887,240 | 0 | 0 | 0 |
| 2–3 | 1,971,804 | 6.1% | 0.06 | 14.2% |
| 4–7 | 950,012 | 9.1% | 0.12 | 13.0% |
| 8–15 | 718,733 | 9.5% | 0.17 | 13.4% |
| 16–31 | 428,462 | 11.1% | 0.24 | 11.8% |
| 32–63 | 215,413 | 15.2% | 0.43 | 10.4% |
| 64–127 | 110,754 | 18.5% | 0.75 | 9.3% |
| 128–255 | 64,869 | 18.6% | 1.08 | 7.9% |
| 256–511 | 46,402 | 17.7% | 1.37 | 7.2% |
| 512–1,023 | 45,610 | 13.4% | 1.37 | 7.1% |
| 1,024–2,047 | 22,162 | 17.7% | 1.46 | 3.7% |
| 2,048–4,095 | 13,807 | 16.8% | 1.28 | 2.0% |
| ≥ 4,096 | 2,433 | 11.8% | 0.57 | 0.2% |

The chance of splitting rises with width to about 18% at 64–2,047 rows and then falls; extra
pieces per atom rise to about 1.4. Because narrow atoms are so numerous, **U is spread across
widths**: atoms narrower than 16 rows carry 40.5% of it, narrower than 64 rows 62.7%. Wide atoms
are not where the recorded schedule pays.

### 3.4 Connection length at the paid move

| schedule | paid at ℓ = 3 | ℓ ≤ 7 | mean ℓ | corr(log ℓ, log landing-atom width) |
|---|---:|---:|---:|---:|
| largest cell | **33.1%** | 72.0% | **8.7** | 0.12 |
| free, right end | 13.6% | 50.0% | 13.9 | −0.02 |
| right end | 16.2% | 50.1% | 24.3 | −0.06 |
| initial connections with ℓ ≥ 3 (reference) | 11.3% | — | 85.2 | — |

(Correlations are weighted over power-of-two buckets.) ℓ = 3 is the shortest a paid move can
have: one more retired gap and it would have been free. **The largest-cell schedule pays at
near-free corners**: a third of its paid moves are at the minimum, three times the initial
spectrum's share, and its mean is a tenth of the initial ℓ ≥ 3 mean. The other two schedules pay
at connections about as long as the spectrum offers. Connection length and landing-atom width are
nearly independent; under largest cell, ℓ = 3 payments land in narrower atoms (53.6% narrower than
16 rows, against 34% for ℓ ≥ 4).

## 4. Reading

- Theorem 2 holds at scale as an identity: the recorded 1.279r − 1.220r **is** Σ(k_d − 1) + k_{d*},
  and the per-atom form (pieces = 1 + landings) holds on every one of 18,477,701 atoms per
  schedule.
- For the "leap" of 17:01Z: under the recorded schedule 97.8% of atoms leave whole and are one
  rule each, preallocatable before inversion. The residue is 2.2% of atoms holding 14.1% of rows.
- Schedule quality is about **which corners are paid**, not about which atoms are touched: the
  good schedule pays at short connections (ℓ = 3 for a third), the bad ones repeatedly re-split the
  same atoms. That supports a paid-choice rule keyed on ℓ(γ_{s(c)}) (17:01Z's "shortest adjacent
  connection" policy, slightly behind largest cell on small columns) as a T10/T13 variant; this
  census does not test it.
- Caveats: counts only, no timing; ℓ is measured on the exchange current at each move, by direct
  iteration of π or π⁻¹ (exact, not estimated). Width buckets use initial atom widths.
