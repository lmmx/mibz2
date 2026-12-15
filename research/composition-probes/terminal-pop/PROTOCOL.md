# Replace the two mutable orders with shrinking stacks of slots

Source f2651ea66d45014476ac1e5f5ae7d8033314ce00. Same src as the
dec15 working harness pinned to 6fc36e598d4880237ea034b8c90ccd219718fa9b.
Keep the compact symbol front, FlatSlice, seal, walk and CRC. Compare
stock Narrow with the new physical-slot representation and with the
shared-predecessor overlay at c813435830862f0e54c1d60e603efb6d2aff0bab.
The latter's physical registration is independent. No changes to it.
Prior SoA A6b, tie-only, neutral-round and direct-tie STOPs stand.
The intended difference is retiring lower terminal slots on first
contact, using the actual coordinate in their place, and reusing exactly
one popped position as the residual of a split. No successor repair.
Check full decoder paths. No new unsafe, default edit or queue.

Linux VM, x86-64, Rust 1.99.1, native, opt 3, cgu 1. At most 24
structural variants by 20:30 UTC 15 Dec. First screen at the real
233 narrow calls on the SHA-verified bench/wikidata.json x1 stream.
Time induction including formation, all tape work and sealing. Supply
the same prepared strip headers to each arm and restore them outside
the clock. No extrapolation from that diagnostic. Compare exact packed
bands, offsets, valid word bytes, steps, node counts, fallback and final
raw output on the eligible path. Wide, spiral and failed tape paths
must remain correct. Check arbitrary columns and malformed data separately.
Use 5–12 balanced shuffled passes for development. Abandon incorrect
variants or repair before measuring. Seek at least 10% lower total
induction time aggregated over all narrow calls. Use per-block medians
over passes, then sum, no trim. Price weaker versions to locate losses.

Whole-output confirmation for a viable construction or its best rescue
using the bounded pool from da0a91b179c4d715858dc05971758da6fc539fc4.
All real discovery, allocation, placement, joins, checks, shrink and sum.
Same four workers and two copiers, one active child, no affinity, GLIBC
hint on both sides to reduce placement noise. One fresh returned Vec
per call. Validate on every byte with bzip2 before timing and length and
LE64 fold on every repetition. Compare with the strongest control and
report public entry separately. Include process CPU and separate peak RSS.
6–12 pairs for development. One independent 40-pair x4 confirmation
for a finalist with >10% component reduction or a promising paid screen.
Transfer interest requires consumed GM <=0.97, paired two-sided 95% t
upper bound on log ratios <1, API GM <1, CPU and peak RSS <=1.02 and
text x8 guard <=1.03 through sum in 12 pairs. No unchanged retries.
All decisions are exploratory, including the already familiar x1 and x4.
No performance assertion on other machines.
