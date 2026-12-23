# Quotient-digit constructor, frozen before data

Base 0164e72d0a7fc7e0924d649e4dd2917b80239f30. Standalone research.
Source is a validated non-randomized block's sorted in-use byte alphabet,
Huffman output symbols through (excluding) EOB, primary and expected block CRC.
Ψ maps sorted rank x to stable last-column position y. Spell L[y], move to y,
repeat n times even on short cycles, then parse RLE1 and check CRC.

Can one arithmetic map on original rows recover **both** many output bytes
and the end row without building any links? Try
a*x+b = n*q+y with a = alphabet size ≥ 2, 0 ≤ b < a < n,
q the sorted rank of L[y]. Detect from the compressed symbols, no prior LF.
The probe will compare explicit stable rank and a guarded exact shortcut with
fallback. Check the edges, cycles by pointwise equality, all primary outputs,
RLE1 failures and CRC. Include periodic, multiple cycles, malformed streams,
dense non-Open and counterexamples to relaxing hypotheses. Prove arithmetic,
and test the generalization to sparse exceptions. Distinct from the atlas
run-gcd quotient (preserved residues, every run inflated) and rotation-return
floor-sum (slope one, return to one interval). This is an expanding slope,
no restriction to a retained prefix. Closure decay motivates generating the
labels as digits instead of tabulating powers. No change to existing STOPs.

* Exhaust binary last columns to length 12 and ternary to 8, compare all
  marked rows. Also cross-check at least one large full-cycle example
  against an independent parser/checksum. Exact mismatch blocks timing until
  repaired and recorded. Check a standalone Lean digit-fold law with 4.37.1.
* Screen all 431 Wikidata blocks, report first 117 / last 116 Open separately
  (same split as ideal-permutation-structures) plus non-Open. Use checked-in
  cost-map results all-corpora-blocks.tsv, block-costs.tsv and i9-prices.json.
  No fit. Charge one explicit fallback link per escaped row on full cycles,
  allow up to 16 independent maps with free selector, free accepted edges
  and free construction in an optimistic count. STOP this hybrid for Open
  if even those links at the map's eight-lane Open L2 rate cost more than
  deleting Pass 1 through spelling. Show L1 and break-even sensitivity.
  No claim on different prices or architectures. If it survives, inspect
  boundary, metadata, selector and acquisition costs before any further work.
* Establish a first standalone online constructor + actual consumer diagnostic
  on one pinned Linux VM thread, rustc -O -C target-cpu=native, warm,
  2 warmups then 9 alternating paired rounds. Control is MTF/RLE2, explicit
  stable array and single-lane tour. Arm detects directly from symbols,
  packs at most 8 digits per transition with at most 4096 word entries,
  falls back to control. Both include eager allocation, validation, output,
  RLE1 and CRC. Report raw construct, consume, total and storage. No inference
  to production. Compare full cycles (n,a,b) = (531441,4,1), (390625,6,1),
  primary 0. Use low sorted alphabet bytes to bound expansion. Include one
  actual full Wikidata block from each half and a dense non-Open text guard,
  untimed parity first. A synthetic candidate requires lower total median
  and ≥8/9 wins on **both** exact-hit cells, never a decoder PASS. No fitting,
  timing retries or i9 queue. At most one distinct rescue after a failed arm,
  freeze it separately. No production code, no catalogue change.

## Follow-up after the primary count and native screen

The real 48 non-Open r=n blocks are unresolved by the run bound.
Check them all without timing from the original windows, identify the true
hits by the defining stable-sort equation and cross-check the Rust detector,
output and CRC. Also weaken the negative result's hypotheses. Permit up to
16 affine predictions per run, each slope 2..256, unrelated intercepts
per run and arbitrary labels. Give every match free. Apply the same
one-link-per-miss and L2 screen, no further timing. No new rescue after this.
