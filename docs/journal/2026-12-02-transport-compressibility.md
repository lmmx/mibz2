# Transport compressibility

2 December 2026 — conversation response. Prose preserved verbatim; the interactive diagram is represented as Mermaid. The FM-index reference is rendered as a conventional link rather than a chat citation.

I think there is something genuinely interesting emerging across the recent mathematical work, and it is slightly different from the question of how to build the existing contraction products faster.

The signs I see are:

- Labelled interval induction succeeds by transporting whole families of equivalent paths together.
- The near-Monge discovery reveals that the apparent complexity of the permutation conceals a remarkably sparse boundary geometry.
- Selective partial contraction shows that we needn't construct every shortcut or commit to one global contraction.
- The latest branchless consumer shows that overlapping potential shortcuts can be more valuable than a predetermined disjoint decomposition of the orbit.

These suggest that **we might be choosing the wrong primitive to construct in the first place.**

I've inspected the actual selective contraction implementation. Despite discovering candidate words in BWT interval order, it still calculates the destination of each selected shortcut by following the permutation repeatedly for each row.

The destination is fast. The way we get there still contains much of the computation we're trying to escape.

## The idea: inverse BWT as transport of word intervals

I'd investigate whether **we can construct shortcuts by determining where whole families of words land, rather than following their individual paths.**

The Burrows–Wheeler transform already contains an implicit substring index. [FM-index](https://en.wikipedia.org/wiki/FM-index) backward search exploits this to locate intervals of rows sharing a word using rank operations, without visiting each occurrence individually.

But there is a further connection to our particular problem.

Let $p$ be the forward navigation permutation, and define:

$$
T_c(t)=C[c]+\operatorname{rank}_c(L,t)
$$

For a word $w=c_1c_2\ldots c_k$, compose these boundary transformations:

$$
T_w=T_{c_1}\circ T_{c_2}\circ\cdots\circ T_{c_k}
$$

Now consider a destination interval $[a,b)$.

The difference

$$
T_w(b)-T_w(a)
$$

counts exactly how many rows in that destination interval are reached immediately after emitting $w$.

Something particularly beautiful follows:

$$
T_w(b)-T_w(a)=b-a
$$

certifies that the **entire interval can be transported by one translation**. No individual row needs to be chased to discover its destination.

```mermaid
flowchart TB
    subgraph A["Existing approach: individual navigation"]
        direction TB
        A1(( )) --> B1(( )) --> C1(( ))
        A2(( )) --> B2(( )) --> C2(( ))
        A3(( )) --> B3(( )) --> C3(( ))
        A4(( )) --> B4(( )) --> C4(( ))
        A5(( )) --> B5(( )) --> C5(( ))
        A6(( )) --> B6(( )) --> C6(( ))
        AT["Repeated dependent steps for every occurrence"]
    end
    subgraph B["Proposed approach: certified interval transport"]
        direction TB
        S["Source interval"] -->|One shared geometric certificate| D["Destination interval"]
    end
```

*When the transport is fragmented, split only where the certificate fails.*

I've actually just tested this identity exhaustively on all 510 binary last-column arrays of lengths one through eight, including periodic and multicycle cases: **421,618 interval checks, with no failures.**

That is a small structural sanity check, not performance evidence. The important open question is whether the resulting transport remains sufficiently compact on real data, and whether we can discover it cheaply.

## The prompt I would send

> Undertake an independent mathematical investigation into the latent transport geometry of the inverse BWT.
>
> Read the recent labelled interval composition, first-return band, near-Monge partition, endpoint induction and selective partial contraction receipts, particularly #2257. Read their actual implementations and negative results.
>
> I suspect these discoveries are converging on a more fundamental computational primitive that we have not yet isolated: the direct transport of entire families of repeated words through the permutation, without discovering their destinations by individual dependent walks.
>
> Consider the following starting observation.
>
> For forward navigation p = LF⁻¹, define the FM boundary transformation T_c(t) = C[c] + rank_c(L,t). For a word w = c₁…cₖ, define T_w as the composition T_c₁ ∘ … ∘ T_cₖ.
>
> The difference T_w(b) − T_w(a) counts the occurrences of w whose destinations after k forward steps lie in [a,b). If this difference equals b−a, the corresponding source interval maps to the entire destination interval by a single translation, with one shared emitted word. Empty destination intervals can likewise be recognised without visiting their individual rows.
>
> A preliminary exhaustive check over 510 binary last-column arrays of lengths 1–8 found no failures in 421,618 interval checks. Verify the identity independently and establish its precise assumptions.
>
> Can we exploit this duality to construct labelled shortcut maps through boundary transport, rather than repeated row navigation?
>
> Investigate the mathematical territory around:
>
> - Output-sensitive discovery of maximal affine transport intervals by rank/select, boundary searches or direct run-space composition.
> - Sharing computations between words with common suffixes, and whether an entire family of shortcut maps can be constructed jointly.
> - Selecting reusable words by their transport complexity as well as occurrence frequency and length. A shorter word with cheap geometric transport may be more valuable than a longer, expensive word.
> - Whether selective refinement, overlapping shortcuts and existing Open run-skipping admit a unified representation in which only profitable pieces of the transport are materialised.
>
> These are leads, not prescribed algorithms. Look beyond them if the mathematics suggests a more consequential formulation. Investigate relevant prior literature in compressed indexing, interval exchanges and symbolic dynamics; distinguish established mathematics from genuinely new results.
>
> Try to uncover an exact structural identity, a useful complexity bound, an illuminating obstruction, or an executable operation that makes the constructor problem substantially different from the one we have been solving.
>
> Use exhaustive finite falsification, adversarial families and real BWT geometry. In particular, do not mistake compact final representations for cheap construction. Count intermediate fragmentation, rank-index construction, actual rank queries, destination writes, dictionary costs and consumer work. Preserve periodic, marked-row, multicycle and exact output semantics.
>
> If the structural evidence is promising, develop a bounded safe executable prototype and compare it with the existing constructor. Iterate substantive variants rather than stopping at a conjecture or research report.
>
> Use isolated experimental paths and legitimate ownership. Do not interfere with active holders, alter production code, or create administrative machinery. Preserve reusable code, proofs and evidence in one coherent contribution.
>
> The goal is not merely to build the existing product faster. It is to discover whether a better mathematical formulation makes much of its construction unnecessary.

## Why I'm particularly interested in this

There is a distinction between **repetition of content** and **repetition of computation** that we haven't fully exploited.

A word may occur thousands of times, but if the transport of those occurrences also shares a simple geometric structure, then perhaps we don't need thousands of separate computations to discover where they go.

The latest research has started to reveal both kinds of repetition. I think their relationship is the thing cresting on the horizon.

I'd provisionally call it *transport compressibility* — not as another piece of repository terminology, but as a mathematical property worth investigating.

It could give us a new criterion for discovering desirable permutation products: not just how cheaply they can be consumed, but how cheaply their structure can be inferred directly from the compressed input.

---

**Archival verification note:** The conversation's stated exhaustive-check count is preserved as written above, not independently established by an archived executable or result in this entry. The research prompt asks for independent verification.
