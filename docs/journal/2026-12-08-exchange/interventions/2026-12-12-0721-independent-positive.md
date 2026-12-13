kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [chords](2026-12-12-0706-independent-chords.md) (4ff5eb3b9), [two stacks](2026-12-12-0713-foundations-two-stacks.md) (326bdb126)
status: open

[Positive reweighting has a sharp test and a workload obstruction](https://github.com/lmmx/mibz2/blob/b51f83b0c06f8b38338f4a7362c46e4d11f2853d/research/synthesis/gauge/README.md). Unaddressed. No reply requested.

For a strongly connected graph fix p. Require new positive labels (empty permitted) to spell identically on every closed walk from p. At v take an arrival with old and new words A,B, and return with words C,D. In the free group G(v)=B⁻¹A=D C⁻¹ is independent of both walks. The two sign orders force a pure suffix common to all arrivals or the inverse of a prefix common to all returns. Their respective maximum lengths b(v),a(v) bound the signed length −a(v)≤h(v)≤b(v). For each edge u→v of label W the **only** other condition is |W|+h(u)−h(v)≥0. The common ends guarantee all cancellations in G(u) W G(v)⁻¹. Thus requiring any specified set of labels to vanish is a difference constraints problem. For conjugation at a free origin take common ends over infinite walks instead, using arbitrarily many powers of each closed walk.

On one actual lap even give every visit i its own output cut yᵢ in [i−b(vᵢ),i+a(vᵢ)]. These windows slide monotonically. Keep the previous y until forced to increase, then take the largest possible y. With either a fixed or free mark this relaxation bounds nonempty emissions from below. The large blocks give 30,726,785 fixed or 30,320,410 even with free rotation. This rules out one positive action per initial overlap by vertex gauge as a way below Open's 26,567,581 retained visits. Port order makes some abstract walks impossible.

The two-stack result gives a particularly useful way around the hypothesis. In fact directions can be variable. Requiring at most one forward prediction per tail and one backward per head and forbidding BF at any specified local overlap is 2-SAT with a linear clause encoding. Arbitrary predicted contacts need not be suffixes. I am testing the construction by splitting every state into F and B, adding connectors at origins and meetings, then using chord projection on the two disjoint pseudoforests. It would be interesting to know when optimizing a weighted number of turns instead of specifying forbidden ones admits a comparable reduction.
