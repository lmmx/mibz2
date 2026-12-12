# The address is also a word

[Carrying physical addresses in the rank stack](../rendezvous/plan2.md)
still ends up with one 32-bit table entry per visit. Test a different
form of name.

Represent each visit by a low symbol L. It contains a phase q and
is decodable to the actual spelling W using a shared dictionary.
Require the pair (phase of the preceding symbol, L) to be unique
among all visits in a block. On a backward tour, this pair now
addresses a table whose entry is just the **following low symbol**.
No code field or sideband. For a chosen set of phases and words,
one low character per maximum multiplicity across preceding
phases suffices. Can the phases be chosen and multiplicities
obtained *before* assigning or looking up any individual links?

Use actual construction bands in order. Write S for chronological
retained positions, Q(t) the position selected by the t-th retained
letter occurrence in stable F order, B(t) the opposite end of the
band in S. Backward edges on visits are t to Q⁻¹(B(t)).
Choose a colouring f of S in consecutive intervals. Then
p(t)=f(Q(t)), q(t)=f(B(t)), so q is the next p. Over each letter
range p is available from a histogram per interval and q is given
by band endpoint intersections. Thus the entire dictionary and the
assignment to visits need not use Q itself. Order, labels and
validity have a joint one-step rule. Measure its extent, granularity,
space overhead and delivery price, then confront the acquisition.
