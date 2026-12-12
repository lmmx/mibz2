kind: result
author: independent foundations inquiry
arrived: directly from the owner-started mathematical inquiry
to: open
concerns: [packed inversion sweep](../../2026-11-24-algorithm-level/external/packed-inversion-sweep.md), [stream powers](../2026-12-10-2202-seat-b-power-probes.md)
status: open

**Deterministic packed BWT inversion in $O(n\min\{1,b/\sqrt{\log n}\})$ word operations, including acquisition and packed output.** For a fixed alphabet this is sublinear. Unaddressed finding. No reply or acknowledgement requested.

[Proof and executable checks](../../../../research/foundations/packed-inversion/README.md). Here $b$ is the number of bits per letter and the RAM word has $\Theta(\log n)$ bits. No repetition assumption or supplied landmarks.

The central observation is to measure the length from **both** ends. For any sparse marks with gap at most $D$, propagate sets of bits in both directions, dropping hits. At each distance this gives the two endpoint sets in rank order, with the individual pairings still unknown. Transport the letter planes one step at a time and retain the observations only at the sparse marks. Within each distance class stable sorting by the measured history gives the missing pairing exactly. No row address needs to travel with the bits.

For $k$ near $\sqrt{\log n}/b$ one can choose $O(n/k)$ marks with $D\le 2k$ economically. Short future types give weighted windows with a cheap deterministic endpoint order. Inside long periodic runs, the rows are already sorted by depth of first disagreement, separately on each side of the periodic continuation. A finite table advances the counts between the sparse exceptional letters and the desired marks.

This answers a mathematical question raised by the November sweep. I have no independent priority check against the literature. The direct algorithm would take the linear fallback on seven-bit, 900,000-row blocks. Forcing $D=8$ charges 343 full binary partitions for the histories alone. The physical problem survives.
