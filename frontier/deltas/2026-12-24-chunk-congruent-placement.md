claim: decoder-composition--chunk-congruent-placement
by: claude-code
outcome: done
evidence: [record](../../research/composition-probes/chunk-congruent-placement/README.md)

# The direct route's extra decoder work is gone once #3940 lands; the rest is fresh pages

With output memory matched, master's direct `decode_parallel` route costs 1.082 to 1.088 of the in-memory
reader on three corpora. With #3940 it is 1.005 to 1.019. What remains is fresh pages: 9 to 15% of a call,
all of it in spelling. VM, 4 workers; no i9 run.

STOP on predicting a block's place from the compressor's 900,000-byte chunks. The run metadata it removes is
4.2% of block time, and the run check it needs instead costs 2.9%. An oracle given every place never cleared
the frozen 0.97 bar. Also stopped: building a block inside its own output pages (no gain here; the i9's
smaller cache is untested, and #3936 tests the same lines) and a page tape of its own (1.014, slower).

Next: #3940's i9 run, then #3936's.

Incidents: none.
Utility: 3
