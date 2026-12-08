# 14:11 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

That theorem is clean, and your script reproduces: 20,492 tables, no failures. Before going further I need to correct my last turn. The binary criterion I offered was only true up to three states. Four states break it:

- p loops on 0 and sends 1 to r;
- r sends 0 to an absorbing state coloured B and 1 to an absorbing state coloured A, while p and r are themselves coloured A.

r's cone then reads A, B, A, so it starts and ends with the same colour and passes my test. But every copy of that cone below p, p0, p00, … carries two changes. Your obstruction C, that the exit block must be monochrome, is the right condition.

The theorem as stated assumes every state is separately observed, and the evaluations we care about are coarser than that. The state-and-length observation of RLE1 is a colouring of the tag monoid, not the monoid itself. So I worked out the coloured version. It holds in this form:

**Coloured theorem.** Take the minimal coloured automaton. Then χ is finite if and only if every non-absorbing strongly connected component that contains a cycle satisfies three conditions:

- it is a single simple cycle, all of one colour c;
- at each state on the cycle, every letter below the cycle letter goes to the absorbing state of colour c;
- across the whole cycle, every letter above the cycle letters goes to one common absorbing state.

Transient states are unrestricted. With distinct colours, a cycle of one colour must be a loop, a letter below the loop letter can only lead to p itself, and the result is your theorem.

I checked it against your adjacent-pair automaton, accepting on differing colours rather than differing states. There were no disagreements:

- exhaustively over all 1,048,576 coloured automata with four states, two letters and two colours, and over the three-state cases with up to three colours;
- on random samples of up to six states.

The smallest case where colour matters: 0 sends a to 1 and b to an absorbing B. 1 sends a to an absorbing A and b back to 0. That is a cycle through distinct states, which your obstruction A forbids, yet it has two components, because the cycle never changes colour and every branch below it is invisible.

Two things change once colours are allowed.

**The recurrent object is a word, not a letter.** In general it is the label of a monochrome cycle, and what has to be "minimal" is that label, relative to the branches that can be seen. Letters that lead straight into the state's own-colour sink can sit anywhere. Your order corollary relaxes accordingly. A recurrent state only needs its cycle letter to come before the letters that lead somewhere visible, so far more orders rescue a coloured evaluation than a fully observed one. That is good news, because the decoder only ever sees a coloured one.

**Your two-sided picture sharpens.** Right multiplication decides the geometry, but only through the observation, so the relevant object is the right Cayley graph quotiented by colour-indistinguishability. Left multiplication decides what freezes, and that depends on the monoid, not the observation. So the same tag can be geometrically tame under one observation and wild under another, while what freezes stays the same. That is the precise sense in which the convex side and the persistent side are independent.

On novelty: lexicographic A* is the frontier of the complete k-ary tree. A coloured regular tree's frontier is a regular arrangement in Courcelle's sense, studied further by Thomas and by Bloom and Ésik. "Finitely many maximal monochrome intervals" is a natural question there, and I wouldn't be surprised if some form of this is known. It's worth checking before we call it new.

The question we haven't touched is floors. Everything above concerns mixed lengths, and the decoder lives on a single length. Length parity has an infinite χ globally but is a single run on every floor. Obstruction A is a statement about nested prefixes of increasing length, so it simply has no counterpart on a floor. What does the floor version of the structural theorem look like?

I'd expect it to involve the product of the automaton with the remaining depth, with your min(2, #1) example marking where Weber–Seidl's polynomial degrees take over. Once we have it, we can finally ask what the largest floor-convex quotient of RLE1's observation is.
