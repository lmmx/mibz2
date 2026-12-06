# Signed labelled bands: frozen exploration contract

Claim: permutation-product-discovery--signed-band-composition

Baseline: b7f148af86884ce94cba995cdf672066dedbcd0f. Primary source:
frontier/atlas/products/2026-12-01-labelled-band-composition.md (read again at
7c32a375bcde1c42ee4473f7c26124de9abc6935, the acquired provenance pin).

Question: extend exact labelled interval composition from translations to
integer isometries x -> s*x+d, s in {-1,+1}. Does the additive raw-piece bound
survive? Can reflected bands reduce representation size for BWT-derived forward
powers or first-return maps with exact, constant emitted words?

Contract: finite permutations on original coordinates [0,n), full source and
image coverage, nonempty intervals, finite ordered source-label words, arbitrary
cycles and fixed points. Composition emits U(x) followed by V(p(x)); reflection
changes coordinates, never reverses output words. Reject malformed covers,
images, signs and coordinates. Compare every output query with a dense oracle.
Sparse first-return checks retain original coordinates and skip cycles disjoint
from the nonempty anchor set. They are theorem checks, not a constructor.

Pre-data hypotheses and decision rules:
1. Source/image intersection yields at most Bp+Bq-1 pieces (also at most n).
   Prove this bound and exhaust finite permutation/label pairs through n=4,
   including every singleton orientation in a separate small panel. A mismatch
   refutes the implementation or proposition and is retained if found.
2. A generic constant-label reflection gives a structural size witness: one
   signed band versus n translation bands. This is not a timing witness.
3. BWT FL is increasing within each F-symbol bucket. Equal ordered emitted words
   may therefore force order preservation for powers and first returns, excluding
   every genuine reflected equal-word band of width >=2. Prove or refute that
   precise obstruction. Check all binary L arrays through n=8 and ternary L
   arrays through n=6, powers k=1..2n; all anchor subsets through binary n=6 and
   ternary n=5. Include periodic and multicycle FL, not just primitive texts.
4. Apply no claimed lower bound to unlabelled maps, non-order-preserving coordinate
   conjugacies, or variable per-row label reconstruction. Mapping and reconstruction
   remain payable. A generic witness cannot be called a BWT decoder improvement.

Budget: at most two active hours, 600 seconds total checker CPU and 512 MiB
checker resident memory. Stop if the scoped obstruction settles the BWT question
and the generic operation is exact. No timing comparison, real corpus benchmark,
production/unsafe code, workstation run, catalogue import or spending change.
One receipt, runnable reference/checker, raw output and delta; no new obligation
unless the evidence establishes a concrete distinct ownership need.
