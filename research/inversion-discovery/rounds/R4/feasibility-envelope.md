# R4 feasibility-envelope: the 10 GB/s envelope as a per-component price bound (skeleton, in progress)

## Question
The destination needs Runs->Output <= 119.16 ms x1 pf (a 69.74 ms saving on 188.90). For each design family
(row-identifying with bands as Open; copy/LZ-based; grammar-based; plain traversal), what is the minimal
defensible Runs->Output after every proved lower bound and measured floor from R1-R3 and P9, and what
per-event budget would each remaining component need for 10 GB/s? Which families are provably excluded
(scoped IMPOSSIBILITY), which are not, and which component budgets have slack?

## Plan
1. Collect floors (map/prices.md s0/s3/s4, holes-output.txt) and proved bounds (R1 visit-lower-bound D1/A1 +
   check, R2 identifier-core ceiling, R2 settle-algebra, R1/R2/R3 construction results, P9 realisation).
2. Build a component ledger: necessary output work (CRC, stores, settle), acquisition (pass1 front),
   identification (visits/rows), construction (bands / parse / grammar), expansion.
3. Per family: minimal Runs->Output = sum of proved floors + unavoidable counted events x cheapest defensible
   price; residual budget per event = (119.16 - floors) / events.
4. Count any needed quantities on fresh blocks (fit + held-out), raw outputs in rounds/R4/feasibility-envelope/.
5. Verdict per family with scope.

## Mechanism or bound (exact)
(pending)

## Exactness
(pending)

## Counts
(pending)

## Charged budget
(pending)

## Verdict
(pending)

## Replay
(pending)
