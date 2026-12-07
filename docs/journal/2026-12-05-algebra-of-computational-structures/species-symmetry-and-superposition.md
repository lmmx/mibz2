# Species, Part III — Structures with symmetry, superposition and relations

## User prompt

Now take me onto the next part of the paper (not a small bit, I want to go through the paper in maybe three or four sections, not too narrow, I want to make a big chunk of the exposition and understand it and go over how we can relate it to mibz2 project)

## Assistant response

# Part III — Structures with symmetry, superposition and relations

*Reading Yorgey: Section 5, Beyond regular species, and Section 6, An embedded language of species.*

This is the part of the paper I have been particularly looking forward to exploring in the context of mibz2.

In our previous instalment, we developed an algebra of structures that correspond reasonably closely to conventional Rust and Haskell data types. We learned to combine them, differentiate them, solve recursive structural equations and derive computational operations from those equations.

But there was a limitation: those structures were rigid. Every constituent occupied a structurally distinguishable position.

Now we are going beyond that limitation.

We are going to encounter three particularly important ideas:

- **Symmetry:** structures can possess intrinsic equivalences that their machine representations do not express.
- **Superposition:** multiple mathematical structures can inhabit the same underlying collection of locations.
- **Functor composition:** we can construct structures whose constituents are themselves possible relationships or arrangements of the original locations.

The second and third ideas are especially important. They offer a way of understanding your decoder not just as a sequence of transformations upon bytes, but as a collection of interrelated mathematical structures inhabiting the same finite domain.

I will also develop some consequences of the theory that aren't explicitly discussed in Yorgey's paper, particularly concerning interval exchanges, permutation representations and the algebra of forgetting.

---

## 1. The species of sets — E

Yorgey begins Section 5 by introducing the species E, from the French *ensemble*.

Its definition is almost absurdly simple:

\[
E[U]=\{U\}
\]

For any finite set of labels, there is precisely one E-structure: the unordered collection of those labels. <!-- Original chat citation: turn780256search12 -->

But this innocent-looking construction is something we could not express using the algebra of regular species alone.

Consider three labels.

**Six linear orders**

```text
[a][b][c]    [a][c][b]
[b][a][c]    [b][c][a]
[c][a][b]    [c][b][a]

             ↓
     Forget the ordering
             ↓
         {a, b, c}
```

*One unordered structure*

Every linear order maps to the same unordered structure.

Mathematically, restricting ourselves to structures of size n, we can write:

\[
E_n\cong X^n/S_n
\]

Here \(S_n\) is the symmetric group of all permutations of n locations.

This notation says: take ordered n-tuples of distinct labels and identify arrangements that differ by a permutation of their positions.

This is a **quotient**.

You are probably already accustomed to writing code that performs this sort of transformation:

```python
def forget_order(xs):
    return frozenset(xs)
```

The difference is that species theory treats the resulting equivalence as part of the mathematical definition of the structure, rather than an incidental behaviour of a particular implementation.

### The important distinction between sets and bags

Yorgey makes an observation here that is particularly relevant to compression.

Suppose we have these three labels:

```python
U = {0, 1, 2}
```

And a content mapping:

```python
content = {
    0: b"a",
    1: b"a",
    2: b"b",
}
```

The shape is an unordered collection of three distinct locations.

But the content is the multiset:

```text
{a, a, b}
```

There are still three locations, even though only two distinct byte values occur.

In Python, you might represent this content using:

```python
from collections import Counter

Counter({b"a": 2, b"b": 1})
```

In Rust, you could use an array of 256 counters.

This is a significant distinction for mibz2.

A byte histogram is not the underlying set of row identities. It is a mathematical observation of a decorated unordered structure.

By forgetting which location carries which particular occurrence of a byte, we retain multiplicities but lose coordinate identity.

That is already an instance of your algebra of forgetting.

---

## 2. The first genuinely non-regular algebraic constructions

Once E is available, Yorgey constructs several useful species using familiar operations from Part II. <!-- Original chat citation: turn780256search12 -->

### Selecting an element

\[
\varepsilon=X\cdot E
\]

Remember that the partitional product distributes labels between its operands.

X requires precisely one label. E receives all the remaining labels.

Consequently, this expression describes a distinguished element of a finite set.

```text
{a, b, [c], d, e}
```

\[
\underbrace{X}_{c}\cdot\underbrace{E}_{\{a,b,d,e\}}
\]

*One distinguished location; an unordered complement.*

The complement contributes no additional choice once we know the selected element and the original label set.

This means we can use E to absorb labels whose internal arrangement is irrelevant.

Think about the primary row of a BWT block. If all we want to describe is the selection of a row from the available domain, without yet modelling the permutation or the byte distribution, this is precisely an ε-structure.

### Selecting a subset

\[
\mathcal W=E\cdot E
\]

Here we partition the labels into two distinguishable unordered collections.

One collection is the selected subset; the other is its complement.

**The species of subsets**

*Toggle membership of any element.* (Static journal version: each element may independently belong to either component.)

```text
[a]  b  [c]  d  [e]  f

Selected subset: a, c, e
Complement: b, d, f
```

*Six labels admit 2⁶ = 64 possible subsets.*

A bitset is one possible representation of this structure.

Your choice of anchors for a first-return construction can likewise be described as a subset of the row domain.

If we restrict the number of anchors to k, we obtain:

\[
E_k\cdot E
\]

And there are exactly:

\[
\binom nk
\]

such structures on n labels.

The structural description immediately gives us a quantitative description of the space of possibilities.

### Partitioning a set

Now use species composition:

\[
\Pi=E\circ E_+
\]

This is an unordered collection of nonempty, unordered collections.

In other words, a set partition.

```text
╭────────────────────────────────╮
│  {a, d, f}   {b, e}   {c}      │
╰────────────────────────────────╯
```

\[
\big\{\{a,d,f\},\{b,e\},\{c\}\big\}
\]

*Every label belongs to one nonempty block. Neither the blocks nor their members have an intrinsic ordering.*

Now we have something much richer.

A partition induces an equivalence relation:

\[
a\sim b
\iff
a,b\text{ belong to the same block}
\]

Conversely, an equivalence relation induces a partition.

This is the formal bridge between species and the classification of locations according to some shared property.

In mibz2, you could partition rows according to their emitted bytes, their orbit membership, their interval membership or some other observational equivalence.

Those partitions need not agree with one another. And shortly, we will learn how to put several of them on the same domain.

## 3. The species of cycles — C

The second primitive non-regular species Yorgey introduces is the species of directed cycles.

A cycle is a nonempty linear ordering considered modulo cyclic rotation.

For example:

\[
(a,b,c,d)\equiv(b,c,d,a)
\]

But generally:

\[
(a,b,c,d)\not\equiv(a,d,c,b)
\]

Reversing the direction is not the same as rotating.

**One cycle, five linear representations**

```text
a → b → c → d → e → a

[a] [b] [c] [d] [e]
[b] [c] [d] [e] [a]
[c] [d] [e] [a] [b]
[d] [e] [a] [b] [c]
[e] [a] [b] [c] [d]
```

*The representation changes, but the underlying successor relation does not.*

Yorgey represents cycles using ordinary lists but defines equality modulo rotation. <!-- Original chat citation: turn780256search12 -->

In Python, we could implement a canonical representation:

```python
def canonical_cycle(xs):
    xs = tuple(xs)

    if not xs:
        raise ValueError("Empty cycle")

    return min(
        xs[i:] + xs[:i]
        for i in range(len(xs))
    )
```

For example:

```python
canonical_cycle(("b", "c", "a"))
# ('a', 'b', 'c')
```

This simple implementation examines all rotations and is quadratic in the length of the cycle. More efficient minimum-rotation algorithms exist.

But I want to draw your attention to something deeper than the complexity of this algorithm.

**We have introduced an external ordering of the labels in order to choose a representative of a structure that does not intrinsically possess a starting point.**

That distinction is tremendously important.

### Canonicalization is not necessarily natural

Suppose you choose the smallest label as the beginning of a cycle.

```text
a → b → c → a
```

Your canonical representative is:

```text
abc
```

Now relabel using:

```python
sigma = {
    "a": "z",
    "b": "x",
    "c": "y",
}
```

Applying the relabeling to your original canonical representative produces:

```text
zxy
```

But canonicalizing the relabeled cycle produces:

```text
xyz
```

These are equivalent cycles, but they are different lists.

In other words, canonicalization and arbitrary relabeling do not commute.

This is an example of a failure of **naturality**.

It does not make canonicalization incorrect. It tells us that canonicalization depends upon additional structure: the ordering of the labels.

And this introduces a distinction that is especially pertinent to mibz2:

| Intrinsic structure | Additional structure |
|---|---|
| Directed cycle | Distinguished starting point |
| Set of rows | Numerical ordering of rows |
| Cyclic word | Lexicographic ordering of its rotations |
| Permutation | Particular coordinate representation |
| Collection of intervals | Chosen interval ordering |

A mathematically natural construction should not accidentally depend upon something that belongs only to its representation.

Conversely, when a construction really does require an ordering, that ordering should be made an explicit part of the mathematical object.

This observation will lead us directly to Yorgey's Cartesian product of species.

---

## 4. Why differentiation breaks symmetry

We already encountered the identity:

\[
C'=L
\]

But now that we understand symmetry more thoroughly, we can appreciate why this is true at a deeper level.

A directed cycle of n distinct labels possesses n rotational symmetries.

Suppose we want a function that selects one distinguished element from every cycle, without relying on the names or external ordering of its labels.

Can such a function exist?

Consider:

```text
a → b → c → a
```

Suppose the function selects a.

But rotating the labels from a to b, b to c and c to a preserves the original cycle.

If our selection function respects relabeling, it must now select b.

Yet its input structure has not changed.

We have a contradiction.

There is no natural way to select an element of an arbitrary nonempty directed cycle.

You must introduce some additional information.

```text
     a                         [a]
   ↗   ↘                     ↗     ↘
  c ←── b       →           c  ←──  b

 3 symmetries                1 symmetry
```

*Distinguishing a single vertex eliminates the rotational symmetry of a directed cycle.*

The primary index of a BWT block can be understood as a particular instance of this kind of symmetry-breaking information, though the full BWT has additional constraints.

And we can express pointing algebraically:

\[
C^\bullet=X\cdot C'
\]

Since \(C'=L\),

\[
C^\bullet=X\cdot L
\]

But \(X\cdot L=L_+\), the species of nonempty linear orders.

Consequently:

\[
\boxed{C^\bullet\cong L_+}
\]

A pointed cycle is equivalent to a nonempty list.

This is stronger than saying that you can represent a cycle with a list. It states precisely what additional information is required to make the representation reversible.

An unpointed cycle forgets the beginning. A pointed cycle retains it.

---

## 5. Differentiating the species of permutations

Yorgey observes that permutations decompose into unordered collections of directed cycles:

\[
\mathcal P=E\circ C
\]

This is one of the most elementary and beautiful identities in species theory.

I want to explore some consequences of it beyond those developed in the paper.

Start with:

\[
\mathcal P=E\circ C
\]

Differentiate using the chain rule:

\[
\mathcal P'=(E'\circ C)\cdot C'
\]

Now, what is the derivative of E?

An unordered set with one additional distinguished label has exactly one possible structure over the remaining labels.

Therefore:

\[
E'=E
\]

And we already know:

\[
C'=L
\]

Substituting both identities:

\[
\mathcal P'=(E\circ C)\cdot L
\]

Hence:

\[
\boxed{\mathcal P'=\mathcal P\cdot L}
\]

What does this mean computationally?

A permutation with a distinguished hole consists of:

- The cycle containing the hole, opened into a linear traversal of its remaining labels.
- An arbitrary permutation consisting of all the other cycles.

```text
★ → a → b → c → ★      d → e → f → d

                  ↓

[a] [b] [c]       ×    d → e → f → d

Linear context L       Remaining permutation
```

\[
\mathcal P'=\mathcal P\cdot L
\]

The related pointed species satisfies:

\[
\mathcal P^\bullet
=X\cdot\mathcal P'
\]

Therefore:

\[
\boxed{\mathcal P^\bullet=\mathcal P\cdot L_+}
\]

We have derived a structural decomposition of a permutation with a marked starting point.

This immediately suggests an API:

```rust
struct PointedPermutation {
    marked_orbit: NonEmptyPath,
    remaining_orbits: Permutation,
}
```

Of course, this is a conceptual type, not a proposal to replace your existing representation with materialized arrays.

The point is that the mathematics explains why a distinguished orbit and the residual permutation are fundamentally different constituents.

### The relevance to periodic BWT inputs

If the LF permutation consists of multiple cycles, the primary row distinguishes only one of them.

That is exactly what the equation describes.

It does not tell us that traversing the marked orbit once reconstructs the entire block. A periodic BWT input may require repeated traversal, and the original block length remains significant.

Your [Lyndon literature investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-lyndon-literature.md) already distinguishes ordinary BWT inversion from inversion of the extended and bijective transforms through their cycles.

Species theory provides an elegant structural language in which those distinctions can be expressed.

---

## 6. Cartesian product — two structures inhabiting the same domain

This is probably the single most important new construction in this instalment.

In Part II, we learned the partitional product:

\[
(F\cdot G)[U]
=
\bigsqcup_{A\sqcup B=U} F[A]\times G[B]
\]

It divides the available labels between two structures.

But Yorgey now introduces another product:

\[
\boxed{(F\times G)[U]=F[U]\times G[U]}
\]

Here, both structures inhabit the entire underlying label set. <!-- Original chat citation: turn211472search13 -->

**Partitional product versus Cartesian product**

```text
Partitional product F · G

           a  b  c  d
                │
         ┌──────┴──────┐
         ↓             ↓
      F(a,b)         G(c,d)

Cartesian product F × G

       F     a    b    c    d
             │    │    │    │
       G     a    b    c    d
```

*In the Cartesian product, the two structures refer to the same underlying identities. The payload does not need to be duplicated.*

This is not merely a technical variation of the product operation. It gives us an entirely different way of conceiving complex data structures.

Think of a graph database in which the same records participate in several different relationships.

Or a Rust arena in which several indices refer to the same collection of objects.

```rust
struct Superimposed<F, G, T> {
    data: Vec<T>,
    first: F,
    second: G,
}
```

The structures F and G might contain indices into `data`, rather than their own copies of the data.

The essential mathematical property is that both describe relationships on the same support.

### Different multiplicative identities

The distinction between the two products is revealed by their identities:

\[
F\cdot 1\cong F
\]

But:

\[
F\times E\cong F
\]

Why?

Because E supplies exactly one structure on any given label set.

Adding an E-structure to an existing F-structure contributes no additional information.

This is analogous to pairing a value with a unit value, except that E extends that idea uniformly across every possible support size.

It is interesting that the unordered set, which appeared to be a rather uninteresting primitive, now becomes the multiplicative identity of a different algebra.

---

## 7. Superimposing equality and ordering

Yorgey uses Cartesian products to describe the information made available by equality and ordering constraints in polymorphic programs.

An equality relation partitions the labels into equivalence classes. An ordering of those classes adds further information. <!-- Original chat citation: turn211472search13 -->

For example, suppose these are the bytes associated with six distinct rows:

```text
Row:   0   1   2   3   4   5
Byte:  n   n   b   a   a   a

                ↓

byte a          byte b        byte n
{3, 4, 5}       {2}           {0, 1}
```

*Row identities are partitioned according to byte equality, and the resulting classes are ordered by byte value.*

An unordered partition is:

\[
E\circ E_+
\]

An ordered partition is:

\[
L\circ E_+
\]

The second expression describes a total preorder on the labels: labels can be equivalent to one another, but the equivalence classes themselves have a linear ordering.

For a comparison-based generic algorithm, this may describe everything the algorithm can observe about the payload.

The actual numeric values could change, while the comparison results remain identical.

For example:

```python
a = [20, 10, 20, 30]
b = [ 2,  1,  2,  3]
```

Both arrays have the same equality and relative-order structure.

A comparison-only sorting algorithm cannot distinguish them through comparisons.

A byte-level CRC algorithm certainly can.

That is a very concrete illustration of the algebra of forgetting: the equivalence appropriate to an object depends upon the operations we intend to perform.

For mibz2, the distinction is particularly important because the LF permutation depends upon the ordering and equality of bytes, whereas the emitted output and its CRC depend upon the actual bytes.

Those are different mathematical interpretations of the same data.

---

# 8. The BWT as a superposition of structures

Now I want to develop an application that goes beyond the paper itself.

I think Yorgey's Cartesian product gives us a particularly natural language for understanding the interval-exchange perspective that mibz2 has been developing.

Consider the last column of the BWT of `banana`:

```text
nnbaaa
```

We have six row identities:

```text
0 1 2 3 4 5
```

And several structures on them:

| Structure | Species or mathematical description |
|---|---|
| Original numerical row order | L |
| LF permutation | E ∘ C |
| Equality of emitted bytes | E ∘ E₊ |
| Ordering of byte classes | L ∘ E₊ |
| Selected primary row | X · E |
| Selected anchors | E · E |

Instead of viewing these as unrelated intermediate values, we could imagine a composite species describing their superposition:

\[
L\times\mathcal P
\times(L\circ E_+)
\times\varepsilon
\]

This expression says that the same underlying domain carries a row order, permutation, ordered partition and distinguished element.

**But this expression alone describes too much.**

It allows arbitrary independent choices of those structures.

A valid LF permutation must satisfy a compatibility condition connecting the row order, byte classes and successor mapping.

This brings us to a fundamental distinction:

- Species operations construct spaces of possible structures.
- Additional equations and predicates identify the admissible combinations within those spaces.

Provided the predicates are invariant under transport of all the constituent structures, these restrictions can themselves define species.

This is where your research could begin to use species as a genuine mathematical specification language.

## 9. Deriving the interval-exchange structure

Your [November 10 Rauzy–Veech journal entry](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-rauzy-veech.md) describes the LF permutation as a discrete interval exchange, determined by run lengths and two orderings of the runs.

I find this particularly interesting in light of the paper.

Let us label the three runs of `nnbaaa`:

```text
A = nn
B = b
C = aaa
```

The top ordering of the runs is:

```text
A B C
```

Their bottom ordering, obtained by stable sorting by byte, is:

```text
C B A
```

**LF as a discrete interval exchange**

```mermaid
flowchart TD
    subgraph Top["Top — original column"]
      direction LR
      A["A: nn"] ``` B["B: b"] ``` C["C: aaa"]
    end
    subgraph Bottom["Bottom — stably sorted column"]
      direction LR
      C2["C: aaa"] ``` B2["B: b"] ``` A2["A: nn"]
    end
    A --> A2
    B --> B2
    C --> C2
```

*The intervals are exchanged without changing the relative order of rows within each interval.*

The relevant objects are:

\[
R=\{A,B,C\}
\]

Two linear orderings of R:

\[
t=(A,B,C),\quad b=(C,B,A)
\]

And a positive integer length assigned to each run:

\[
\lambda(A)=2,\quad
\lambda(B)=1,\quad
\lambda(C)=3
\]

This is a Cartesian product of two list structures on the run labels, together with length information.

At the run level, its underlying species is:

\[
L\times L
\]

Both lists refer to exactly the same set of run identities.

But we can do something even more interesting.

Instead of representing each run by its integer length, imagine representing it by a nonempty ordered collection of row identities.

Then the entire interval-exchange presentation has the species:

\[
\boxed{\mathcal I=(L\times L)\circ L_+}
\]

Read this carefully.

An I-structure is composed of:

1. A partition of the row labels into nonempty blocks.
2. A linear ordering within every block.
3. Two independent linear orderings of the resulting blocks.

The internal ordering of each block is shared by both external orderings.

That sharing is precisely what makes the movement of each interval orientation-preserving.

This expression captures the combinatorial skeleton of a discrete interval-exchange presentation.

### Why I find this construction particularly promising

It is a genuine composition of two different operations in Yorgey's calculus:

- Cartesian product describes two orderings of the same objects.
- Species substitution expands each of those objects into a nonempty interval.

From these two operations, we obtain a family of permutation presentations.

There are additional conditions needed for canonical maximal runs, stable byte sorting and valid BWT blocks. Moreover, different interval subdivisions may induce the same permutation.

Nevertheless, the structural expression is meaningful independently of BWT. It describes a more general class of interval-exchange presentations.

That makes it the kind of construction that could belong in species-calculus and subsequently circulate back into mibz2.

### An executable model

```python
def interval_exchange(top, bottom, lengths):
    top_start = {}
    bottom_start = {}

    offset = 0

    for run in top:
        top_start[run] = offset
        offset += lengths[run]

    n = offset
    offset = 0

    for run in bottom:
        bottom_start[run] = offset
        offset += lengths[run]

    pi = [None] * n

    for run in top:
        for i in range(lengths[run]):
            pi[top_start[run] + i] = (
                bottom_start[run] + i
            )

    return pi
```

For the example:

```python
interval_exchange(
    top=["A", "B", "C"],
    bottom=["C", "B", "A"],
    lengths={"A": 2, "B": 1, "C": 3},
)

# [4, 5, 3, 0, 1, 2]
```

This is precisely the LF permutation of `nnbaaa`, using zero-based row indices.

**Experiment with interval exchanges**

*Keep the top order ABC. Change the bottom order or interval lengths to construct a different permutation.*

| Bottom order | λ(A) | λ(B) | λ(C) | Resulting permutation π |
|---|---:|---:|---:|---|
| ABC | 2 | 1 | 3 | [0, 1, 2, 3, 4, 5] |
| ACB | 2 | 1 | 3 | [0, 1, 5, 2, 3, 4] |
| BAC | 2 | 1 | 3 | [1, 2, 0, 3, 4, 5] |
| BCA | 2 | 1 | 3 | [4, 5, 0, 1, 2, 3] |
| CAB | 2 | 1 | 3 | [3, 4, 5, 0, 1, 2] |
| CBA | 2 | 1 | 3 | [4, 5, 3, 0, 1, 2] |

(Static journal version of the interactive experiment; the executable model above permits changing the lengths as well.)

Notice that the permutation is completely determined without storing each successor individually.

The species expression describes the presentation. The lengths and orders are a compressed realization of it.

And mibz2's existing interval-exchange research goes substantially further: it performs operations on that compressed realization directly.

Species theory offers us a language for describing the mathematical family on which those operations act.

---

## 10. A mathematical characterization of LF compatibility

We have just seen how Cartesian products can describe several structures independently, and how compatibility conditions restrict the admissible combinations.

Let's investigate an example of such a condition.

The LF permutation of a column L is given by:

\[
\pi(i)=C(L[i])+
|\{j<i:L[j]=L[i]\}|
\]

Here, C denotes the cumulative number of symbols smaller than a given symbol, rather than the cycle species.

This immediately tells us that if two rows have the same byte, their relative order must be preserved:

\[
i<j,\quad L[i]=L[j]
\quad\Longrightarrow\quad
\pi(i)<\pi(j)
\]

This is stable sorting.

Now introduce the inverse permutation:

\[
\psi=\pi^{-1}
\]

And let F denote the sorted column.

For `nnbaaa`, we obtain:

| Index j | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---:|---:|---:|---:|---:|---:|
| F[j] | a | a | a | b | n | n |
| ψ(j) | 3 | 4 | 5 | 2 | 0 | 1 |

Notice what happens inside each equal-byte block of F.

The corresponding sequence of original row indices is increasing.

```text
a block: 3, 4, 5
b block: 2
n block: 0, 1
```

The descents in ψ occur where:

```text
5 → 2
2 → 0
```

A descent cannot occur within an equal-byte block.

Therefore, **every descent of ψ forces a boundary between distinct byte classes in the sorted column.**

This leads to a useful exact characterization.

Let:

\[
D(\psi)=
\{j:\psi(j)>\psi(j+1)\}
\]

Then a nondecreasing sorted column F is compatible with ψ precisely when:

\[
F[j]<F[j+1]
\quad\text{for every }j\in D(\psi)
\]

At other positions, equality or strict increase is permitted.

The original column can then be recovered by:

\[
L[\psi(j)]=F[j]
\]

This is a known kind of relationship between standardization, permutations and descent sets. The following counting consequence is particularly useful for our purposes.

### Counting compatible columns

Suppose we have an ordered alphabet of q available symbols, a permutation of n rows, and d descents in its inverse.

The number of columns whose LF permutation equals that given permutation is:

\[
\boxed{
\binom{q+n-1-d}{n}
}
\]

when \(q\ge d+1\), and zero otherwise.

Why?

We are counting nondecreasing sequences of length n over q symbols, with strict increases at d prescribed positions. Removing the prescribed increments reduces the problem to an ordinary stars-and-bars count.

This establishes the minimum alphabet size necessary to realize a given LF permutation:

\[
\boxed{q_{\min}=d+1}
\]

For nonempty permutations, this is an exact condition for realization as the stable-sort LF mapping of some column.

It is not, by itself, a condition that the column is a valid ordinary cyclic BWT image.

**LF-compatible byte assignments**

| Number of rows n | Inverse-permutation descents d | Alphabet size q | Minimum alphabet | Compatible columns |
|---:|---:|---:|---:|---:|
| 6 | 2 | 2 | 3 | 0 |
| 6 | 2 | 3 | 3 | 1 |
| 6 | 2 | 4 | 3 | 7 |
| 6 | 2 | 5 | 3 | 28 |

\[
\binom{3+6-1-2}{6}=1
\]

*There are too few symbols to accommodate the mandatory strict increases.* (When q < d + 1.)

*Each admissible sorted column determines a unique original column for this fixed permutation.*

### Why this is relevant to species-calculus

Consider the research programme of exhaustive testing of permutation-compression algorithms.

We could generate arbitrary permutations and then ask:

- Which of them can arise from binary alphabets?
- Which require larger alphabets?
- How many compatible byte assignments exist?
- How does alphabet size constrain the permutation family?

Rather than filtering an enormous collection of arbitrary permutations by trial and error, we now have a mathematical characterization derived from the compatibility of two superimposed structures.

This is a relatively small example, but I think it illustrates what you want from an algebra of computational structures.

We begin with a structural relation and derive a capability.

---

## 11. Superposition as symmetry reduction

There is another beautiful consequence of Cartesian products which Yorgey does not develop at length here.

Suppose we have an F-structure f and a G-structure g on the same labels.

A relabeling is a symmetry of the superimposed structure precisely when it preserves both f and g.

Thus:

\[
\boxed{
\operatorname{Aut}(f,g)
=
\operatorname{Aut}(f)\cap
\operatorname{Aut}(g)
}
\]

Superimposing another structure can reduce the available symmetries.

Consider a directed cycle with six locations. Its rotational symmetry group has six elements.

Now associate bytes with the locations.

**Symmetry of a decorated cycle**

| Decoration | Symmetries | Rotations preserving the byte content | Smallest period |
|---|---:|---|---:|
| aaaaaa | 6 | 0°, 60°, 120°, 180°, 240°, 300° | 1 |
| ababab | 3 | 0°, 120°, 240° | 2 |
| abcabc | 2 | 0°, 180° | 3 |
| abcdef | 1 | 0° | 6 |

*The smallest period is 2.* (For the initial decoration ababab.) *The number of surviving rotations is 6 divided by that period.*

There is a very direct connection here between group theory and combinatorics on words.

For a cyclic word of length n whose smallest period is p, there are:

\[
\frac np
\]

rotations that preserve the word.

A primitive word has smallest cyclic period n, and therefore no nontrivial rotational symmetry.

This leads us toward the Gessel–Reutenauer correspondence and the study of primitive necklaces mentioned in your journal.

But it also provides a more general conceptual framework:

**Adding observable information to a structure changes which transformations are invisible.**

If we additionally superimpose a linear row ordering, all relabeling symmetries disappear, because a finite linear order is rigid.

If we forget that row ordering, rotational or other symmetries may reappear.

This gives a precise mathematical interpretation to at least one aspect of the algebra of forgetting.

---

## 12. Deriving the structure of first-return maps

I think we can now make a more substantial connection to mibz2's permutation-contraction research.

Suppose you have a cycle:

```text
0 → 4 → 1 → 5 → 2 → 3 → 0
```

And you select a nonempty subset of its rows as anchors:

```text
A = {0, 2}
```

We have superimposed two structures:

- A directed cycle C.
- A nonempty subset of its underlying labels.

Using the notation ℘ for the subset species, as in Yorgey's paper, this is a restricted form of:

\[
C\times\wp
\]

Now split the cycle immediately before every anchor.

```text
[0] → 4 → 1 → 5 → [2] → 3 → [0]

Anchors: 0 and 2

               ↓

[0 4 1 5]  →  [2 3]
 Length 4     Length 2

               ↓

     ┌─── 4 steps ───→┐
    [0]              [2]
     └←── 2 steps ────┘
```

*The first-return permutation on the anchors is 0 → 2 → 0. Each contracted transition carries a path through the original domain.*

What are the resulting objects?

Each segment is a distinguished anchor followed by a possibly empty list of non-anchor rows.

Its species is:

\[
X\cdot L
\]

And the segments themselves form a directed cycle.

Consequently, we obtain the species:

\[
C\circ(X\cdot L)
\]

But \(X\cdot L=L_+\).

Therefore:

\[
\boxed{C\circ L_+}
\]

This describes a directed cycle segmented into nonempty linear paths.

And we have a direct constructive isomorphism:

\[
C\times\wp_+
\cong C\circ L_+
\]

where \(\wp_+\) denotes nonempty subsets of the support.

Given a cycle and a nonempty anchor subset, we split immediately before every anchor.

Given a cycle of nonempty lists, we concatenate the lists cyclically and designate the first member of every list as an anchor.

Those operations are inverses.

I particularly like this result because it is an actual application of species theory to the mathematical structure of a first-return construction.

### Counting all possible anchored decompositions

A directed cycle on n labels has \((n-1)!\) possible arrangements.

There are \(2^n-1\) nonempty subsets of its labels.

Therefore:

\[
|(C\circ L_+)[n]|
=
(n-1)!(2^n-1)
\]

For precisely k anchors:

\[
(n-1)!\binom nk
\]

| Number of rows | Directed cycles | Cycles with nonempty anchor subsets |
|---:|---:|---:|
| 1 | 1 | 1 |
| 2 | 1 | 3 |
| 3 | 2 | 14 |
| 4 | 6 | 90 |
| 5 | 24 | 744 |
| 6 | 120 | 7,560 |

As it happens, cycles of nonempty lists are one of the concrete enumeration examples Yorgey uses in Section 6.

This is an especially pleasing point of contact between his exposition and your research.

---

## 13. Generalizing from cycles to permutations

We can now extend the previous construction.

An arbitrary permutation may contain multiple cycles.

Suppose we select an arbitrary anchor subset, potentially leaving some cycles entirely unmarked.

Every cycle belongs to one of two structural classes:

- An unanchored directed cycle, C.
- A directed cycle segmented at one or more anchors, \(C\circ L_+\).

Taking an unordered collection of these components gives:

\[
\boxed{
E\circ\left(C+C\circ L_+\right)
}
\]

Equivalently:

\[
\boxed{
\mathcal P\times\wp
\cong
\mathcal P\cdot
\big(E\circ(C\circ L_+)\big)
}
\]

The left-hand side describes an arbitrary permutation together with a subset of distinguished rows.

The right-hand side decomposes the object into the permutation of unanchored cycles and the segmented cycles that encounter anchors.

This is the natural mathematical setting for a selective first-return construction.

```mermaid
flowchart TD
    A["Permutation with selected anchors<br/>𝒫 × ℘"] --> B["Unanchored cycles<br/>𝒫<br/>Orbits invisible to the return map"]
    A --> C["Segmented cycles<br/>E ∘ (C ∘ L₊)<br/>Return-map orbits with original paths"]
```

The return map retains the ordering of the segments while changing the domain from all original rows to the anchors.

We may then interpret each segment in a suitable algebra.

| Segment interpretation | Information retained |
|---|---|
| Natural number | Number of original steps |
| Byte word | Emission |
| Parikh vector | Symbol multiplicities |
| Row sequence | Exact original-step geometry |
| State transfer | Effect on decoder state |
| CRC transfer | Effect on the checksum |

Notice the distinction between the structural decomposition and the interpretation of the resulting constituents.

Species theory gives us the decomposition. The selected algebra tells us what computations remain possible on the compressed pieces.

This connects very closely with the work we discussed in the previous instalment.

And it also gives us a more precise statement of the obstruction recorded in your [algebra of forgetting journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md).

The isomorphism is reversible when the complete segment structures are retained.

But if those segment structures are replaced by emitted words, we have performed an additional quotient.

That quotient is not necessarily reversible for coordinate-dependent computations.

---

# 14. Functor composition — structures of possible structures

The last major operation in Section 5 is called *functor composition*, and Yorgey denotes it by a square:

\[
F\square G
\]

It is important not to confuse this with ordinary species composition.

We previously learned:

\[
F\circ G
\]

This partitions the original labels into blocks, gives each block a G-structure, and organizes those structures using F.

Functor composition instead has the definition:

\[
\boxed{(F\square G)[U]=F[G[U]]}
\]

That means:

1. Generate the entire set of G-structures on U.
2. Treat those structures themselves as labels.
3. Construct an F-structure on that new label set.

Yorgey particularly emphasizes its usefulness for describing graphs and relations. <!-- Original chat citation: turn211472search13 -->

### Understanding the difference

Suppose our original support is:

```text
U = {a, b, c}
```

Let G be the species of two-element subsets:

\[
G=E_2\cdot E
\]

There are three possible G-structures:

```text
{a,b}
{a,c}
{b,c}
```

Now take F to be the subset species.

\[
\wp\square G
\]

We are selecting a subset of all possible pairs.

And what is a simple undirected graph?

Precisely a subset of the possible unordered pairs of distinct vertices.

**Constructing graphs through functor composition**

*Select which possible pairs become edges.*

```text
Selected: a — b, b — c
Not selected: a — c

     a
    /
   b ───── c
```

\[
\mathrm{Graph}=\wp\square(E_2\cdot E)
\]

*Selected edges: 2. Three vertices admit eight possible simple graphs.*

This is remarkably concise.

We have constructed an entire species of graphs from combinations of sets, subsets, products and functor composition.

The same technique describes many different relational structures.

| Structure | Universe of possible relations |
|---|---|
| Undirected graph without loops | Unordered pairs of distinct vertices |
| Directed graph without loops | Ordered pairs of distinct vertices |
| Directed graph with loops | All ordered pairs |
| Hypergraph | Suitable subsets of the vertex set |

For any such universe, the subset species selects which relations actually exist.

In particular, recalling \(\varepsilon=X\cdot E\), the Cartesian product

\[
\varepsilon\times\varepsilon
\]

describes a pair of distinguished elements from the same support, allowing both selections to coincide.

So the species of all binary relations is:

\[
\boxed{
\mathrm{Rel}=
\wp\square(\varepsilon\times\varepsilon)
}
\]

A permutation is a special kind of binary relation, subject to the requirement that every location has exactly one incoming and one outgoing edge.

Consequently, we now have two radically different descriptions of permutations:

\[
\mathcal P=E\circ C
\]

And:

\[
\mathcal P=
\mathrm{Rel}_{\text{one-in, one-out}}
\]

The first describes them through their decomposition into cycles.

The second describes them through local constraints on the successor relation.

These are two ways of generating the same mathematical family.

Each makes different operations and properties more visible.

---

## 15. Why this matters for representation discovery

I want to connect the preceding observation to the larger mathematical ambitions of mibz2.

A permutation admits several equivalent descriptions:

| Presentation | Primitive constituents | Particularly visible operations |
|---|---|---|
| Successor function | Individual mappings | Applying π |
| Binary relation | Directed edges | Relational composition |
| Cycle decomposition | Directed cycles | Orbit traversal |
| Interval exchange | Ordered intervals | Translation and contraction |
| Return-map presentation | Segmented orbits | Skipping intermediate steps |
| Annotated path grammar | Shared concatenations | Composition and splitting |

All of these can describe closely related mathematical objects, but they do not have the same computational costs or retain exactly the same information in every variant.

For example, relation composition expresses:

\[
R_{\pi\circ\tau}
=
R_\pi\circ R_\tau
\]

But a dense relation matrix is almost certainly an undesirable representation of an ordinary permutation.

Likewise, the cycle decomposition exposes orbit membership but does not necessarily make interval translation easy to discover.

The interval-exchange presentation exposes local regularity in the row coordinates but does not immediately expose the complete orbit decomposition.

This is why I think your research is more interesting than simply searching for a faster representation of a permutation.

You are investigating the transformations between mathematical descriptions, and asking whether computation becomes easier in one description than another.

Species theory provides part of the language for discussing these alternative constructions.

Word algebra provides another part. Transformation monoids, interval exchanges, relational algebra and representation theory provide others.

The intellectual opportunity is at their intersections.

---

# 16. Section 6 — An embedded language of species

We have now arrived at Section 6 of Yorgey's paper.

This is where he turns the mathematical notation we have been learning into an embedded programming language.

Until now, we've treated species expressions such as:

\[
E\circ C
\]

as mathematical specifications.

Yorgey's observation is that we can also treat them as expressions in a domain-specific language.

His Haskell implementation uses a type class to provide different interpretations of the same expression. <!-- Original chat citation: turn345905search23 -->

This is very familiar territory for a programmer.

Consider a simplified Rust trait:

```rust
trait SpeciesAlgebra: Sized {
    fn zero() -> Self;
    fn one() -> Self;
    fn singleton() -> Self;
    fn set() -> Self;
    fn cycle() -> Self;

    fn sum(self, rhs: Self) -> Self;
    fn product(self, rhs: Self) -> Self;
    fn compose(self, rhs: Self) -> Self;
    fn cartesian(self, rhs: Self) -> Self;
    fn differentiate(self) -> Self;
}
```

We can now define the species of permutations without choosing a particular interpretation.

```rust
fn permutations<A: SpeciesAlgebra>() -> A {
    A::set().compose(A::cycle())
}
```

This function does not specify whether we are counting permutations, generating permutations, constructing an expression tree or performing some other interpretation.

The meaning depends on the implementing type.

For example:

```rust
let specification = permutations::<Expr>();
let counts = permutations::<GeneratingSeries>();
let generator = permutations::<Enumerator>();
```

These are illustrative interfaces, not existing types in mibz2 or a complete implementation of Yorgey's library.

But the architecture is important.

```mermaid
flowchart TD
    A["One structural expression<br/>E ∘ C"]
    A --> B["Enumeration<br/>Generate all admissible structures."]
    A --> C["Counting<br/>Determine how many structures exist."]
    A --> D["Random generation<br/>Sample from the structural family."]
    A --> E["Symbolic manipulation<br/>Transform the expression itself."]
```

We are separating abstract syntax from semantic interpretation.

The same structural specification can become the input to several different mathematical processes.

### Deep and shallow embeddings

There are two familiar approaches you could take in Rust.

A deep embedding would represent the expressions explicitly:

```rust
enum SpeciesExpr {
    Zero,
    One,
    Singleton,
    Set,
    Cycle,

    Sum(Box<Self>, Box<Self>),
    Product(Box<Self>, Box<Self>),
    Compose(Box<Self>, Box<Self>),
    Cartesian(Box<Self>, Box<Self>),

    Differentiate(Box<Self>),
}
```

This would enable symbolic rewriting, normalization, inspection and serialization.

A shallow embedding instead interprets operations directly in a chosen algebra, using something like the trait above.

You do not necessarily need to construct an intermediate syntax tree.

Yorgey's type-class approach is closer to this second style, while still permitting syntax trees as one possible interpretation.

For species-calculus, this distinction could be useful when considering how mathematical constructions become operative.

A structural expression could be a durable symbolic object, but its interpretation need not be limited to a single computational implementation.

---

## 17. A concrete application: structural generation of test cases

Let's return to our expression for anchored cycles:

\[
C\circ L_+
\]

We have already derived its meaning and its counting formula.

We can also derive an exhaustive generator.

```python
from itertools import permutations


def anchored_cycles(labels):
    labels = tuple(labels)

    if not labels:
        return

    first, *rest = labels
    n = len(labels)

    for tail in permutations(rest):
        cycle = (first, *tail)

        for mask in range(1, 1 << n):
            anchors = frozenset(
                cycle[i]
                for i in range(n)
                if mask & (1 << i)
            )

            yield cycle, anchors
```

We fix one label at the beginning of the cycle's representation to avoid generating rotationally equivalent duplicates.

The anchor subset remains independent of that representational choice.

Then we construct its segmented representation:

```python
def segment_cycle(cycle, anchors):
    if not anchors:
        raise ValueError("At least one anchor required")

    start = next(
        i for i, row in enumerate(cycle)
        if row in anchors
    )

    ordered = cycle[start:] + cycle[:start]

    segments = []

    for row in ordered:
        if row in anchors:
            segments.append([])

        segments[-1].append(row)

    return tuple(map(tuple, segments))
```

We now have a small constructive model of first-return contraction.

The number of generated cases is independently predicted by the mathematics:

```python
cases = list(anchored_cycles(range(4)))

assert len(cases) == 90
```

The generator could be used to test a compressed first-return representation against a straightforward reference implementation.

It naturally generates cases with adjacent anchors, long unanchored stretches, singleton cycles and every possible anchor count.

By extending the specification to unordered collections of cycles, we would also generate permutations with unanchored orbits.

That is a more mathematically principled way of constructing a test family than inventing individual edge cases one at a time.

The next level would be interpreting the same structural expression as a counting algorithm and checking that enumeration agrees with the independent count.

That brings us directly to the subject of the next instalment.

---

# 18. A research direction: operations that descend through forgetting

There is one further mathematical idea I want to introduce before we finish.

It is not a topic Yorgey explicitly develops in these sections, but it follows naturally from the questions in your journal.

Suppose we have a forgetful map:

\[
q:A\longrightarrow B
\]

For instance, A could be the set of exact path structures, and B the set of corresponding emitted words.

Now suppose we have an operation on exact paths:

\[
f:A\longrightarrow A
\]

We would like to know whether there exists an operation on the reduced representation:

\[
\bar f:B\longrightarrow B
\]

such that:

\[
\boxed{\bar f\circ q=q\circ f}
\]

```text
      A ──── f ────→ A
      │              │
    q │              │ q
      ↓              ↓
      B ──── f̄ ? ───→ B
```

*Does the reduced operation exist?*

This diagram expresses the question:

Can we perform an operation after forgetting information and obtain the same observable result as performing it before forgetting?

There is an exact criterion.

For a surjective quotient map q, the reduced operation exists if and only if:

\[
q(x)=q(y)
\implies
q(f(x))=q(f(y))
\]

In words:

Whenever the representation considers two objects equivalent, applying the operation must not subsequently make them distinguishable.

This is a standard quotient construction, but it becomes particularly powerful when interpreted in the context of compressed computation.

### Example: a histogram

Suppose:

\[
q(w)=\operatorname{histogram}(w)
\]

Reversing a word descends through this quotient:

\[
q(\operatorname{reverse}(w))=q(w)
\]

You do not need to reconstruct the word to determine the histogram of its reversal.

But extracting the first byte does not descend through the histogram quotient.

```text
ab → histogram {a:1, b:1}
ba → histogram {a:1, b:1}
```

The histograms agree, but the first bytes differ.

The representation has forgotten information required by the observation.

### Example: your path-DAG obstruction

Consider the two paths from your journal:

```text
A: 0 → 1 → 2 → 0
B: 0 → 2 → 1 → 0
```

Suppose both emit `aaa`.

A representation retaining only emitted word, length and endpoints identifies them.

But splitting after one original step exposes different intermediate rows.

The operation does not descend through that quotient when the result is required to include the intermediate coordinate.

The precise mathematical obstruction is now visible.

And this leads to a more general research question:

Can we characterize which species constructions, structural transformations and interpretations are compatible with particular forgetful maps?

That would be a genuine algebra of forgetting, rather than merely a collection of examples of information loss.

---

# What we have learned in Part III

We've covered the remaining fundamental species operations in the paper, including those that go beyond conventional algebraic data types.

| Construction | Mathematical meaning | Relevance to mibz2 |
|---|---|---|
| E | Unordered collection | Multiplicities and forgotten ordering |
| X · E | Distinguished element | Primary row, anchor |
| E · E | Subset | Anchor selection |
| E ∘ E₊ | Set partition | Equivalence classes |
| L ∘ E₊ | Ordered partition | Byte equality and ordering |
| C | Directed cyclic ordering | LF orbits |
| E ∘ C | Permutation | Cycle decomposition |
| C ∘ L₊ | Segmented cycle | First-return paths |
| F × G | Superimposed structures | Multiple relationships on one domain |
| (L × L) ∘ L₊ | Two orderings of common segments | Interval-exchange presentations |
| F □ G | Structures on possible structures | Relations and graphs |

For me, the three most significant mathematical expressions emerging from this reading in relation to your project are:

\[
\boxed{\mathcal P'=\mathcal P\cdot L}
\]

A permutation with a hole decomposes into an opened orbit and the remaining permutation.

\[
\boxed{\mathcal I=(L\times L)\circ L_+}
\]

An interval-exchange presentation consists of two linear orderings of a common collection of internally ordered segments.

\[
\boxed{
\mathcal P\times\wp
\cong
\mathcal P\cdot
\big(E\circ(C\circ L_+)\big)
}
\]

An anchor-decorated permutation decomposes into unanchored cycles and cycles segmented at their anchors.

These are not speedup claims. They are structural constructions, and each invites further mathematical investigation.

## What I would investigate in species-calculus

I would be particularly interested in developing a mathematical theory of **superimposed, compatible and selectively forgotten structures**.

Ordinary species operations permit us to construct families of structures. Cartesian products permit those structures to coexist on the same support. Compatibility constraints then identify which combinations are mathematically meaningful.

Finally, quotient maps allow us to ask which constituent structures can be forgotten without preventing desired computations.

This could form a powerful conceptual sequence:

```mermaid
flowchart TD
    A["Generative structural algebra<br/>Construct families of mathematical objects"]
    A --> B["Superposition<br/>Let multiple structures inhabit a common domain"]
    B --> C["Compatibility<br/>Determine which combinations are admissible"]
    C --> D["Interpretation<br/>Realise structures in computational algebras"]
    D --> E["Selective forgetting<br/>Retain precisely the distinctions required by computation"]
```

What interests me most about this progression is that it could give a mathematical account of how new computational representations are invented.

Not just how they are implemented, nor merely how their correctness is proved after the fact, but how their existence might be suggested by manipulating more fundamental mathematical structures.

---

## Next instalment — Counting, molecular species and the extended calculus

In Part IV, the final instalment, we will cover Sections 7 and 8.

These will take us considerably further into:

- Exponential generating functions.
- Ordinary generating functions and cycle index series.
- Weighted and multisort species.
- Virtual species and structural subtraction.
- Molecular species and the classification of structural symmetries.
- Generic programming and systematic test generation.

I particularly want to dwell on molecular species, because they offer an extraordinarily general way of decomposing families of mathematical structures into fundamental symmetry classes.

We will also see why:

\[
L(x)=\frac1{1-x}
\]

\[
E(x)=e^x
\]

\[
C(x)=-\log(1-x)
\]

And therefore:

\[
\mathcal P(x)=
\exp(-\log(1-x))
=\frac1{1-x}
\]

The species of permutations and the species of linear orders have identical exponential generating functions.

Yet they have radically different structural symmetries.

They count the same, but they are not isomorphic species.

**This is a beautiful illustration of the distinction between quantitative equivalence and structural equivalence — another instance of what a mathematical representation can afford to forget.**

---

*Source and scope note:* I reopened the indexed text of pages 8–10 of [Yorgey's original paper](https://repository.upenn.edu/server/api/core/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/content), covering Sections 5 and 6. The original PDF rendering endpoint remained inaccessible. I also consulted the actual mibz2 Rauzy–Veech, Lyndon literature and algebra-of-forgetting journal entries. The extended permutation identities, interval-exchange specification, LF compatibility derivation and first-return constructions are my mathematical exposition connecting those sources, rather than results explicitly stated by Yorgey. The illustrative Python and Rust code has not been executed against the mibz2 codebase.
