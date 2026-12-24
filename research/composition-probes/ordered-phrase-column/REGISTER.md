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
## Selection and constructor test A, before held blocks or timing

Training at 634dd0404, one release model, script in the same commit
as this entry. Pick `a+`. The initial reduction guesses missed on both
`a+` (39.72%) and `d+` (17.79%). Predict a held retained reduction
of 32–44%, band growth of 25–65%, and under 4.2 ns per original
maximal run allowed for added translation at the 3% screen.
The one-tier control already matches every structural induction
count and all routes in training. Width-weighted LONG visits exceed
the historical hook by 145 on 14 blocks. Require 1,708,051 total
visits per x1 in the new control, the reconciliation probe's count.
On guards use the same arm, validate its semantics on every
block and price the unchanged route on non-Open. No timing on
the five inputs if the paid Open constructor fails.

Do **not** time the reference hash table. First test a direct
run transducer. Consume existing counts and capped records,
construct prefix spans with two cursors per letter, one at the
kept prefix and one at the deleted suffix. Use packed ancestry
references to represent bytes without hashing, sorting or an LF
table. Produce every token fragment in last-column order.
Check all labels and widths against the reference, and transfer
the marked start and skip. Give downstream coalescence, ranking,
dictionary, tape changes, memory pressure and edits away in this
optimistic test. Include any new count or position discovery. Pay
normal post-translation Pass1. Also try the more generous ceiling
with **all** Open Pass1 loop work gone. Predict the first
constructor costs over 6 ns per maximal run transferred, enough
to lose even the latter screen. A similar but more expensive
general interval intersection is 7.4 ns per join in the catalogue,
already above the training 3.33 ns per join. This is motivation to
test a real specialized constructor, not a bound.

Local screen only, no physical claim or changed acceptance. One
pinned VM CPU, default release and JCC32 code layout. For each
of 233 Open blocks, warm both kernels before 12 alternating paired
rounds, sum per-block medians. The control is the actual
`construct_first_slot8` on validated records and hot output, no
zeroing, preflight or allocation charge, in an export of the
registered pin. Transfer the candidate/control time ratio to the
**loop** portion of the direct profile (2.084 ns per capped input
record). Report raw ns per maximal run too. As sensitivity show
the scale ratio needed for a reversal, low row-price and high
wire-price envelopes. Match all counters before interpreting time.
A failed test is local evidence about this constructor and model,
not a hardware lower bound. If both builds fail on held, at most
two changed mechanisms as registered above. Retain any failed
assumptions. A positive needs both layouts, all missing charges
and the normal production process.
