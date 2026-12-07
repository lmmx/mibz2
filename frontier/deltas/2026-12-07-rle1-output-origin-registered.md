claim: decoder-composition--rle1-output-origin
by: claude-code
outcome: partial
evidence: research/composition-probes/rle1-output-origin/README.md (frozen before any timing); 11 scorer tests; library tests with the research features; VM exactness on Wikidata x4

**What was asked:** lead 6b: build choosing the output origin after RLE1 inside the decoder and test it on the i9 in the copy-free crossing cell, against the existing finish and a supplied start, with the caller copy charged in all three.
**What I found:** nothing timed yet. Natively, on Wikidata x4, the late finish moves 758,778,124 B in the 932 Open occurrences, reproducing the note's census (236 with positive peak, no fallback above 256 B); every arm decodes exactly.
**What changed:** research branch research/rle1-output-origin: slab walk spelling at a base offset, `rle::unrle_late_origin` (guarded, exact for any hint), the start carried through the ready queue to the reader's cursor, all behind `ideal-crossing`; child, runner, scorer and recipe bench-rle1-output-origin.
**What's next:** Test and Miri at the registering pin, queue row, ready tag, readback with the frozen scorer.
**Caveats:** an oracle cell (scanning, construction, codes and order ideal); the pinned 10T/8W target needs its own composed measurement.
