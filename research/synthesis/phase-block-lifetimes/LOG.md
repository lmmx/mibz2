# Phase-round block lifetimes

## 2026-12-08 — prospective contract

Source: c3f6f0b5fb08df07b56e0ce61980139085f91b16, journal
`docs/journal/2026-12-08-routing-and-spelling/`, T29 and the 18:25 exchange.
Question: in the reference itinerary-aware phase policy, is total positive block
band growth small relative to the initial count, and do block-created records
survive only a bounded number of subsequent phase rounds?

No throughput claim; this is an exact synthetic diagnostic. Budget: 90 minutes
wall, at most 10 minutes of local Python compute per sweep, no workstation.
Inputs: journal families, increasing tiers/minimal-stratum/two-storey sizes,
small single-cycle binary/ternary columns, and seeded single-cycle permutations.
Stop on a reproducible counterexample or a bounded census; no finite census
will be reported as an asymptotic proof.

Metrics frozen before measurement:
- P_split = sum(max(d_after - d_before, 0)) over block rounds, the net positive
  growth sufficient for the exchange's bound when pair rounds are neutral.
- Literal record identity: a new band inherits an old record only if all its
  rows came from that one old band and each retains its exact original-row
  return target and itinerary. If several such fragments exist, the largest
  (leftmost on ties) retains the record; other fragments are births. Changed
  words or merges create fresh records, tagged block-composite or pair-composite.
- A block-born record means any fresh record at a block round. This is a gross
  population distinct from P_split. Report lifetime in all rounds and phase
  rounds, plus whether its birth occurred on a net-growth block round.
- Assert sum(record lifetimes) = sum(d_t); verify each first-return map and
  itinerary against a direct walk of the original permutation, and check the
  instrumented trajectory against the unmodified phase reference.

The source's longest-phase greedy tie order is retained. The final singleton
is terminal and excluded from scanned-band lifetimes. No edits to the journal
reference scripts; implementation/results live in the acquired investigation
root because it is the owned write surface.
