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

## Initial census and adaptive family check

The first exact sweep (729 exhaustive single-cycle columns, 128 random
single-cycle permutations, 27 named cases) found Fibonacci-610 has d0=2 but
P_split=6. Its count trace repeats 2 -> 3 -> 2, and every block-created record
lives exactly one phase. This suggests P_split itself is unbounded at fixed d0,
even while excess-band lifetimes are minimal. Before extending: test two-run
columns with consecutive Fibonacci run lengths through total length 28,657,
assert the observed recurrence against symbolic run lengths and derive it.
Use the original budget; retain both successful and failed recurrence checks.

## Result

The q=1..10 Fibonacci extension passed, with n=5..28,657, R=2q+1,
P_split=q, sum d=5q+2, and each of q block-created records alive for one
phase. The two-run recurrence proves the family for every q (README.md).
This refutes P_split=O(d0), but not the work target: d0=2, max d=3 and
sum d=Theta(log n). All initial-census output was regenerated identically
while adding fibonacci.json; commands and source remain reproducible.
No general constant-lifetime claim is made.

An independent overlapping investigation was noticed by custody after both
had started. Its later holder released that duplicate scope and preserved
919153d9bf5badd706a0a782b21765c9b0544882. Read its README and output: its
stricter split identity yields twelve one-round records for Fibonacci-610
versus six here, but both net and parent-child excess counts equal six.
Added explicit proof-chart validation for both equal-mass phase choices; no
change to the policy or recorded measurements.

Final replay: all 30 recorded data files match byte-for-byte after adding the
proof-chart checks. `frontier.py check`: 0 errors, 0 warnings. This is one
completed bounded mathematical contribution; the surviving general lifetime
question is recorded, not admitted as another obligation.
