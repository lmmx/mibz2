# Ordered phrase columns before building the return map

24 December 2026, pre-data freeze. Investigation
`decoder-composition--ordered-phrase-column`, at
`1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b`. This log is append-only.
Keep the [0.5.35 release profile](../../cost-map/README.md), the historical
stale matrix and the original verdicts.

## Question and changed assumption

Can we delete expensive **rows and their construction** before making
a thin queue, while recovering every byte and retaining the CRC and
error contract? Replace the original last column by a stable last
column of variable-length phrases. At a strict rise in ordered byte
classes suppress the intervening row. Prefixes arrive via the letter
slices of L, with no row-level LF, allocated link or shortcut query
as input to the proposed constructor. Test strict falls too. Reapply
the same run threshold 16 on the new column, in token coordinates.
Pay for converting tokens to original bytes. An origin inside a phrase
needs a marked position and skip. All original cycles count, including
unreachable ones in construction. The output is exactly n coded bytes
from the original marked cycle, then the original RLE1 and CRC rules.

Closest comparisons are the [F-bucket and digram STOP](../../../docs/journal/2026-11-24-algorithm-level/bwt-digram-return-map/results.md)
(post-map chase or selective threshold), [three-gap intervals](../rank-gap-streams/intervals/README.md)
(whole groups on a fixed kept set), [closure decay](../../../docs/journal/2026-12-22-psi-closure-decay.md)
(ordered rewrites in a wired graph), #3929 at 45291878d40e (alphabet DAG
on Open rows), #3917 at 321d85f1fb27 (fixed physical slots), and
[#3963](../../permutation-constructor-probes/radix-inline-wire/README.md)
(single-pass packed links, 26.53% fewer visits yet full slots). None
of their stopped mechanisms is retried. The new claim changes the
input of elimination itself. The [selective product](../../../frontier/atlas/products/2026-12-02-selective-partial-contraction.md)
leaves a one-byte fallback too dear, so also charge all residual
tokens here.

## Frozen exploration

* Exact controls are the stable LF permutation of **any** column, the
  ordered marked walk, original block expansion, checksums and the
  route in the decoder at the pin. Scalar oracle may know the full
  permutation. The constructor may use only actual capped runs, byte
  totals, primary and bounded scratch. A lost mark, wrong expansion,
  incorrect error or counter disagreement invalidates the affected
  evidence until fixed and replayed. Check exhaustive binary and
  ternary columns, periodic and disconnected cycles, all tiny marks,
  deliberately unsorted partitions, and real Open and non-Open inputs.
  Keep the production path intact on refusals and non-Open routes.
* Pin canonical Wikidata x1 to
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
  Train on the first 117 Open blocks. Lock decisions and predictions
  before the last 116. x4 is four copies, including 198 other blocks
  per copy. Check the five other inputs in `cost-map/census_corpora.py`.
  Use distinct dump windows c00 and c07 as additional transfer tests
  if warranted. No selection by corpus identity. Retain raw counts
  and any timings, input and implementation pins.
* Oracle arms for both senses use monotone tiers with boundaries
  (a) every byte, (b) before each byte 48 through 58 inclusive,
  (c) before 48,53,58,97,103, (d) before 53. A single tier must
  reproduce the original Open counts. Calculate exact fragment
  balance, changed queue mass, strips, elimination steps, sealed
  bands, and long visits. Predict a smaller column but that deleted
  neighbours reappear as run splits. I expect under 25% fewer thin
  rows in (a), under 15% in (d). Report any misses.
* Compare against **fresh** direct `decode_parallel`, 10 cores,
  Wikidata x4, 838,800,784 B. 10 GB/s needs 83.8800784 ms. Use
  `plan.py` at 0.5.35, including its 0.1641 composition discount.
  Page and output bytes, front-end work, unchanged fallback, and
  original CRC stay charged. Price the changed producer separately
  from MTF. Report a sensitivity leaving 117 core-ms of unresolved
  spelling work fixed and show wiring uncertainty. Hold the same
  prices for every corpus. Breadth predictions only flag risks.
  The local materiality screen is **3% of the modeled fresh call**.
  This is a research decision, not a production gate.
* Work backwards from that saving to the largest affordable new
  constructor increment. A free transformation that misses it is
  stopped for the specified structure and prices. Otherwise test the
  cheapest actual run translation first. Score the best training
  arm by its additional ns per input run allowed, then test held-out.
  No tuning on those results. Report the ceiling with free dictionary,
  rank recoding, edit handling and locality, plus paid charges as they
  become available. Missing charges are explicitly unknown. Freeze
  the precise comparison before any timing. VM timing is indicative.
  Never build a downstream candidate for an over-budget constructor.
* Up to eight active hours from acquisition, at most eight registered
  primary variants and two materially different constructor rescues,
  local CPU, no i9 run, new unsafe, queue, or production changes under
  this research hold. Only a survivor with a paid reference and
  feasible consumer goes forward to complete validation and the
  applicable reviewed physical registration. No changes to acceptance.
