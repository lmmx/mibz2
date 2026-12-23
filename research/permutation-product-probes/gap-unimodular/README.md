# Acquiring the differences, before the tour

## Frozen exploration, 23 December 2026

At 0164e72d0a7fc7e0924d649e4dd2917b80239f30, can a solve on gaps
replace induction, wiring and chase? This is a product proposal and
a test of two constructors. No production edit or physical run.

Let T be LF or a backward first return, p the retained primary, W[i]
the nonempty forward word from T(i) to i. On L itself W[i] = [L[i]].
The reference takes n bytes of the repeated forward walk starting at p,
then applies RLE1 and CRC-32/BZIP2 in order. No cycle assumption at the
interface. For a section the word lengths account for the skipped steps.
Solve x[p] = 0 and x[i] - x[T(i)] = |W[i]| for i != p. Use signed
adjacent differences of x, identify gaps inside each constant-weight
translation excluding p with the corresponding image gaps, retain one
equation per piece and scatter W[i] at x[T(i)] after prefixing. On
failed cycle certification use the reference. Never scatter a partial
solution. Establish exactness, invertibility, bounds and counterexamples.

Example L = bbaa, p = 0 gives T = 2301, two cycles, so the expected
four bytes are abab by repeating the marked cycle. L = baa, p = 0
gives T = 201. The two uncut equations coincide after identifying gaps
0 and 1. One remaining difference is 1, positions are 0,1,2 and output
aab. L = abb, p = 1 consists of three fixed points, output bbb.
Use all binary L through length 8, every p, generic weighted permutations
through size 6, a first-return check, malformed counts and CRC tests.
Any mismatch blocks the proposal pending repair.

Two cost screens on all 431 pinned Wikidata blocks (bench/wikidata.json,
cost-map/results/block-costs.tsv, first 117 Open and last 116 separately,
no fitting, unchanged non-Open). Census once, no timings or cache claim.
1. Explicit signed 32-bit coefficient per nonzero. Bound from below by
the number of terminal gaps in each representative interval, above by
the number of gap classes times the number of rows of the reduced system.
2. Implicit prefix matvec, one 32-bit gap-class ID read per original gap
per application, unpreconditioned single-vector Krylov from the target
RHS. Try to certify a minimum of 128 steps by an independent parity minor
of consecutive powers, with terminal IDs and equations in ascending order.
Charge only compulsory reads via the checked-in atlas seq_read_l1l2_byte
price and separately grant both load ports at the cost-map frequency.
STOP each specified route if even the optimistic port count exceeds all
pass1 through spelling CPU credit on i9 default 10t_direct x4. Full-rank
minor failure means unknown, no extrapolation. If a route survives, try
a native constructor slice within budget. No extrapolation to another
order, fused or differently encoded solve, or another machine.

Budget through 11:20 UTC, 10 native CPU minutes, at most one repaired
census rerun, no root dependency changes. No production or adoption claim.
