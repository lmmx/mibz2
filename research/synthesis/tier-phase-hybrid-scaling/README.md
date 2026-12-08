# Tier phase rounds: compatible random completion does not remove the growth

Journal question T27, 8 December 2026. **The phase-first hybrid improves on
phases at k=48 and 64, but fails the frozen finite extension rule for every
seed.** Unrestricted random stretches use fewer rounds and productions at both
sizes. These finite observations neither prove nor refute an O(log n) bound.

The exact operation is first-return induction on a single-cycle labelled
permutation, retaining full original-label itineraries. A hybrid pair round
first commits the journal's greedy end phases, then chooses the best of sixteen
random completions of the remaining source/target roles and includes every
compatible end-touching stretch. The full definition, seeds, inputs, checks and
finite budget were frozen in [PROTOCOL.md](PROTOCOL.md), commit `96e11e9bf`,
before the checker or results existed. The source pin is
`c3f6f0b5fb08df07b56e0ce61980139085f91b16`.

The closest prior attempt is
[`phase_rounds_check.py`](../../../docs/journal/2026-12-08-routing-and-spelling/phase_rounds_check.py),
which stops at k=32 and does not implement the hybrid. Its phase and stretch
summaries are reproduced exactly by the controls here. The new result is the
larger finite extension, explicit hybrid semantics, and a certified obstruction
to completing already chosen phase roles.

## Frozen comparison

Ranges cover seeds 9, 19 and 29; phase is deterministic. Initial bands are 4k,
and n = 2(k² + 2k − 1). `sum d/d₀` charges every round's current band population;
production counts preserve itineraries rather than only translation geometry.

| k | n | policy | rounds | rounds/log₂ n | sum d/d₀ | productions |
|---:|---:|---|---:|---:|---:|---:|
| 32 | 2,174 | phase | 27 | 2.435 | 15.98 | 748 |
| 32 | 2,174 | stretch | 20–21 | 1.804–1.894 | 12.32–12.56 | 464–512 |
| 32 | 2,174 | hybrid | 19–21 | 1.714–1.894 | 9.73–12.01 | 499–583 |
| 48 | 4,798 | phase | 37 | 3.026 | 22.63 | 1,763 |
| 48 | 4,798 | stretch | 23–25 | 1.881–2.044 | 14.14–15.17 | 775–838 |
| 48 | 4,798 | hybrid | 30–35 | 2.453–2.862 | 16.33–20.58 | 1,323–1,767 |
| 64 | 8,446 | phase | 43 | 3.297 | 25.66 | 2,383 |
| 64 | 8,446 | stretch | 26–27 | 1.993–2.070 | 14.77–16.61 | 1,067–1,106 |
| 64 | 8,446 | hybrid | 30–32 | 2.300–2.453 | 16.15–17.92 | 1,298–1,497 |

All 56 tier runs stay at or below d₀ bands and use zero fallbacks. The hybrid
adds positive mass beyond the phases (1,882–2,317 total rows at k=64); the failure
is not caused by a hybrid that never activates. At k=48 seed 29 it even uses four
more productions than phases, despite two fewer rounds. Band neutrality and
fewer rounds do not guarantee fewer productions.

For seeds 9, 19 and 29, the largest hybrid rounds/log₂ n through k=32 is
respectively 1.945, 1.714 and 1.945. Both larger sizes exceed each corresponding
threshold. This is the precommitted negative screen, not a fitted exponent or a
universal lower bound. In particular the hybrid ratios **decrease** from k=48
to k=64; calling the finite results proof of superlogarithmic growth would be
incorrect. [summary.csv](summary.csv) contains every frozen case, and
[rounds.csv](rounds.csv) contains all 1,049 tier-round transitions.

## A precise limitation of phase-first completion

A prospectively recorded diagnostic in [LOG.md](LOG.md) replayed the six large
hybrid trajectories. For each pair state, let P₀ and Q₀ be the roles committed
by the selected phases. Every completion must exclude an atom (a,b) when
`a in Q₀` or `b in P₀`. Summing the masses of all other non-self atoms is an
upper bound even if the completion could ignore the end-touch condition.

In the frozen 16-trial seed-9 diagnostic, one of 187 states yields a legal
unrestricted stretch batch larger than this permissive bound. It is an
eight-row state of k=48, seed 19, round 26 (zero-based),
with eight itinerary bands. In current row coordinates its permutation is

```text
(2, 3, 4, 5, 6, 0, 7, 1).
```

Every gap is a corner. The phases select the three unit atoms
`(2,4), (5,0), (7,1)`, fixing P₀={2,5,7}, Q₀={0,1,4}. The other five atoms
conflict with these roles, so **no compatible completion can remove more than
three rows**, regardless of its random seed or number of trials. Yet the four
unit atoms `(0,2), (3,5), (4,6), (7,1)` form a legal non-chaining batch: source
roles {0,3,4,7} and target roles {1,2,5,6} are disjoint, and each atom is a whole
segment. This batch removes four rows without increasing the band count.

[role_lock.json](role_lock.json) preserves this certificate and its original
kept-row identities; [role_lock.csv](role_lock.csv) preserves all states. This
proves a local limitation of mandatory phase commitment. It does **not** explain
all larger-case degradation or prove a lower bound on whole trajectories.
Increasing only the hybrid's number of role-completion trials cannot repair
this witness. A policy permitted to replace phase choices is a distinct next
question; its long-run round and production trade-off remains unmeasured here.

## Verification and use

```sh
python3 -I research/synthesis/tier-phase-hybrid-scaling/check.py
python3 -I research/synthesis/tier-phase-hybrid-scaling/role_lock.py
```

Python standard library only. The first command recreates the two main CSVs and
[manifest.json](manifest.json); the second recreates the diagnostic CSV and
certificate. Run at this contribution's source pin or verify the source hashes
in the manifest when using a later checkout.

The checker visits all single-cycle binary columns through length 7 and ternary
columns through length 5 (116 columns, 348 policy executions, 929 rounds). It
also checks every state of all 56 tier runs. After each operation it recomputes
first returns from the **original permutation**, checks exact ordered original
label words, cycle coverage, source/target role separation, retained rows, and
pair band neutrality. Phase/stretch aggregate controls match the imported
journal implementations. All 1,978 transitions pass; final itineraries have
exactly n labels and productions never fall below the journal's r₂−1 floor.
The diagnostic independently checks the better witness batch against the same
original-coordinate oracle.

This is a reference operation and falsifier for a parallel acquisition policy.
Its Python tuples explicitly store itineraries and its row-level oracle scans
the original cycle; neither is a proposed production representation. It supplies
no target-machine wall time, construction saving, RLE1/CRC pricing, or Wikidata
claim. The computational consequence is narrower: preserve alternatives to
phase commitment when seeking a low-depth band-neutral constructor, and price
productions and cumulative bands as well as rounds.

## Independent adversarial review

An independent review re-executed `check.py` and `role_lock.py` from scratch,
reproducing `summary.csv`, `rounds.csv`, `role_lock.csv` and `role_lock.json`
byte-for-byte across all 1,978 checked transitions and 187 diagnostic pair
states, and verified every figure reported above and in the delta against the
CSVs.

- **Exhaustive check of the 8-row witness:** direct first return from
  `tier_double(48)` onto `kept_rows` reproduces `(2, 3, 4, 5, 6, 0, 7, 1)` with
  eight distinct itineraries. Enumerating all 256 bipartitions confirms that
  unrestricted legal stretch batches reach mass 4 (`(1,3), (2,4), (5,0), (6,7)`
  as well as `(0,2), (3,5), (4,6), (7,1)`), while every completion compatible
  with `P₀={2,5,7}`, `Q₀={0,1,4}` removes at most 3 rows even under the `full`
  policy.
- **Sensitivity audit of the 187 pair states (post-hoc, frozen records
  unchanged):** running 256 unrestricted stretch trials (seed 12345) per state
  on the same 187 frozen pair states finds **at least 4** states where a legal
  band-neutral unrestricted stretch strictly exceeds `compatible_upper_bound`,
  all verified against the original-coordinate oracle and `d′ ≤ d`:
  - `k=48`, seed 9, round 21: 206 rows, 66 → 65 bands, phase = compatible bound
    = 75 vs unrestricted = 76 (shows role-lock is not restricted to small
    endgame states);
  - `k=48`, seed 19, round 26: 8 rows, 8 → 4 bands, 3 vs 4 (frozen witness);
  - `k=64`, seed 19, round 27: 6 rows, 6 → 3 bands, 2 vs 3;
  - `k=64`, seed 29, round 29: 6 rows, 6 → 3 bands, 2 vs 3.
  Hence the frozen 16-trial diagnostic count of 1/187 is a lower bound; the
  frozen verdict and local-obstruction claim stand.
