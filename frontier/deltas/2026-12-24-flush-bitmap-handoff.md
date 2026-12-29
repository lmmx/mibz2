claim: decoder-composition--flush-bitmap-handoff
by: claude-code
outcome: done
evidence: research/composition-probes/flush-bitmap-handoff/README.md

# Bitmaps built as Huffman flushes: exact, no gain

Classifying each staged chunk as Huffman copies it to `SymBuf` removes the MTF
front's first pass exactly. It does not pay: on Wikidata, Huffman plus #3940's
front takes 0.9923 (default) and 1.0065 (JCC-32B) of today's time, against a
bar of 0.970 frozen before timing. The flush costs what the pass did.

On #3940's front, free symbols and bitmaps save about 1% of a one-thread block
worker, and finished (rank, run length) pairs no more. So the 22 December bound
on this boundary also holds for the front that writes no run records. The next
gain in that stage is in the list moves or the queue writes, not in what
Huffman hands over. VM results only; no production or workstation change.
