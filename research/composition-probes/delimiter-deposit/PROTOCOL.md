# A delimiter is also the high bit of its run

15 December 2026. Linux x86-64 KVM, rustc 1.99.1 native. Pinned
production 9204ba583dbe0e718d56339adb7ec3e76a08c50d, pre-ordinal
maximal events e9f255e4af2f7f17ead002e5950a1e179af57c16. The narrow
goal is to cut front and first-pass costs together. No change to
Huffman, induction, spelling, scheduling or output placement.

Closest prior attempts include November's vectorised compaction
lead, the #3461 maximal gap events, #3493's expensive ordinal in
the MTF loop and #3477's pair shuffles. The stopped u16 PDEP Huffman
root expansion is unrelated. Here the moving state is unchanged.
Remove the serial bit work from each MTF step. Each nonzero symbol
contributes a one to a bit vector. A literal also ends the previous
width's representation, including the leading run with one subtracted.
Deposit these contiguous bit fields into consecutive width slots using
the literal mask, and compact the rank bytes with the same mask.

## Prices and stop

1. First test an oracle with dense ranks and widths supplied to the
   original MTF state update. Include the full scatter, using the same
   maximal gap consumer as #3461. Demand a lower total geometric time
   than gap by at least 3%, or a front saving above 15%, before building.
   Include a second oracle for the rank-only update if needed. This
   identifies the budget for compaction and array traffic.
2. At most two distinct physical representations of the deposit and
   one consumer revision to address measured costs. Use randomly
   permuted arms in one binary, 16 or 24 pairs plus a shuffled warmup
   on CPU 2, no exclusions. Record pointwise paired log-t 95% ratios.
   Check the full raw inverse, strips and edges on all 233 Wikidata
   Open blocks before each screen. Compare both to shipped and to
   gap. Full decode only if the charged first two passes beat shipped
   by at least 5% and the point estimate beats gap. Stop if no
   credible physical remedy remains or four hours expire.
3. Before claiming paid progress, verify manufactured valid and
   invalid blocks and real decoder error parity, x1 and x4 Wikidata,
   long text, random and a contrast with long runs. Compare clean
   matched release binaries, through consumed output, process CPU,
   faults and high water, shuffled in fresh processes with equal
   CPU masks. One discarded warmup then 16 to 32 rounds. Timing
   requires full checks and positive lower savings at 95% versus
   the strongest matching baseline. No incremental i9 credit, queue
   or change of default. Production ports require B5.
