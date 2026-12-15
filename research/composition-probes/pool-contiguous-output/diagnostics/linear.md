# Contiguous finish for a known destination

Both local vector variants lost three of the four text API comparisons.
A separate hypothesis from startup costs is the ring expander's
continuation state. It must track the next run and incomplete fill
across arbitrary page boundaries. The writer of a complete disjoint
slice already knows the end of the block. Walk the same validated run
list once, write each intervening literal and full run directly, and
feed the CRC each newly complete 64 KiB prefix. Keep the allocation,
worker policy, prefix scheduler, input scanner and plan unchanged from
the bounded growth reference. No additional buffer, dependency or
unsafe code.

Before timing require differential checks of literal bytes, long fills,
run counts 0 through 255, tile boundaries, guard bytes, output sizes,
CRC and the earlier fallback cases. Use the same release build of
`ab` with `pooled-division` for the public control and the linear
variant, then run the existing `pilot.py` four paired rounds on Wikidata
and text at 4T. Require every hash and length. Report return, wall,
process CPU and RSS separately. Keep a positive CPU lead as a reason
for further study only if text uses less CPU in at least three pairs
and Wikidata does too. Otherwise keep both as engineering references.
The noisy VM cannot isolate one mechanism between different builds or
qualify production. No new physical attempt.
