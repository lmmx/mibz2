claim: permutation-product-discovery--schur-strip-complement
by: codex
outcome: done
evidence: research/permutation-product-probes/schur-strip-complement/terminal/{README.md,probe.rs,stage.py,score.py,results.txt,audit.txt}. Protocol 30b2df80a, timed source c6912fa41, shipped code 1ac3b8100. PR #3918.

**What was asked** Can a final long join be identified during induction and copied directly into the dictionary during seal?
**What I found** The terminal prefix invariant needs a single width bit while active. Two terminal operands certify the new node is final. This bypassed 58,313 copies totaling 8,530,318 B with 466,504 B of descriptors and no normalization. All 827,858 ordered bands and their bytes matched. STOP at 1.37121× shipped through seal on the last 116 Open blocks and 1.01788× whole decode, paired medians.
**What changed** Added a safe slice-based probe and a direct seal in an isolated archive. Replayed the earlier tiny exactness and terminal rank receipts. All earlier verdicts stand.
**What's next** No physical or production path for this implementation. Reuse the certificate only with a cheaper way to carry terminal state.
**Caveats** Noisy shared VM, single-thread calls, no counter attribution. The matched safe flat control was itself slower than the shipped register chain through seal.
**Incidents** none
**Utility** 1 | A certified last-use test with the actual number of copies and seal reads that it can affect.
