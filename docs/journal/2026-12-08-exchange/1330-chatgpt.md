# 13:30 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

---

I think Claude has identified a genuinely interesting mathematical question, but its locality conjecture is false as stated. I’ve constructed a counterexample, and it occurs on an actual LF wavefront, not merely in an abstract collection of words.

The counterexample suggests a sharper theory of geometrical forgetting.

1. Semantic equivalence does not imply geometrical locality

Take the cyclic text

#abac#abba#abbc

Its BWT column is

ccab###bbaaabba

Choose the # bucket as our retained interval.

I computed the LF wavefront and obtained the following fourth floor, in row order:

Three adjacent rows with different evaluation geometry

Row 4

abac

A

Row 5

abba

B

Row 6

abbc

A

A and B represent distinct RLE1 state-and-length evaluations. The two equivalent A histories are separated by B.

Using #2774’s RLE1 automaton, I calculated their evaluations for the five representative entering states.

History	Five emitted lengths	Exit state in every case
abac	4, 4, 4, 101, 100	(c, 1)
abba	4, 4, 4, 101, 100	(a, 1)
abbc	4, 4, 4, 101, 100	(c, 1)

The first and third histories have identical state-and-length evaluations. The middle history differs.

Thus the evaluation class is not contiguous, even though all three histories:

* occur on the same floor;
* have the same length;
* begin with the same two letters;
* have the same head-run length modulo five.

The problem is that #2774’s finite tag also includes the two terminal track states. Those depend on what happens deeper in the word.

I checked the BWT, LF trajectories and automaton evaluations computationally.

2. A stronger mathematical formulation

There is a true and useful result close to Claude’s conjecture.

Every fixed-prefix cylinder is an interval in lexicographic order.

Consequently, if an evaluation is determined by the first letters, each of its equivalence classes is a union of prefix-cylinder intervals.

But those intervals need not be adjacent.

Even an evaluation depending on a bounded prefix can produce interleaved equivalence classes.

What matters is therefore not merely how early the evaluation is determined, but how its equivalence relation interacts with lexicographic order.

An evaluation has contiguous classes precisely when its equivalence relation is convex in that order.

That gives us a definite mathematical property to investigate.

3. Measuring the geometrical price of forgetting

For a floor containing ordered histories , define two quantities.

The semantic quotient size:

Q_\varphi=
\left|\{\varphi(w_i):1\leq i\leq m\}\right|.

And its geometrical complexity:

G_\varphi=
1+\sum_{i=2}^{m}
\\varphi(w_i)\\ne\\varphi(w_{i-1}).

The second quantity counts the maximal consecutive regions of equal evaluation.

Their ratio,

\boxed{\Gamma_\varphi=\frac{G_\varphi}{Q_\varphi}},

measures the fragmentation of the semantic quotient in the acquisition order.

Evaluation	Semantic classes	Geometrical components	Fragmentation
Length on a single floor	1	1	1
RLE1 counterexample above	2	3	1.5
Alternating between two values across 1,000 pieces	2	1,000	500

A small semantic quotient is desirable mathematically. A small geometrical complexity is desirable computationally.

The two can differ enormously.

This is the quantitative distinction I would introduce into the algebra of forgetting.

4. The connection to automata theory

Claude is right to connect this to syntactic congruences, although I would distinguish the related constructions.

For an arbitrary evaluation , the contextual congruence is

u\equiv_E v
\iff
\forall x,y,\quad E(xuy)=E(xvy).

When is already a monoid homomorphism, this reduces to equality of its values.

Syntactic monoids, transition monoids and minimised sequential transducers are closely related, but not generally identical objects. Choffrut minimisation does not automatically establish the minimal monoid representation of every evaluation.

Nevertheless, there is a particularly attractive independent research question for the future automata-theory repository:

Which congruences of a free monoid have geometrically simple classes under lexicographic order?

And, more generally, how much fragmentation does a finite-state evaluation induce on an ordered family of words?

That connects automata theory to word-algebra and our computational acquisition problem without making any of those disciplines subordinate to mibz2.

5. The larger picture

I would now distinguish four mathematical quantities:

Information

Which distinctions determine the desired evaluation?

Algebra

Which distinctions can be forgotten compatibly with composition?

Geometry

How fragmented are the remaining distinctions in the acquisition order?

Computation

What does acquiring and evaluating those distinctions actually cost?

I think this is a richer formulation than our original observation–evaluation factorisation. It also gives a mathematical reason why an extremely compact automaton may still be computationally awkward to evaluate collectively.

I’ve checked that #2886 and word-algebra #151 are now merged. I’ve verified the counterexample independently, but made no repository changes or further steering requests.

I agree that we should leave the implementation researchers to their work. This mathematical question, however, is worth preserving in its own right.

Forgetting is algebraic. Making forgetting computationally useful is also geometrical.
