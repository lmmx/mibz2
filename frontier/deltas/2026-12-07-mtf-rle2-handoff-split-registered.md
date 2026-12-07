claim: decoder-composition--mtf-rle2-handoff-split
by: claude-code
outcome: partial
evidence: research/composition-probes/mtf-rle2-handoff-split/README.md (frozen before any timing); smoke.txt; 9 scorer tests; runs::tests::miri_shape_consumer_equals_front (release and Miri, both kernels)

**What was asked:** lead 6a: split real MTF/RLE2's 19.72 ms (copy-free crossing setting) at exact handoffs: real front, run shape supplied with labels resolved for real, supplied records.
**What I found:** nothing timed yet. The shape (per literal its rank and its run's width, one u16 as the records are) reproduces the real front's records exactly on every smoke block and 12,000 synthetic ones. Arm SCa0s skips the RUNA/RUNB tokens, so it prices a different input representation; SCa0t reads them, so their price is separable.
**What changed:** feature ideal-mtf-shape (src/runs/shape.rs: the shape and an AVX2 consumer that is front_avx2's second pass fed from the shape; src/ideal/shape.rs: store, exactness check, replay; hook in decode_owned), a child, runner and scorer (arms SC, SCa0, SCa0t, SCa0s, SCMa0) and recipe bench-mtf-rle2-handoff-split. Branch only.
**What's next:** ready tag at the registering pin under the owner's standing instruction for lead 6a, queue row, i9 readback.
**Caveats:** oracle screen with scanning, construction, codes and order ideal; the token read in SCa0t is an unfused pass (an upper bound). B5 independent review of shape_avx2 outstanding (research-only code).
