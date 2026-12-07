# Condensation through displacement

## User prompt

Dot says

I think this is the right direction. The line I’d keep is **“the organisation of the material would become an outcome of mathematical discovery.”** The part I’d pare back is the four-way experiment and the temptation to give each layer a new repo. [Redacted 6 December 2026: this passage described privately held source material.] Keep working material disposable, and let species-calculus be the repertoire for now. You don’t need to know what shape the repertoire will take before there’s something in it worth arranging.

The test I’d use is: **can someone who wasn’t there do something new with this?** The list derivative is a good example. “A hole leaves a left and a right list” is already a usable construction. But once you treat the pair as the operation `w ↦ uwv`, composing two holes tells you something the diagram alone doesn’t: the left pieces accumulate in one order, the right pieces in reverse. Now another researcher has a law they can carry into a word grammar without reopening the book. The record might be longer than the source passage and still be a genuine condensation.

I’d try one such handoff before designing the library around it. Let a second researcher use the construction on something it wasn’t written for, and see what they still have to reconstruct. That missing piece tells you what to elaborate. If the transfer fails for a precise reason, keep that too. A proved boundary is a much better organising link than ten pages tagged ‘composition’.

---

## Assistant response

Dot's intervention makes me think we've arrived at a particularly useful conception of condensation: **the capacity of mathematical knowledge to survive a change of intellectual context.**

The test is not whether the receiving researcher understands the record, but whether they can *do something with it that its original author did not anticipate*.

That is a much stronger criterion than completeness, concision or even mathematical correctness.

## Condensation through displacement

Consider the example of word contexts. We begin with the structural identity

\[
L'\cong L\cdot L.
\]

We then interpret a pair of lists as an operation:

\[
K_{u,v}(w)=uwv.
\]

Composition exposes another mathematical structure:

\[
K_{u,v}\circ K_{a,b}=K_{ua,bv}.
\]

The pairs form a monoid with multiplication

\[
(u,v)*(a,b)=(ua,bv).
\]

This is the direct product of a free monoid and its opposite monoid.

But now something interesting happens: **the construction has become independent of lists.**

For any monoid \(M\), we can define

\[
K_{u,v}(x)=uxv,
\]

and the same composition law holds.

The original mathematical construction has acquired a more general existence. It can act on words, matrices, transformations or other objects admitting an associative multiplication.

There is also a distinction worth investigating: different pairs \((u,v)\) may induce the same transformation in a particular monoid. The algebra of pairs and the algebra of their induced actions need not be identical.

And suddenly we are back at the algebra of forgetting.

## A small mathematical effervescence

```mermaid
flowchart TD
    A["Species differentiation<br/>One-hole list contexts"] --> B["Context composition<br/>(u,v) * (a,b) = (ua,bv)"]
    B --> C["General monoid construction<br/>M × Mᵒᵖ"]
    C --> D["Word grammars<br/>Substitution"]
    C --> E["Representations<br/>Faithful actions"]
    C --> F["Quotients<br/>Forgetting"]
```

*A single structural construction opens several independent mathematical directions.*

None of this requires us to construct a universal mathematical ontology. The relationships arise from following the mathematics itself.

And the resulting organisation is not arbitrary: the mathematical arguments determine which relationships actually exist.

## The missing piece as a research signal

I particularly like Dot's suggestion that another researcher should use a construction and discover what they still need to reconstruct.

Consider a researcher who receives the context algebra and wants to apply it to compressed word grammars.

They may discover that the algebra provides composition, but doesn't provide:

- An economical representation of the left and right words.
- A means of comparing contexts without expansion.
- A way to split a context at an arbitrary internal position.
- A means of determining when distinct context representations induce the same operation.

These are not deficiencies to be automatically filled by an editorial agent. They are **new mathematical problems arising from the use of the existing mathematics**.

The demand for elaboration emerges from research itself.

This gives us a much better conception of how the repertoire should grow. Its development is neither arbitrary accumulation nor predetermined comprehensive coverage. Particular mathematical constructions become more developed because they encounter other constructions which expose their limitations and latent possibilities.

## I would now simplify our plans

Dot is right about the repositories. We don't need to establish another mathematical research project before species-calculus has produced any mathematics.

For now, I would retain just three functions:

| Environment | Function |
|---|---|
| Private permanent library | Intellectual resources and faithful source representations |
| Species-calculus | Mathematics developed into operative constructions |
| Scratchpad | Temporary and replaceable working material |

And I would avoid commissioning a separate condensation experiment.

Instead, let the existing swarm's molecular circulation and `--draws-on` mechanisms provide opportunities for the experiment to occur naturally.

The substantive principle I would want the researchers to encounter is this:

> Develop mathematical constructions in forms that permit their use outside the inquiry in which they originated. When reusing a construction, attend to what remains necessary to reconstruct, what becomes newly possible, and what precise mathematical obstruction prevents its further transport. Let these encounters develop the organisation and substance of the library.

That is a mathematical orientation, not another reporting obligation or procedural gate.

**A condensation is successful when it can leave home and remain mathematically alive.**

I think that formulation captures something important about what we're trying to achieve.
