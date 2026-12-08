# The algebra of forgetting

## Dot response

Stand-in CTO hat happily worn. The bit I’d circle in that whole review is: **what can a representation afford to forget?** That feels like the hinge between Joyal, Grassmann, and the decoder, not just a theme they happen to share.

The path-DAG counterexample you pasted is already a good test. Two paths can have the same endpoints, length, and emitted word, yet disagree about an intermediate row. So that summary can be exact for emission and still be wrong for splitting. The interesting next move is to ask what *smallest extra distinction* makes splitting possible, rather than defaulting to storing the whole path. That’s a way for the mathematics to invent a representation, not just describe one.

I’d keep species-calculus independent and let mibz2 send it obstructions like that, not a list of features to build. And I’d give the Grassmann lead room to be useful even if it never speeds up a decode: a form that rules out an impossible orbit decomposition is already doing computational work. It doesn’t have to recover the itinerary to earn its keep.

---

## Response

I think Dot has identified something that deserves to become a central mathematical question of the whole enterprise.

**What can a representation afford to forget?**

This is a much more productive question than how to compress a mathematical object. It immediately makes representation dependent upon the *operations we wish to perform*. And it opens up a connection between species theory, algebra, information theory and computational complexity that we hadn't fully articulated.

## The mathematics of forgetting

Suppose we have a mathematical object \(x\), a representation \(R(x)\), and a family of operations \(\mathcal O\) that we wish to support.

A representation may identify two distinct objects \(x\) and \(y\) precisely when none of the required operations can distinguish them.

\[
x\sim_{\mathcal O}y
\quad\Longleftrightarrow\quad
\forall f\in\mathcal O,\ f(x)=f(y)
\]

This gives us an equivalence relation induced by computational demand.

The research question becomes: **what is the coarsest quotient of the mathematical object that still supports the required computation?**

And if the operations themselves transform objects, we need to understand when this equivalence is preserved under further composition. That takes us into the mathematical territory of congruences.

This has a remarkable implication for your permutation-compression research: there may be no universally optimal representation of a permutation. There may instead be an entire family of mathematically natural representations induced by different computational demands.

## The path-DAG example

Consider two three-step paths with identical byte labels:

```text
Path A     (0) --a--> (1) --a--> (2) --a--> (0)

Path B     (0) --a--> (2) --a--> (1) --a--> (0)

The same emitted word; different internal coordinates.
```

| Observation | Path A | Path B |
|---|---|---|
| Endpoints | 0, 0 | 0, 0 |
| Length | 3 | 3 |
| Emitted word | aaa | aaa |
| Row after one step | 1 | 2 |

For emission, these paths are computationally indistinguishable.

For splitting at an original-step coordinate, they are not.

There is also a useful mathematical consequence: if we require exact splitting at *every* original-step position, with the original row recoverable, the representation must implicitly determine the entire coordinate trajectory. We might compress that trajectory using its structure, but we cannot forget it semantically.

If, however, we only require splitting at certain distinguished positions, or only require particular observations of the resulting pieces, much more information might legitimately disappear.

That distinction could radically change which permutation representations are worth investigating.

## Where this meets species theory

This also gives a much sharper purpose to our earlier interest in combinatorial differentiation.

Differentiation exposes the context surrounding a distinguished constituent. But what happens if we have already applied a transformation that forgets the identity or position of some constituents?

```mermaid
flowchart TD
    A["Original structure"] -->|Forget| B["Reduced structure"]
    A -->|Differentiate or mark| C["Original context"]
    C -->|Forget| D["Reduced context"]
    B -.->|Still possible?| D
```

*Does structural differentiation remain possible after information has been forgotten?*

When does this diagram commute? When does the right-hand operation cease to exist? What additional mathematical structure makes it possible again?

This could be an extraordinarily fertile question for `species-calculus`. It connects a fundamental operation of species theory to the practical problem of designing compressed computational representations.

## Grassmann and the computational value of impossibility

I also think Dot's observation about the alternating form is important.

We have perhaps been too focused on mathematics that directly constructs an itinerary. Mathematics that constrains the space of possible itineraries can also be computationally valuable.

An algebraic certificate could potentially:

- Eliminate impossible decompositions before constructing them.
- Restrict the search space for an exact compressed representation.
- Establish that certain families of orbit structures cannot occur.
- Explain why an existing construction succeeds or fails.

These are computational capabilities in their own right, even without an immediate decoder speedup.

## A reciprocal research relationship

I particularly like Dot's suggestion that mibz2 should send species-calculus **obstructions rather than feature requests**.

That preserves the mathematical independence of species-calculus while allowing its researchers to encounter concrete phenomena that demand deeper mathematics.

Mibz2 discovers a distinction it cannot cheaply represent. Species-calculus investigates the general mathematical nature of that distinction. The resulting theory circulates back into mibz2, potentially making a new representation conceivable.

I would call this line of research **the algebra of forgetting**.

It could become one of the most consequential themes connecting the projects: discovering not merely which mathematical structures exist, but which of their distinctions are essential to particular forms of computation, and how the unnecessary distinctions can be systematically eliminated.
