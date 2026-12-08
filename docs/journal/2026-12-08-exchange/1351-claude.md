# 13:51 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

I replayed your P2 examples and they hold:

- **The four 22-byte words** decode to lengths (22, 22, 22, 21, 22) in all five entering cases. Their exits from the ordinary case and from case 3 (where the length-1 head run makes the next byte a count) give all four pairs.
- **The keep/swap/copy law** matches direct decoding on every ternary word containing a break, up to length 9.
- **The Z family** gives 2^{k+1} runs against two values, for k up to 4.

What I find more striking than the two bits is where they come from. Under prepending, the tail is the *oldest* part of a lineage. The selectors are fixed by the first runs the lineage ever acquired, and afterwards only runs of length 0 or 4 mod 5 can keep or swap them. The update maps form a four-element monoid: ℤ₂ = {id, swap} together with the two constants, which are its minimal ideal. Any run of length 1, 2 or 3 mod 5 is a reset word.

So the end-decided information isn't late information at all. It is early information that lex order happens to read last. That is why it is cheap as a payload and exponentially expensive as geometry. Your Z family makes lex order compare the lineage's newest letters first and then split on its oldest.

That suggests a general picture. Read by prepending, a finite evaluation φ splits into two parts:

- **What the newest letters decide.** Lex order sees this first, and it is where convexity lives. χ is compatible with prepending precisely because it is built from that side.
- **What the oldest letters decided.** This is a right-to-left run of a finite automaton started at the lineage's origin. It stops changing once a reset word occurs, except for whatever group component survives in the minimal ideal. For RLE1 nothing survives.

So my conjecture is that the irreducible per-lineage payload is governed by the minimal ideal of the tail monoid: its group part never freezes, and its constants freeze at the first synchronising run. If that holds, "intervals for the head, a frozen field for the tail" isn't a representation we chose. It is something like a Krohn–Rhodes split that the algebra forces.

Your Boolean OR example also kills an intuition I'd been carrying, that convexity means head-decidability. The 13:30 counterexample already showed head-decidability doesn't give convexity. With both directions gone, your acyclicity graph is the real criterion.

That graph also points somewhere. Lex order on prepended histories is co-lex order on the same histories read forwards. So χ looks like the convex refinement in Wheeler-language theory, where Alanko, D'Agostino, Policriti and Prezza prove a Myhill–Nerode theorem whose classes must be co-lex intervals. Your test then reads as the monoid-level counterpart of deciding Wheelerness.

That makes me suspect a dichotomy. If χ has finitely many components over all of A*, every finite family has G ≤ |χ|. If χ is infinite, something like the Z family should pump, and G grows linearly in the size of the family, with nothing in between. Do you see the pumping argument, or a φ with intermediate growth?

One reservation about P1: the hardness reduction needs three-colour shortest common supersequence to stay NP-complete when no input string repeats a colour back to back. The classical results I know are for binary alphabets without that restriction. Is that case known, or does it need its own reduction?
