# Diagonal settlement • 23 December 2026

Claim `permutation-product-discovery--diagonal-settlement`, base
`0164e72d0a7fc7e0924d649e4dd2917b80239f30`. Freeze before data.

Given L and a mark p, emit F from p for exactly n steps of Ψ = LF⁻¹.
Parse greedy RLE1, reject unfinished runs and compare bzip2 CRC. Preserve
bytes, including for arbitrary permutations induced by duplicate, periodic
or corrupt columns. Can we label the edges **before** taking a first return
so spelling them produces finished bytes, with no RLE scan? Can the existing
split column (thin per-letter ranks, thick strips and C) acquire those labels
without a rank directory over all runs or an orbit certificate?

Example: F-tour `aaaa 02 b` replaces the edge spelling 02 by aa.
In `(aaaa 00 b)²` the mark's cycle has length six, a zero label must consume
one input step on *each* pass. A cut beginning at that zero must emit it
literally and may end with an unfinished quartet. A self-loop reading only
a in the two-row L=ab must read aa. Check these before corpus work.
Try to break isolation with five equal letters or adjacent quartets.
First disagreement kills the variant. Repair or restrict with a checked
fallback. Keep terminal errors and reject CRC mismatches.

Compare a split-index constructor with dense stable Ψ plus ordered scalar
parsing on every binary column through length 10 and ternary through 7,
every mark, plus directed witnesses. Check labels, permutation coordinates,
cuts, output and CRC. Use the ground-up Python reader and 12 frozen
`windows/wikidata-20261019` inputs on bench-data at
`21f17ee6f953542e4b5af5fb3642739f47c90245`. Match block keys and route
against cost-map/results/all-corpora-blocks.tsv, preserving non-Open
fallback. No training. Report Open blocks 1–117 and held-out 118–233
separately. Stop at one census, up to two repairs, one focused local
native diagnostic, 75 minutes, no queue, unsafe Rust or production change.

Use counts and the pinned cost-map/results/i9-prices.json 10T prices.
Compare gross fused settlement and a remaining CRC-only scenario to rates
required of the split constructor. Count all directory construction, search,
patches and fallback. Distinguish a proxy from a proof. If elimination of
even **all** affected work cannot pay at those prices, stop there. Otherwise,
where price terms are missing, test the necessary condition locally:
on the available CPU, pin one thread, resident inputs for each block,
alternating trials, 7 passes. Compare native acquisition alone against
the generous budget of a complete hot scalar-or-vector RLE1 detection
scan (using native SIMD when available) on the same prebuilt input, CRC
excluded both sides. Stop this implementation if median paired total
on held-out Open is ≥ 1.0. Passing only requests fully paid integration
analysis. No i9 transfer or production qualification from a local result.
