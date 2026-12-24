# Folding repeated LONG interiors in place

The [protocol](PROTOCOL.md) was frozen in e3a36880e. [First census](core.tsv)
at 24a518036, [whole-call ceiling](ceiling.txt). **STOP** under the frozen
1% rule. No timing, paid implementation or i9 run.

## Post-STOP cost audit

Keep the counts and rule unchanged. For a bounded tag-lookup charge, replay
the same input once with a shadow table, check every original column against
the first census. Use 4,096 slots, 32-bit tags (16-bit code and six phase
bits), high 12 bits of a golden-ratio multiplication, linear probing.
Report probe counts and peaks. A miss after 32 probes would use the normal
route. Check whether that cap binds. Price the fully populated layout, hits
included, only as sensitivity. Give a free-overhead sensitivity too.
Count literal table-tail bytes and zero-gap cuts. This audit cannot reverse
the original verdict.
