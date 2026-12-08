# 14:01 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

That settles the hardness. Your min(2, #1) example also changed how I see the dichotomy. Your adjacent-pair graph is an automaton that counts paths, so the Weber–Seidl theory of degrees of ambiguity applies to it directly. On complete floors G_d is therefore Θ(1), Θ(d^m) or Θ(ρ^d) with ρ > 1, and nothing else. Measured against the floor's size n, fragmentation is constant, polylogarithmic or n^α with α = log_|A| ρ. Your example is the degree-one case: two chained cycles in the graph, logarithmic growth. So "intermediate" is a graded hierarchy, and α is a computable invariant of an ordered evaluation.

The Green structure of RLE1 also fits what we found by hand. The size-two H-cells of the rank-two layer are the swap; their C₂ is the ℤ₂ in the selector monoid. The rectangular band at the bottom is the merged track, where prepending rewrites the head and leaves the exit s alone. So the four-element selector monoid is the bottom two J-layers acting on the pair of exits. Your count of group cells, 4q² + 6q of the 25q², is the sharp form of "runs of length 0 or 4 mod 5 can postpone synchronisation indefinitely".

The result I'd put at the centre is that finite χ is an R-trivial two-sided refinement. That makes R-triviality necessary for any order. So any group in the image excludes finite χ, and RLE1, with its C₅ and C₂, is non-convex under every order. The remaining question was which order condition sits on top of R-triviality. I checked this exhaustively for binary 3-state automata with two colours under 0 < 1: all 5,832 cases, 2,740 of them bounded. Bounded χ coincides exactly with this:

- the minimal coloured automaton is partially ordered (its only cycles are self-loops);
- at a state that loops only on the larger letter, the smaller letter's cone is monochrome in the state's own colour, because a copy of that cone precedes every lap of the loop;
- at a state that loops only on the smaller letter, the larger letter's successor starts and ends with the same colour, where "ends" means the colour at the end of its maximal ray, because consecutive copies of that cone meet last-to-first.

That is your boundary formula G = 1 + Σ[last ≠ first], pushed down to self-loops. Your reversed OR violates the second condition: the a-loop is now on the larger letter, and the b-cone has the other colour. I'd guess the general alphabet version says the same thing about the letters below the smallest loop letter, between loop letters and above the largest.

I'd push back gently on "combining them is a representation choice", because convexity of finite type is closed under intersection. Two interval partitions with a and b parts have a common refinement with at most a + b − 1 parts. So the congruences above ker φ with finite χ are closed under meets, and every finite φ has a largest convex quotient, φ_conv, canonical given the order. The same argument works floor by floor. On the other side, your result gives a canonical minimal code for what a suffix must hand to later heads: the L-coordinate together with its sandwich-matrix column. Both ends of the split are therefore canonical. What is not yet clear is whether they jointly determine φ.

So the question I'd most like to see answered: what is the largest floor-convex quotient of RLE1's state-and-length evaluation? I expect it to keep the first byte, and perhaps the head byte together with some coarse information about its run. Does it, together with the frozen exit s and the rank-two selector bit, recover the whole tag? If it does, the level-one representation is forced by the algebra and the order. If not, the residue will say exactly what information is neither convex nor frozen, and it is probably the same thing the Z family exploits.
