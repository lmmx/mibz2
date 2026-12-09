# Plactic slippage and the algebra of BWT inversion

## Prompt

> so take the repo lmmx/mibz2 which tries to get faster bzip2 decoding by optimising bwt inversion, does plactic monoid idea imply the possibility of a slippage or even earthquake in terms of the usage of a somehow ‘forgotten’ order info trick that would allow the BWT inv permutation to be compressed or otherwise walked faster (it uses rauzy induction)

## Response

I think there is a genuinely interesting research direction here, particularly because `mibz2` has already moved beyond treating BWT inversion as an arbitrary permutation walk.

The distinction I'd make is that **the plactic monoid is probably not the algebra you want to use directly, but the principle behind its construction is very much worth investigating.**

From the repository's published changelog, `mibz2` has already developed several of the ingredients that could make this fruitful:

- **Cells:** Rauzy–Veech induction over BWT run records, constructing a grammar rather than traversing the 3.6 MB T-vector.
- **Lazy induction:** avoiding some of the work of explicitly maintaining the induced structure.
- **Grammar replay:** separating the discovery of the reconstruction from its execution.
- **Stop and walk:** investigating whether induction can be terminated early, with the residual structure walked instead. <!-- Original chat citations: turn368595search0, turn368595search7 -->

What you're suggesting, as I understand it, is another level of abstraction: whether there are equivalences between configurations of the inversion problem that permit a cheaper reconstruction without having to respect every intermediate ordering decision.

## 1. Rauzy induction is already a kind of tectonics

Let \(L\) be the BWT last column. The LF permutation is given by

\[
\operatorname{LF}(i)=C[L_i]+\operatorname{rank}_{L_i}(L,i)
\]

using zero-based, exclusive rank.

Within a monochromatic run, this becomes a translation:

\[
\operatorname{LF}(i)=i+\delta_j.
\]

The permutation therefore consists of rigid intervals that have been displaced relative to one another.

```text
Domain intervals: | A | B | C | D |
                    ↘   ↘ ↙   ↙
Image intervals:  | C | A | D | B |
```

*Illustrative interval exchange. Internal order is rigid; relative interval order changes.*

Rauzy induction exploits exactly this rigidity. Instead of following individual points around the permutation, it manipulates whole intervals and their first-return itineraries.

It is already exploiting the fact that much of the pointwise permutation information is redundant.

But there might also be redundancy **in the ordering of the interval manipulations themselves**.

That is where I would look for your slippage.

## 2. Why ordinary plactic equivalence isn't enough

There is an immediate obstruction. Consider the plactically equivalent permutations

\[
132\equiv312.
\]

Interpreted as permutations in one-line notation, they have completely different cycle structures.

| 132 | 312 |
|---|---|
| (1)(2 3) | (1 3 2) |
| Two cycles | One cycle |

Plactic equivalence preserves subsequence structure but not the dynamics of permutation iteration.

For BWT inversion, the dynamics are precisely what we care about.

So we cannot simply take the LF permutation, compute its Young tableau and discard the rest. We would have forgotten the wrong information.

However, this suggests a much more interesting question:

**Is there an analogue of the plactic congruence specifically for labelled interval exchange transformations, whose invariant is the reconstructed text?**

## 3. The slippage: conditional commutation of induction operations

Suppose your induction generates a history

\[
H=e_1e_2e_3\cdots e_m,
\]

where each \(e_i\) represents an interval contraction, grammar construction or another induction operation.

Currently, those operations are discovered and executed in some order.

But is that order fundamental?

Suppose two operations \(A\) and \(B\) affect independent parts of the interval structure. If neither modifies anything the other reads or writes, then they can commute.

\[
AB\equiv BA
\]

More interestingly, perhaps some operations only become interchangeable in a particular context:

\[
ABC\equiv BAC.
\]

That would be closer to a Knuth-like relation.

```mermaid
flowchart TD
 S -->|A| AS["A(S)"]
 S -->|B| BS["B(S)"]
 AS -->|B| R["S′"]
 BS -->|A| R
```

*A commuting diamond: different induction schedules produce equivalent residual states and reconstruction grammars.*

The relevant mathematical frameworks here are **trace monoids, rewriting systems, confluence and partially commutative algebra**.

If you could establish a useful family of commuting diamonds, you might be able to:

- Reorder induction operations for cache locality.
- Batch independent contractions.
- Avoid maintaining intermediate interval configurations.
- Fuse multiple grammar-building operations.
- Parallelise parts of the induction itself.

This would mean forgetting the **chronology of reconstruction**, rather than the order of the reconstructed text.

There is a caveat: standard Rauzy induction has a prescribed next move. To exploit this freedom, you would likely need a more general first-return contraction system, rather than merely rearranging the existing Rauzy loop.

## 4. The earthquake: quotienting whole orbit segments

This is where I think the potentially larger opportunity lies.

Within an interval exchange, nearby points often travel together for extended periods.

Suppose \(i\) and \(i+1\) remain in the same translation piece for \(k\) successive iterations. Then

\[
T^j(i+1)=T^j(i)+1
\]

for every \(0\leq j\leq k\).

If the pieces are also monochromatic, both trajectories emit identical words during that period.

```text
T⁰  ••••
         ╲
T¹             ••••
               ╱
T²       ••••
              ╲
T³                  ••••

Four trajectories, one shared itinerary
```

*A bundle of adjacent points moving together through successive interval translations.*

We can describe this entire bundle with something like

\[
(\text{start},\text{width},\text{displacement},\text{word}).
\]

Instead of treating this as \(wk\) individual permutation transitions, for width \(w\) and itinerary length \(k\), we treat it as one geometrical object with a shared output word.

This overlaps substantially with what Rauzy towers and grammar-producing induction already accomplish.

But the further question is whether you can identify and merge **equivalent itineraries that occur in different towers**, including ones that are not geometrically adjacent.

Two towers might have completely different geometrical histories but produce the same word.

For reconstruction purposes, their differences may be irrelevant, provided their exit routing and output placement are preserved separately.

That gives you two distinct structures:

```mermaid
flowchart TD
 I["Labelled interval exchange<br/>Geometry, lengths, routing, induction history"] --> R["Routing<br/>Where each itinerary belongs"]
 I --> W["Word algebra<br/>Canonical shared itinerary representations"]
 R --> O["Reconstruction<br/>Grammar expansion, copies and residual walks"]
 W --> O
```

The opportunity is to make the word algebra substantially smaller than the geometry that generated it.

Even ordinary grammar hash-consing only identifies structurally identical productions. A stronger equivalence could identify different production trees that generate the same text:

\[
(AB)C=A(BC)
\]

or

\[
(AB)^3=ABABAB.
\]

These are elementary examples, but they suggest the possibility of a much richer canonicalisation system.

## 5. There actually is a mathematical object called the forgotten monoid

Curiously, Lascoux and Schützenberger also introduced something literally called the **forgotten monoid**.

For permutations, its equivalence classes are determined by just two things:

- The total inversion count.
- The relative order of the smallest and largest elements.

There are only

\[
n^2-3n+4
\]

forgotten equivalence classes among \(n!\) permutations. <!-- Original chat citation: turn877150search0 -->

**Permutations versus forgotten classes**

*Logarithmic scale (original chart values)*

| n | Permutations | Forgotten classes |
|---:|---:|---:|
| 4 | 24 | 8 |
| 6 | 720 | 22 |
| 8 | 40,320 | 44 |
| 10 | 3,628,800 | 74 |
| 12 | 479,001,600 | 112 |

It's an extraordinary reduction in information, although again it does not preserve the orbit information needed for BWT inversion.

The intellectual lesson is that surprisingly simple local rewriting rules can induce enormous global reductions in the number of distinguishable states.

Finding the corresponding rules for BWT reconstruction would be the breakthrough.

## 6. A particularly relevant new paper

There is also a 2026 paper that seems directly relevant to `mibz2`:

[Bounding the Average Move Structure Query for Faster and Smaller RLBWT Permutations](https://drops.dagstuhl.de/storage/00lipics/lipics-vol371-sea2026/html/LIPIcs.SEA.2026.9/LIPIcs.SEA.2026.9.html).

It establishes amortised constant-time move queries over complete single-cycle traversals, with run-proportional working space, and introduces an implementation called **Orbit**. It also investigates replacing conventional balancing with interval length capping. <!-- Original chat citation: turn368595search5 -->

This is particularly interesting in conjunction with `mibz2`'s stop-and-walk research: perhaps the residual permutation left after partial induction can be walked using a compact move structure, rather than either continuing induction or reverting to a large pointwise table.

That is a more immediately actionable route than the speculative plactic connection.

## 7. What I would actually investigate in mibz2

| Experiment | Hypothesis | Potential |
|---|---|---|
| Induction commutation | Some contractions can be reordered or batched | Faster induction |
| Semantic grammar interning | Different derivations generate identical words | Smaller grammars |
| Tower coalescence | Distinct towers share equivalent reconstruction behaviour | Less geometric bookkeeping |
| Orbit-style residual walker | Partial induction leaves a cheaply navigable permutation | Better hybrid inversion |
| Contextual rewriting | Several induction operations admit an equivalent macro-operation | Fewer dependent operations |
| Canonical residual states | Different induction histories converge to equivalent problems | Reusable or simplified computation |

I would initially use the existing induction-trace instrumentation to investigate the frequency and cost of these opportunities, before implementing a new mathematical representation.

In particular, measure the number of distinct geometry states versus the number of distinct emitted words, and how much induction work is spent constructing semantically redundant grammar rules.

I've examined the published repository changelogs rather than audited the current Rust implementation, so these are research hypotheses, not verified gaps in the existing algorithm or demonstrated speedups.

## 8. The deeper possibility

I would frame the overarching research question as:

> What is the coarsest efficiently computable equivalence on labelled interval exchange reconstruction states that preserves exact text recovery and admits cheaper induction or traversal?

This is essentially asking for a reconstruction-specific analogue of the plactic monoid.

You cannot forget the order of the decoded bytes. But you may be able to forget the order of the operations that discover them, the distinctions between equivalent derivations, and some of the geometrical structure that encodes them.

The asymptotic cost of emitting \(n\) bytes remains at least \(\Omega(n)\). The opportunity is to make the expensive, latency-bound part of discovering those bytes much smaller, transferring work into contiguous, bandwidth-bound reconstruction.

**The slippage would be freedom to reorder the induction. The earthquake would be discovering that large portions of the induction need never take place at all.**
