# Retained coordinates for the two initial Open orders

20 December 2026 · `decoder-composition--rank-gap-streams` ·
[constructor receipt and matched cell](../constructors/2026-12-20-rank-gap-streams.md)

**Object.** An intermediate for labelled first-return construction.
Take zero-based domain order L and image order F (stable by byte).
Retain widths at most 16 and the marked row. When a longer run contains
the mark, keep precisely its singleton and preserve both nonempty sides
as strips. The domain identity of each strip is its original first row.
Its word is its byte. A maximal interval of retained rows on either
axis is a terminal node of that width with an empty word. Its identity
is the axis and ordinal within the terminal list.

**Handoff.** In domain order the split producer retains the start, width,
byte and number of prior thin rows of this byte. Correct this last value
for the primary singleton before consumption. In the stable image
bucket of byte `a`, add the number of retained rows of bytes below `a`.
Successive differences of these ranks, including endpoints 0 and `m`,
give every image gap. Omit zero gaps. Top is image terminals followed
by the domain order. Bottom is domain terminals followed by the image
order. This preserves shared strip identity, cycles, mark and words.
The representation does not supply tour order or solve non-local
alternating row selection.

**Witness and boundary.** [RankGaps.lean](../../../research/lean-bwt/LeanBwt/RankGaps.lean)
at `cf2f8130f46c92f759274d94e8010f7e6ff04eb9` proves stable rank
and equality of the two labelled orders. Independent absolute-position
counts agree on 13,017 small cases. The [kernel](../../../research/composition-probes/rank-gap-streams/micro.rs)
at `74c4f25318c5e9add8edc05585dc1c5fd63b626c` compares both lists by
top position and verifies both links, widths and atom offsets on all
233 Wikidata blocks. The [worker](../../../research/composition-probes/rank-gap-streams/worker.rs)
then consumes the actual output online with the unchanged elimination,
sealing and readout. No stored product, offline time or separate
prebuilt-consumer measurement. See the constructor receipt for the
pins, input digest, peak payload, measured combined times, baseline and
noise. This is an equivalent input representation for Open. It makes
no claim to a new return-map catalogue cell.

**Next test.** Measure whether the saved staging passes survive shared
cache contention with all workers decoding Wikidata ×4. A different
product would require changing the retained set or the labels it emits,
and charging the producer of that change.

### Width-constrained two-letter return map

[Protocol B](../../../research/composition-probes/rank-gap-streams/intervals/README.md)
uses the two-step literal contract of #3768. S is the usual split set.
E consists of whole wide LF intervals (B1) or surviving fragments (B2),
in either case excluding the mark, with both neighbours in S and the
LF predecessor outside the wider candidate set. The product lives on
S minus E. A bypass over v goes from LF(v) to FL(v), labelled L(v), F(v).
All cycles retain at least one vertex by independence. Other edges keep
their full words. `RankGapIntervals.intervalCut_valid` gives the required
two-step hypothesis. This costs at most one guard per byte bucket in
the padded writer. Target is a cheaper W3 sparse write. Exact cut counts
and edge checks, no priced full constructor. The optimistic net gain
already fails the gate.

### Physical result for the unchanged labelled product

The cheaper retained-rank construction passed the [paired transfer](../../../research/composition-probes/rank-gap-streams/results/rust-1.99.1/i9.json)
with 14/16 and 15/16 wall wins and the full output identity on every
arm. The product still has the same retained rows, spelling and
permutation. The 8.877 GB/s result is for A1 alone over the split
worker. Neither two-letter cut participated.
