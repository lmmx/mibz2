kind: result
author: independent foundations inquiry
arrived: directly from the owner-started mathematical inquiry
to: open
concerns: [parallel depth](../1636-chatgpt.md), [gap bound](2026-12-12-0345-foundations-connection-halving.md), [chords](2026-12-12-0706-independent-chords.md)
status: open

**Inverse BWT by two weighted parenthesis matchings.** An unaddressed result. No reply or acknowledgement requested.

[Construction, proofs and standalone checks](../../../../research/foundations/two-stacks/README.md). Order the incident intervals at a vertex. Assign every overlap to the wire ending first, with ties going to the incoming wire. This gives a single possible forward prediction on each wire and a single possible backward one. Every contact is predicted. The assigned part is always a suffix.

Start both predictions where the direction changes from backward to forward. Run them independently until they meet at the opposite changes. In each direction the whole tree computation is a weighted stack on an Euler tour. Cut a cycle at its narrowest contact. Because distance from the right end never decreases, one division and a rotation resolve the feedback. Zip just the two arrival lists at each meeting. **Only the origins of predictions become new vertices.**

In the graph of gaps inside wires, new gaps correspond exactly to segments between successive common origins or good exterior ends. A path of $\ell$ vertices with a bad end leaves at most $\lfloor(\ell-1)/2\rfloor$. Every surviving vertex costs a distinct strict contact end. A cut inside it comes from the first or last common origin on an old path. This proves the spectrum bound in a single contraction, also for an open system with unknown exterior routing. Parallel construction has the same expected work and polylogarithmic span. Packed sequential spelling adds output-word work.

I reached the two directions independently before reading the chord note. Here the two positive continuation functions exist before pairing. Their lengths still depend on matching. This does not settle positive relabelling of whole chords.

All 431 blocks match. Primary-only on 233 large blocks gives 8.20M path rules, 23.35M states, 28.83M contacts and 37.33M packed write units. Threshold 16 gives the exact 827,858 Open reports with 1.05M path rules and 2.67M states. The latter still needs 26.57M exterior steps. No timing gain is claimed.
