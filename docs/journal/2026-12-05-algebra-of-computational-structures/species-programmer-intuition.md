# Combinatorial species for a Python and Rust programmer

## User prompt

Can you help me understand this intuition? I am a Python and Rust programmer and I have to admit I am still not fully grasping what a species is. I develop lmmx/mibz2 and am curious about the use for that (it's in the journal). Paper is https://repository.upenn.edu/server/api/core/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/content

## Assistant response

I think the most productive way for you to understand combinatorial species is through **the separation of structure, identity, data and representation**.

And there is a particularly interesting connection to mibz2: the decomposition of permutations into cycles, the symmetry of cyclic words, and the relationship between logical traversal and physical memory layout.

I've identified the paper as Brent Yorgey's *Species and Functors and Types, Oh My!* (2010). Its objective is not simply to teach combinatorics, but to develop a mathematical language for data structures that is more expressive than conventional algebraic data types. [Paper](https://repository.upenn.edu/server/api/core/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/content). <!-- Original chat citations: turn486377search35, turn486377search36 -->

## 1. Forget category theory for a moment

Suppose you have three distinct objects:

```python
U = {"a", "b", "c"}
```

Imagine being given the task of arranging them into a structure, using every object exactly once.

There are several different kinds of structure you could build.

**Linear ordering — species L**

```text
[a][b][c]     [b][a][c]
```

*Two of the six possible arrangements*

Order matters. There are 3! = 6 possible structures.

**Unordered set — species E**

```text
  ╭───────────╮
  │     a     │
  │  b     c  │
  ╰───────────╯
```

Order does not matter. There is only one possible structure.

**Directed cycle — species C**

```text
      a              a
    ↗   ↘          ↗   ↘
   c ←── b        b ←── c
```

Cyclic order matters, but there is no distinguished beginning. There are (3 − 1)! = 2 possible structures.

Each of these is a different combinatorial species.

A species is not one of the arrangements. It is the **rule defining what constitutes an arrangement, including which arrangements are considered equivalent.**

| Number of labels | List L | Set E | Cycle C |
|---:|---:|---:|---:|
| 1 | 1 | 1 | 1 |
| 2 | 2 | 1 | 1 |
| 3 | 6 | 1 | 2 |
| 4 | 24 | 1 | 6 |
| 5 | 120 | 1 | 24 |
| n | n! | 1 | (n−1)! |

This distinction between lists, sets and cycles is very important. You could represent all three using `Vec<T>` in Rust, or `list[T]` in Python. But their **mathematical semantics** are different, even though their storage representations could be identical.

Species give you a language for expressing those semantics.

## 2. What the definition actually means in Python

The first mapping in the paper, F•, can be understood as a function which takes a set of labels and describes every legal structure you can build from them.

For the list species, an executable implementation is remarkably simple:

```python
from itertools import permutations

def L(labels):
    return set(permutations(labels))
```

Calling:

```python
L({"a", "b", "c"})
```

Produces:

```python
{
    ("a", "b", "c"),
    ("a", "c", "b"),
    ("b", "a", "c"),
    ("b", "c", "a"),
    ("c", "a", "b"),
    ("c", "b", "a"),
}
```

That is precisely L[U].

The second mapping, F↔, describes how to rename the labels inside a structure.

```python
def relabel(structure, sigma):
    return tuple(sigma[x] for x in structure)
```

For example:

```python
sigma = {"a": 42, "b": 17, "c": 99}

relabel(("b", "c", "a"), sigma)
# (17, 99, 42)
```

Notice that you changed the identities of the elements, but not their arrangement.

That is the intuition behind the word *functorial*. The rules for relabeling must be consistent:

- Renaming everything to itself does nothing.
- Renaming twice is equivalent to composing the two renaming functions and renaming once.

In mathematical notation:

\[
F[\mathrm{id}]=\mathrm{id}
\]

\[
F[\tau\circ\sigma]=F[\tau]\circ F[\sigma]
\]

You can think of these as laws that your implementation must satisfy, much like the laws you might test using Rust's `proptest`.

## 3. The distinction from Rust generics

Consider the following Rust types:

```rust
struct Linear<T>(Vec<T>);
struct Circular<T>(Vec<T>);
struct Unordered<T>(Vec<T>);
```

They have identical memory layouts, but represent different mathematical objects.

For example, consider the following three values:

```python
["a", "b", "c"]
["b", "c", "a"]
["c", "a", "b"]
```

Under the semantics of each species:

| Species | Distinct structures represented |
|---|---:|
| Linear ordering | 3 |
| Circular ordering | 1 |
| Unordered set | 1 |

A conventional type constructor tells you how values are constructed and stored. A species additionally specifies their structural symmetries and how the structure responds to renaming.

There is also a subtle distinction between `Vec<T>` and L[U]. A `Vec<T>` can be arbitrarily long and repeat its elements. An L-structure on U uses precisely the supplied labels, once each.

This is why Yorgey makes that point at the end of section 2 about labels not being the data.

Consider:

```python
shape = [2, 0, 1]

content = {
    0: b"x",
    1: b"x",
    2: b"y",
}

value = b"".join(content[i] for i in shape)
# b"yxx"
```

*Structural labels — distinct identities*

```text
 [2]     [0]     [1]
  ↓       ↓       ↓
 [y]     [x]     [x]
```

*Content — potentially repeated values*

The labels are unique, but the byte values are not.

This is already strikingly relevant to your work: a BWT row has a distinct identity even when its associated byte is indistinguishable from another row's byte.

Species theory gives you a way to discuss the arrangement of these identities independently of their content.

## 4. Why is it a *calculus* of species?

This is where it gets considerably more powerful. You can perform algebra upon entire families of structures.

| Expression | Structural meaning | Programming intuition |
|---|---|---|
| 0 | No possible structure | `Never` |
| 1 | One empty structure | `()` |
| X | One labelled location | `T` |
| F + G | Either structure | `enum` |
| F · G | Pair of structures on disjoint label subsets | Tuple |
| F ∘ G | Structures made from smaller structures | Nested containers |
| F′ | Structure with a distinguished hole | Context or zipper |

The product and composition have specific rules about partitioning labels, which ordinary Rust tuples and nested containers don't enforce by themselves.

For example, the entire species of lists satisfies:

\[
L=1+X\cdot L
\]

This is essentially the structural equation behind:

```rust
enum List<T> {
    Nil,
    Cons(T, Box<List<T>>),
}
```

But because it is an algebraic equation, you can manipulate it mathematically. You can derive counts, generate valid structures, discover structural identities and even differentiate it.

**The algebra operates on the type of structure, rather than on a particular value of that structure.**

This is the central idea that makes species more interesting than simply writing another generic container library.

## 5. The connection to mibz2

I've now read your December 5 journal entries, particularly:

- [Direction — The Algebra of Computational Structures](https://github.com/lmmx/mibz2/blob/ebedf9662a144e859fc62f90c59aa6d007c34a89/docs/journal/2026-12-05-algebra-of-computational-structures/direction.md)
- [The algebra of forgetting](https://github.com/lmmx/mibz2/blob/ebedf9662a144e859fc62f90c59aa6d007c34a89/docs/journal/2026-12-05-algebra-of-computational-structures/algebra-of-forgetting.md)
- [Condensation through displacement](https://github.com/lmmx/mibz2/blob/ebedf9662a144e859fc62f90c59aa6d007c34a89/docs/journal/2026-12-05-algebra-of-computational-structures/condensation-through-displacement.md)

I can see why you've been drawn to this paper. Your wider research programme is concerned with deriving computational operations from mathematical structures, rather than merely finding mathematical descriptions of existing algorithms.

There are several particularly natural entry points.

### A permutation is itself a species

Take a permutation π represented by a successor array:

```python
pi = [2, 3, 4, 1, 0]
```

Mathematically, this consists of two disjoint cycles.

```text
      0              1
    ↗   ↘          ↓   ↑
   4 ←── 2           3

Cycle (0 2 4)    Cycle (1 3)
```

\[
\mathcal P=\mathcal E\circ\mathcal C
\]

*The species of permutations is the species of sets of cycles.*

That equation expresses the unique cycle decomposition of permutations.

Importantly, it isn't saying how to store a permutation. It is saying what a permutation *is* structurally.

You could represent that object using a dense successor array, a collection of cycles, a compressed interval permutation or some other representation entirely.

The species stays the same.

Relabeling a permutation corresponds to conjugation:

\[
\pi'=\sigma\circ\pi\circ\sigma^{-1}
\]

The labels change, but the cycle structure does not. This is exactly the functorial relabeling operation from section 2 of Yorgey's paper.

In Python:

```python
def relabel_permutation(pi, sigma):
    return {
        sigma[x]: sigma[y]
        for x, y in pi.items()
    }
```

You can therefore think of the species of permutations as an abstraction above all the concrete permutation representations you have been investigating.

## 6. Differentiating a cycle

I think this is an especially good way to appreciate why species theory might be computationally useful.

The derivative of a species is formally defined as:

\[
F'[U]=F[U\sqcup\{\star\}]
\]

You introduce one additional distinguished label, which can be interpreted as a hole.

Now apply this to the species of cycles.

**From a cycle to a linear ordering**

*Choose a distinguished location in the cycle.*

```text
★ → b → c → d → e → ★
        ↓
[b] → [c] → [d] → [e]
```

| Distinguished location | Linear ordering |
|---|---|
| a | b → c → d → e |
| b | c → d → e → a |
| c | d → e → a → b |
| d | e → a → b → c |
| e | a → b → c → d |

*The distinguished position breaks rotational symmetry and determines a linear ordering of the remaining labels.*

\[
\boxed{\mathcal C'=\mathcal L}
\]

The derivative of the cycle species is the list species.

This is a beautiful result because it is simultaneously an algebraic identity and a constructive operation.

If you distinguish a starting row in a permutation cycle, you obtain a distinguished traversal order. In species notation, the extra distinguished row is the hole, and the remaining rows form a list.

The related operation of pointing, \(X\cdot C'\), retains that distinguished row as part of the structure.

Does this remind you of the primary index in the BWT?

There is a genuine structural relationship here, although it is not a complete mathematical model of BWT inversion. The ordering of the alphabet, stable sorting and periodicity introduce further constraints.

In particular, your decoder must handle periodic inputs whose LF permutation has multiple cycles. The marked orbit need not contain every row. Your existing [towers, words and loops investigation](https://github.com/lmmx/mibz2/pull/502) explicitly addresses this distinction. <!-- Original chat citation: turn193564view0 -->

## 7. There is already established mathematics connecting species and the BWT

The Gessel–Reutenauer correspondence, which your journal mentions, establishes a bijection between words over an ordered alphabet and multisets of primitive necklaces.

A necklace is a cyclic word considered equivalent under rotation.

For example:

```text
abc ≡ bca ≡ cab
```

A primitive necklace is one which cannot be expressed as repetitions of a shorter word.

```text
abcabc  → not primitive
abcab   → primitive
```

The correspondence provides a deep connection between word combinatorics, permutation cycles and the Burrows–Wheeler transform. [Related paper: A Bijection Between Words and Multisets of Necklaces](https://reutenauer.math.uqam.ca/wp-content/uploads/2024/05/Alternating-lexico.pdf). <!-- Original chat citations: turn850950search0, turn850950search2 -->

```mermaid
flowchart TD
    W["Word<br/>Ordered alphabet"] -->|Standardisation| P["Permutation<br/>Distinct row identities"]
    P -->|Cycle decomposition| N["Primitive necklaces<br/>Word combinatorics"]
    P -->|Cycle decomposition| C["Sets of cycles<br/>Species theory"]
```

One important caveat is that an arbitrary permutation is not necessarily a valid LF permutation in the original ordered row coordinates. Species theory describes the underlying combinatorial structure, but additional order and content constraints must be retained to describe the BWT itself.

That distinction is fertile mathematical territory in its own right.

## 8. Your algebra of forgetting

This is perhaps the most interesting aspect of your journal in relation to Yorgey's paper.

Your path-DAG counterexample describes two structures:

```text
Path A    (0) ─a→ (1) ─a→ (2) ─a→ (0)
Path B    (0) ─a→ (2) ─a→ (1) ─a→ (0)
```

| Observation | A | B |
|---|---|---|
| Emitted word | aaa | aaa |
| Length | 3 | 3 |
| Endpoints | (0, 0) | (0, 0) |
| First intermediate row | 1 | 2 |

These structures become indistinguishable if your only concern is the emitted word. But they are not indistinguishable if you need to split the path at an original row coordinate.

Your journal asks what a representation can afford to forget.

Species theory provides a complementary way of asking **which distinctions belong to the structure in the first place?**

For example, you can progressively forget information:

```mermaid
flowchart TD
    A["Labelled permutation with marked row<br/>Exact identities, successors and starting point"] -->|Forget the distinguished point| B["Labelled permutation<br/>Exact successor relationships"]
    B -->|Forget individual row identities, up to isomorphism| C["Cycle type<br/>Multiset of cycle lengths"]
    C -->|Forget the decomposition| D["Cardinality<br/>Total number of rows"]
```

At each level, some operations remain possible and others become impossible.

This is where species, quotient structures, symmetry groups and your research into compressed permutation representations can meet. They are not identical mathematical theories, but they address complementary aspects of the same problem.

## 9. A differential calculus for your word grammars

Your journal already introduces:

\[
L'\cong L\cdot L
\]

Let's unpack why this matters.

From the list:

```text
a b c x d e f
```

Distinguishing and removing `x` leaves a context:

```text
a b c [HOLE] d e f
```

You now have an object that represents an operation, rather than simply a word.

```rust
struct Context<T> {
    left: Vec<T>,
    right: Vec<T>,
}
```

You can compose these contexts without filling the hole.

**Experiment with a one-hole context**

```text
Left context: abc
Right context: def

[abc] [□] [def]

Substitute a word into the hole: X
              ↓
           abcXdef
         7 characters
```

The composition law is:

\[
(u,v)*(a,b)=(ua,bv)
\]

Notice that the right-hand side accumulates in reverse order.

This is an actual algebraic law derived from the structure. It can subsequently be transported to any monoid, not just words, as your condensation journal observes.

In mibz2, the potential application would be to contexts whose left and right components are compressed grammar nodes, rather than materialised vectors.

That might allow composition, local substitution or certain modifications without expanding the word.

What it does **not** automatically provide is an efficient arbitrary-position split or recovery of lost row identities. Those are precisely the obstructions your existing research identifies.

## 10. What I would investigate in mibz2

| Research direction | Relevant species construction |
|---|---|
| Orbit decomposition | Sets of cycles |
| Starting a traversal | Pointing and differentiation |
| Cutting cycles into segments | Cycles of nonempty lists, with cuts |
| Compressed grammar contexts | One-hole derivatives |
| Structural equivalence | Symmetry and molecular species |
| Exhaustive kernel testing | Enumeration of species |
| Predicting representation sizes | Weighted species and generating functions |
| Separating row identities from bytes | Labelled shapes and content mappings |

In particular, exhaustive testing could be an immediate practical use. You could generate small decorated permutations, including different cycle types and distinguished locations, and test which representations preserve emission, splitting and coordinate recovery. Tests that claim to model valid BWT inputs would need to enforce the additional LF constraints.

The more ambitious research opportunity, though, is the derivation of operations and representations from structural equations.

I wouldn't start by implementing a Rust species library inside mibz2. I would preserve the independence of `species-calculus`, as your journal proposes, and use the concrete mathematical obstructions encountered by mibz2 as problems for that project.

## The intuition to retain when reading the paper

Whenever you see a species F, imagine three questions:

**What can I build?** Given a collection of distinct locations, what are all the admissible structures?

**What counts as the same thing?** Does order matter? Does rotation matter? Are there symmetries?

**What can I derive?** Can I combine, differentiate, decompose or transform that family of structures into another?

A species is a mathematical object upon which you can perform those operations.

An ordinary algorithm manipulates instances of data structures. A calculus of species manipulates the structural descriptions of those data structures themselves.

That is why I think it is so relevant to your ambition for an *Algebra of Computational Structures*. You are interested not merely in implementing operations efficiently, but in discovering mathematical environments in which the operations themselves emerge naturally.

---

**Reading recommendation:** In Yorgey's paper, concentrate next on sections 3 and 4, particularly product, composition and differentiation, before moving on to non-regular species and molecular decomposition. The latter will become much more intuitive once you have internalised structural symmetry.

I could access the indexed text of the paper and your actual GitHub journal entries, although the original PDF endpoint would not render. The mibz2 applications above are mathematical interpretations and proposed research directions, not demonstrated performance improvements.
