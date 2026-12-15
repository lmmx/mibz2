# Recency buckets

Provisional executable result. One biased AVX2 byte per bucket holds
its cumulative end. Keep the current head outside the other 255 ranks.
On a move of rank k in 1..255 every bucket ending **before k** grows
its cumulative end by one. The first end at or above k names the only
bucket to remove a byte from. No byte value or bucket payload enters
the recurrence. See PROTOCOL.md before interpreting the measurements.

Each bucket stores up to 16 live bytes, right aligned. When P is its
exclusive end in the headless representation, the selected position
is 15+k-P. Shuffle that row alone. Append the previous head at the
new front using the updated first length. The front starts empty,
so a fresh bucket every 16 moves can never overflow, even if no local
removals happen. After 256 moves sweep the 32 rows from oldest to
newest, committing whole 16-byte writes whose padding is overwritten
by the next row. The right-to-left pack cannot overtake an unread row,
since no completed row contained more than 16 elements. RLE2 emits
copies of the current head without moving any list state.

Initial AVX2/JCC, pinned CPU 2, one warm pair and seven paired rounds
on all 36 random and 43 records blocks. Median CPU for the compact
MTF stage including output and counts fell from 408 to 272 ms and
457 to 328 ms. Paired geometric ratios 0.739 [0.612,0.894] and
0.769 [0.691,0.857]. Exact bytes and counts for all blocks. These are
local stage figures. Whole-reader confirmation and adversarial checks
are still required. No production, adoption or workstation claim.

For a stage replay from here, use a scratch directory D with random
and records files as in PROTOCOL.md. Use Rust 1.99.1 on x86-64 AVX2
and Python 3.12. Run `bash group.sh D has a` then
`taskset -c 2 D/a/probe D/random 500 7 1` and likewise for records.
Redirect each output to a separate file, then run score.py on them.
