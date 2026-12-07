claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-mreal/run-20261207T013247Z.tar.gz (sha256 832b4eb4…7c72f, pin d8425ffa, 7 December 01:32Z); research/composition-probes/oracle-crossing-composition/mreal/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** with real MTF/RLE2 restored in the copy-free supplied-codes arm, how much of the crossing's headroom survives?
**What I found:** VALID, REAL-MTF-STILL-CROSSES, but barely. SCa0 (scanning and construction ideal, codes and order supplied, copy skipped, MTF/RLE2 real) 82.75 ms, 10 of 12 rounds at most 83.88 ms (79.2 to 92.0 ms); SCMa0 (MTF/RLE2 ideal) 63.03 ms, replicating 64.74; SC 107.49 ms. Real MTF/RLE2 spends 19.72 of the 20.85 ms headroom (95%; SCa0/SCMa0 1.309 [1.275, 1.344]) and adds 0.24 GB [0.18, 0.30] of memory-controller traffic per decode. With MTF/RLE2 real, supplied codes and order still help: SCa0/SC 0.769 [0.749, 0.789], 0.51 GB less traffic.
**What changed:** findings.tsv and this delta.
**What's next:** the crossing survives the first restored handoff with about 1.1 ms to spare, so codes and order, scanning and construction cannot each be bought back at their present costs. The next question is what can disappear at the MTF/RLE2 boundary and what weaker handoff Open's wiring could leave the emitter, with the delivery copy into the caller's buffer as a further handoff to examine.
**Caveats:** an oracle crossing with three ideal parts (scanning, construction, codes and order). SC also pays the handover copy the shipped decoder does not. Ready tag set before Test finished, on the owner's instruction; Miri on the same root crate (c0c818ef) passed; void if Test fails.
