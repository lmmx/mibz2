# Rotation first-return construction by modular hit counts

Frozen before implementation and measurements, 2 December 2026.

Question: can Euclidean floor sums build the exact first-return map of
p(x)=(x+d) mod n onto one nonempty interval [lo,hi), with the same finite byte
word W on every source row, without visiting rows or materialising all-row
stopped powers? The existing rotation counterexamples have constant-size input
and output but linear propagation or intermediate metadata.

Sources: return-aware-band-doubling and nested-return-induction product receipts
on master b8bb258154330eb9c7de0265ede431b382117318. Their frozen findings remain
unchanged. Modular counting and interval rotation induction are classical;
no novelty claim for those mathematics is intended.

Contract: integer n>=1, 0<=d<n, 0<=lo<hi<=n; arbitrary finite constant byte
word W, including empty. Every anchor row returns after a positive number of
base steps, preserving its original destination, source-word order, cyclic
order and exact base-step count. Non-coprime rotations and cycles missing the
anchor are legal. A marked-row entry adapter must distinguish an existing
anchor (zero entry steps), a reachable anchor and an anchor-free cycle.
Each output band shares displacement, step count and the repeat expression
W^steps. Output is never stored as an expanded orbit transcript.

Method candidate: floor-sum counts detect a first positive hit by binary
search. The maximum intermediate residue determines how far a source row can
move right without an earlier wrap into the anchor; emit the resulting whole
band and continue. Only band boundaries are evaluated. Constant words use a
repeat descriptor. Source/target shifts and actual output remain charged.

Falsifier: any destination/count/word/cycle/coverage mismatch against an
independent row walker, a counterexample to the proposed <=3 output-band bound,
or construction secretly enumerating rows. If the width argument fails, retain
the counterexample and repair distinctly within this investigation. No decoder
speed, real-corpus value, optimal selector or adoption claim from this probe.

Checks fixed before data: all n=1..24, all d, all nonempty contiguous anchor
intervals, all anchor and marked rows; labels empty, one byte and a multibyte
word. Independently check the floor-sum and modular count routines on a small
complete grid. Add 500 deterministic random cases (seed 20261202, n<=512).
Huge arithmetic cases: singleton anchors for n=2^20,2^40,2^60 and d=1,
plus non-coprime, wide-anchor, interior-anchor and Fibonacci-step cases near
2^60. Verify structural certificates and analytical identities without expanding
huge outputs. Preserve raw deterministic counts separately from resource data.

Budget: 45 minutes implementation/analysis, <=120 CPU seconds and <=256 MiB
for the bounded checker, followed by normal validation and integration inside
the original custody deadline. Counts and resource use are budget observations,
not a benchmark comparison. Success supplies a reusable reference and proof of
its scoped arithmetic cost; failure supplies its exact obstruction. Subsequent
real decoder use needs an actual applicable rotation certificate and paid costs.
