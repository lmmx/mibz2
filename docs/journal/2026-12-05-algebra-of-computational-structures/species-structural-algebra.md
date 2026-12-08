# Species, Part II — An algebra of structures

## User prompt

Now take me onto the next part of the paper (not a small bit, I want to go through the paper in maybe three or four sections, not too narrow, I want to make a big chunk of the exposition and understand it and go over how we can relate it to mibz2 project)

## Assistant response

# Part II — An algebra of structures

*Reading Yorgey: Section 3, Regular species, and Section 4, Virtual species.*

I suggest we divide the entire paper into four substantial instalments:

| Instalment | Subject | Central question |
|---|---|---|
| I — Completed | Definition of species | What is a structure, independently of its representation? |
| **II — Here** | Regular species and structural algebra | How can we construct, transform and solve equations involving structures? |
| III | Non-regular species and symmetry | How do we describe cycles, sets and structures beyond ordinary algebraic data types? |
| IV | Interpretation, enumeration and extensions | How do structural descriptions become computational instruments? |

The second instalment is particularly important for your *Algebra of Computational Structures* research, because this is where we move from species as a descriptive language to species as **objects of algebraic manipulation**.

In the previous discussion, we established that a species describes all possible structures over a supplied set of distinct labels.

Now we are going to stop defining those families individually. Instead, we will construct an algebra in which entire families become operands.

There is a parallel with the history of mathematics here. Knowing what a number is does not give you algebra. Algebra begins when you have operations upon numbers, equations involving them, and laws allowing you to transform those equations.

Yorgey is about to do something analogous with data structures.

---

## 1. The primitive species: 0, 1 and X

Yorgey begins Section 3 by developing regular species from elementary constructions. These are deliberately close to the algebraic data types familiar to functional programmers. <!-- Original chat citations: turn101642search12, turn101642search11 -->

There are three fundamental building blocks.

| | Building block | Meaning |
|---|---|---|
| ∅ | **0 — Impossible structure** | No structures exist, regardless of the supplied labels. |
| () | **1 — Empty structure** | Precisely one structure exists, containing no labels. |
| [a] | **X — Singleton structure** | Precisely one location, occupied by the supplied label. |

The distinction between 0 and 1 is fundamental.

| Supplied labels U | 0[U] | 1[U] | X[U] |
|---|---|---|---|
| ∅ | ∅ | {()} | ∅ |
| {a} | ∅ | ∅ | {a} as singleton structures |
| {a,b} | ∅ | ∅ | ∅ |

Zero means there is no inhabitant. One means there is an inhabitant, but it requires no labels.

Their Rust counterparts are approximately:

```rust
enum Zero {}

struct One;

struct X<T>(T);
```

This might seem almost trivially obvious. But it establishes an important foundation: **structural impossibility and structural emptiness are different mathematical objects.**

Think about a decoder operation that accepts an empty path versus one that cannot be performed at all. An identity operation is not the absence of a valid operation.

Another useful detail is that 2 means two distinct structures requiring no labels:

```rust
enum Two {
    A,
    B,
}
```

A boolean flag, for example, can distinguish two possible shapes without introducing another labelled location.

That is already a departure from the intuition that every constituent of a data structure must correspond to an element of its payload.

## 2. Species sum: alternative possibilities

Species addition is the mathematical equivalent of a tagged union.

Suppose we define:

\[
F=1+X
\]

This describes a structure that is either empty or has one labelled location.

In Rust:

```rust
enum Optional<T> {
    Empty,
    Present(T),
}
```

In other words, `Option<T>`.

However, the interesting thing about the algebra is that alternatives retain their identities.

Consider:

\[
F=X+X
\]

For a single label `a`, there are two possible structures:

```text
Left variant       Right variant
    [a]                 [a]
```

*Identical label support, but different structural alternatives.*

Mathematically, this is a disjoint union, not ordinary set union.

\[
(F+G)[U]=F[U]\sqcup G[U]
\]

So we can write:

\[
X+X=2X
\]

The equality means a structural isomorphism exists, not that the two representations are literally identical.

### Isomorphisms as executable mathematics

This is one of the most significant details in Yorgey's treatment. He doesn't just state algebraic laws; he represents the laws as reversible functions in Haskell.

We can do something similar in Rust:

```rust
enum Either<A, B> {
    Left(A),
    Right(B),
}

fn swap<A, B>(value: Either<A, B>) -> Either<B, A> {
    match value {
        Either::Left(a) => Either::Right(a),
        Either::Right(b) => Either::Left(b),
    }
}
```

This function witnesses the law:

\[
A+B\cong B+A
\]

Apply it twice and you recover your original value.

The algebraic equation has become an executable transformation.

Yorgey's Figure 7 introduces precisely this idea of representing isomorphisms by a pair of polymorphic functions, one in each direction. <!-- Original chat citations: turn101642search11, turn401246search12 -->

For mibz2, this suggests a useful distinction between two kinds of transformations:

- **Isomorphisms:** changing representation without losing mathematical information.
- **Quotients:** changing representation by intentionally identifying previously distinguishable objects.

Your algebra of forgetting is largely concerned with the second. But the first gives us a powerful means of rearranging an object before deciding what can be forgotten.

---

## 3. Species product: partitioning a resource

This is where species theory starts to differ substantially from what you might expect from ordinary programming.

The product of F and G is not simply:

```python
(F(labels), G(labels))
```

That would give both structures access to the same labels.

Instead, you **partition the available labels between the two structures**.

Formally:

\[
(F\cdot G)[U]=
\bigsqcup_{A\sqcup B=U}F[A]\times G[B]
\]

Every label belongs to exactly one of the two components.

**The partitional product F · G**

*Change the allocation of labels between the two components.*

```text
         a   b   c   d   e
                  │
          ┌───────┴───────┐
          ↓               ↓
       F: a, c         G: b, d, e
       2 labels        3 labels
```

*Tap any label to move it to the other component.* (Static journal version: each label may independently be allocated to either component.)

*All five labels are conserved. None is duplicated or discarded. There are 2⁵ = 32 possible allocations before imposing the requirements of F and G.*

The product species is particularly interesting from a Rust programmer's perspective because it embodies something resembling **disjoint ownership of a finite resource**.

The resemblance is mathematical rather than a claim about Rust's borrow checker. Nevertheless, I think it is a good intuition.

The labels aren't copied into both sides. They are distributed between the sides.

### An executable Python definition

```python
from itertools import product

def species_product(F, G, labels):
    labels = tuple(labels)

    for allocation in product([False, True], repeat=len(labels)):
        left = [
            x for x, flag in zip(labels, allocation)
            if flag
        ]
        right = [
            x for x, flag in zip(labels, allocation)
            if not flag
        ]

        for f in F(left):
            for g in G(right):
                yield f, g
```

Notice how generic this is.

We haven't specified what F and G actually are. The combinator provides a general construction applicable to any two species.

Yorgey's Figure 9 implements this construction using a function for generating all two-way partitions of the labels. <!-- Original chat citation: turn401246search12 -->

### Why X² means an ordered pair

Take:

\[
X^2=X\cdot X
\]

And supply two labels, `a` and `b`.

There are exactly two admissible structures:

```python
("a", "b")
("b", "a")
```

Each X must receive exactly one label.

Likewise:

\[
|X^n[n]|=n!
\]

This is why powers of X correspond to ordered sequences of fixed length.

The algebra is beginning to explain the factorials rather than merely recording them.

### The application to mibz2

Consider a traversal that visits distinct rows:

```text
0 → 4 → 1 → 7 → 2 → 9
```

Suppose we divide it into two nonempty segments:

```text
[0 → 4 → 1] [7 → 2 → 9]
```

These segments occupy disjoint sets of row identities.

The partitional product models the structural resource allocation, whilst concatenation describes how the segments are assembled into a traversal.

For nonempty linear orders \(L_+\), the species

\[
L_+\cdot L_+
\]

describes an ordered pair of nonempty lists using all the available labels, without duplication.

Equivalently, it describes a nonempty list with a distinguished **internal cut**, with at least one element on either side.

This is a useful structural model of splitting a path that has no repeated rows. Repeated visits, shared DAG nodes, boundary states and LF order constraints would require additional modelling.

There is a subtle but essential point here: the species product is commutative **up to isomorphism**, even though word concatenation is not commutative.

The isomorphism swaps the components. It does not assert that concatenating them in either order yields the same word.

That distinction between the algebra of structures and the algebra of operations on their contents will recur throughout our study.

## 4. Recursive species and the implicit species theorem

This is where the paper starts to become especially interesting for mathematical invention.

You are familiar with defining recursive data types in Rust:

```rust
enum List<T> {
    Nil,
    Cons(T, Box<List<T>>),
}
```

In species theory, we write:

\[
L=1+X\cdot L
\]

Read this not as an assignment, but as an equation whose unknown is an entire family of structures.

What species L satisfies this equation?

We can begin with the species of impossibility, 0, and repeatedly apply the right-hand side.

**Constructing the list species through iteration**

| Iteration | Species | Structures |
|---|---|---|
| 0 | 0 | None |
| 1 | 1 | ε |
| 2 | 1 + X | ε, □ |
| 3 | 1 + X + X² | ε, □, □□ |
| 4 | 1 + X + X² + X³ | ε, □, □□, □□□ |
| 5 | 1 + X + X² + X³ + X⁴ | ε, □, □□, □□□, □□□□ |

*Each iteration introduces structures of the next length. Previously constructed possibilities remain.*

The successive approximations converge coefficient by coefficient to:

\[
L=1+X+X^2+X^3+\cdots
\]

Which is exactly the species of all finite linear orderings.

The operation used here is called a **least fixed point**.

\[
L=\mu\ell.\,(1+X\cdot\ell)
\]

Rather than manually describing lists of every possible length, we specify a law from which the entire infinite family arises.

### Why do we need a theorem?

Not every recursive structural equation makes sense.

Consider:

\[
F=F
\]

Every species satisfies it. It tells us nothing.

Or:

\[
F=1+F
\]

This would require a finite set of structures to be in bijection with itself plus one extra structure. There is no solution in ordinary finite-valued species.

By contrast:

\[
F=X+X\cdot F
\]

is productive: every recursive step introduces a new labelled location. For a finite label supply, the recursion must eventually terminate.

The implicit species theorem provides conditions under which recursive structural equations have unique solutions of the appropriate kind.

For a two-sort specification

\[
F=H(X,F)
\]

the paper later gives conditions including

\[
H(0,0)=0,\qquad
\frac{\partial H}{\partial Y}(0,0)=0.
\]

For the list species, one can handle the empty structure separately and apply the theorem to nonempty lists. <!-- Original chat citations: turn401246search14, turn401246search15 -->

The intuitive significance is that recursion must construct something rather than simply invoking itself without progress.

### The mibz2 connection

Think about the word grammars you have been using to represent expanded words economically.

A grammar can describe an enormous word through a relatively small number of recursive constructions:

```text
A = "ab"
B = A A
C = B B
D = C C
```

There are two different mathematical objects here:

- The expanded word.
- The grammar describing how to construct it.

The grammar itself has structural laws. If its dependency graph is acyclic, expansion has a well-defined meaning.

But now imagine going further: instead of inventing each grammar transformation individually, we investigate the mathematical equations governing families of grammars, and derive transformations from those equations.

That is where the work on implicit species equations and combinatorial Newton iteration, mentioned in your journal, could become interesting.

There is an important limitation, however. An ordinary species equation for trees describes tree-shaped structures, not DAGs with shared subexpressions. Sharing is additional structure and cannot be silently inferred from a tree specification.

The distinction between the unfolded mathematical object and the shared representation is precisely one of the things your research needs to account for.

---

## 5. The remarkable example of binary trees and parenthesizations

Yorgey gives a particularly good demonstration of what algebraic reasoning about structures can achieve.

Consider the species of binary trees whose internal nodes carry labels:

\[
B=1+X\cdot B^2
\]

In Rust:

```rust
enum Tree<T> {
    Empty,
    Node {
        label: T,
        left: Box<Tree<T>>,
        right: Box<Tree<T>>,
    },
}
```

Now consider a completely different-looking type:

```rust
enum Paren<T> {
    Leaf(T),
    Pair(Box<Paren<T>>, Box<Paren<T>>),
}
```

This corresponds to the species of binary parenthesizations:

\[
P=X+P^2
\]

Here, labels occur at leaves rather than internal nodes.

```text
Binary tree B                 Parenthesization P

       b                              ●
     /   \                          /   \
    a     c                        ●     ●
   / \   / \                      / \   / \
  □   □ □   □                    z   a b   c

3 labelled nodes              4 labelled leaves
                              ((z a) (b c))
```

*Adding one extra label allows a binary tree's internal labels to be transferred to the leaves of a parenthesization.*

At first glance, these are just two different data types.

But watch what happens when we manipulate the equation for B.

\[
B=1+XB^2
\]

Multiply both sides by X:

\[
XB=X+X^2B^2
\]

Regroup:

\[
XB=X+(XB)^2
\]

Now introduce a name for the entire expression:

\[
Q=XB
\]

Then:

\[
Q=X+Q^2
\]

But this is precisely the equation defining P.

Under the uniqueness conditions of the implicit species theorem, we therefore conclude:

\[
\boxed{P\cong X\cdot B}
\]

We have discovered a structural isomorphism between two data types by algebraic manipulation. Yorgey's Figures 12–15 develop this example. <!-- Original chat citation: turn401246search14 -->

And this is not just a statement about the number of structures. There is a reversible transformation between them.

Here is one Python realization of that isomorphism. Represent an empty tree by `None`, a node by `(label, left, right)`, and a parenthesization by tagged tuples.

```python
def to_paren(extra, tree):
    if tree is None:
        return ("leaf", extra)

    label, left, right = tree

    return (
        "pair",
        to_paren(extra, left),
        to_paren(label, right),
    )


def from_paren(paren):
    tag, *parts = paren

    if tag == "leaf":
        return parts[0], None

    left, right = parts

    extra, left_tree = from_paren(left)
    label, right_tree = from_paren(right)

    return extra, (label, left_tree, right_tree)
```

The two functions are inverses.

What I find compelling about this example is the direction of discovery.

We didn't begin with an algorithm and subsequently prove a theorem explaining it. We manipulated an equation until it revealed an algorithm.

### Why this matters for your research programme

This is a concrete example of what you have been pursuing under the banner of an *Algebra of Computational Structures*.

Suppose two intermediate representations in mibz2 have different recursive specifications. If we can manipulate those specifications until they become equivalent, we may discover a transformation between the representations.

The next question would be whether that transformation can exploit shared structure, locality or compressed storage.

The algebra establishes the existence and structure of a transformation. Its implementation cost remains a separate question.

That is a useful division of intellectual labour between species-calculus and mibz2.

## 6. Regular species: what does *regular* actually mean?

Section 3.2 now takes a step back and explains why the species we have been constructing belong to a particular mathematical class.

A species is regular if none of its structures has a nontrivial symmetry under relabeling.

Suppose we take the list:

```text
[a, b, c]
```

And apply a permutation of the labels that exchanges a and c.

```text
[c, b, a]
```

We obtain a different list.

By contrast, if we apply exactly the same relabeling to an unordered set:

```text
{a, b, c}
```

we obtain the same set.

The relabeling was not the identity function, but its action on this structure was indistinguishable from the identity.

That makes it a symmetry of the structure.

**The six permutations of three labels**

*Apply a relabeling and observe which structures change.*

| Relabeling | List | Cycle | Set |
|---|---|---|---|
| abc → abc (identity) | Unchanged | Unchanged | Unchanged |
| abc → acb | Changed | Changed | Unchanged |
| abc → bac | Changed | Changed | Unchanged |
| abc → bca | Changed | Unchanged | Unchanged |
| abc → cab | Changed | Unchanged | Unchanged |
| abc → cba | Changed | Changed | Unchanged |

The key result is that ordinary algebraic constructions from 1, X, addition, product and suitable recursion produce regular species. Conversely, regular species admit a polynomial-series description, allowing infinitely many terms where necessary. <!-- Original chat citation: turn250656search12 -->

Consider the number of permutations that preserve a particular structure:

| Structure on n distinct labels | Number of symmetries |
|---|---:|
| Linear list | 1 |
| Ordered binary tree | 1 |
| Directed cycle | n |
| Unordered set | n! |

The list is completely rigid. Every location can be distinguished by its position in the structure.

The cycle is partially symmetric. You can rotate its labels without altering the directed successor relation.

The set is maximally symmetric. Every permutation preserves it.

### An important consequence for mibz2

This gives us a language for talking about the symmetry breaking performed by a primary index, an anchor, a cut or a distinguished position.

An unpointed directed cycle has rotational symmetry.

Mark one vertex, and that symmetry disappears.

But if you have a collection of cycles and mark a vertex in just one, the symmetries of the other cycles can survive.

This provides a much richer account of your permutation structures than simply saying that a permutation has n elements.

It asks how many distinctions are intrinsic to the object, how many are supplied by its representation, and how those distinctions change under operations.

---

## 7. Species composition: constructing structures from structures

Section 3.3 introduces additional operations that preserve regularity.

Composition is probably the most important of these for understanding the generative aspect of species theory.

\[
F\circ G
\]

means that the constituents of an F-structure are themselves G-structures.

But there is a crucial constraint: the original labels are partitioned into disjoint, nonempty blocks.

Each block receives a G-structure, and those resulting structures become the locations in an F-structure.

*Example: composing the list species with nonempty lists, L ∘ L₊*

```text
         a   b   c   d   e   f
                   ↓
          Partition the labels
        {a,e}   {c}   {b,d,f}
                   ↓
   Order each block, then order the blocks
          [d,b,f] → [e,a] → [c]
```

\[
[[d,b,f],[e,a],[c]]
\]

*A list of nonempty lists, with each original label occurring exactly once.*

The restriction that the inner species have no empty structure is worth understanding.

Otherwise, how many inner empty structures could we insert into an outer list?

```python
[["a"]]
[[], ["a"]]
[[], [], ["a"]]
[["a"], [], [], []]
```

Infinitely many structures could be built with just one label.

That violates the finiteness requirement of species.

Consequently, for unrestricted species composition, we impose:

\[
G[\varnothing]=\varnothing
\]

Yorgey's examples include rose trees and complete binary trees. Composition expands the kinds of nested structures we can describe while preserving precise control of their underlying labels. <!-- Original chat citation: turn401246search13 -->

### Composition as a model of hierarchical segmentation

Let's consider a small but nontrivial application to mibz2.

A traversal of n distinct rows can be partitioned into an ordered sequence of nonempty segments.

Its species is:

\[
L\circ L_+
\]

This describes not merely a word, but a word together with a segmentation.

For any given linear ordering of n labels, there are n−1 internal gaps. Each gap can independently be selected as a segment boundary.

Therefore, the number of segmentations for a fixed nonempty ordering is:

\[
2^{n-1}
\]

**Structural segmentation**

*Toggle any gap in this six-row traversal.*

```text
0 — 4 ✂ 1 — 7 ✂ 2 — 9

[0 4] [1 7] [2 9]

Selected segments: 3
Possible segmentations: 32
```

If we also vary the linear ordering, the total number of labelled structures becomes:

\[
|(L\circ L_+)[n]|=n!\,2^{n-1}
\]

for n≥1.

We can refine the question further. How many segmentations have precisely k nonempty segments?

\[
n!\binom{n-1}{k-1}
\]

This follows because we choose exactly k−1 internal gaps to cut.

Notice what has happened: by writing a structural expression, we obtained a family of objects, a method for constructing them, and quantitative information about them.

This could immediately inform an exhaustive small-case testing framework for segment constructors.

And potentially, by introducing weights for segment properties or boundary costs, it could become a framework for analysing representation choices.

That latter step would require substantially more mathematics, but we can already see how it might arise.

---

## 8. Differentiation: a calculus of structural contexts

We touched on differentiation in our previous discussion. Now that we understand sum, product and composition, we can appreciate much more deeply why differentiation matters.

Recall:

\[
F'[U]=F[U\sqcup\{\star\}]
\]

The additional label represents a distinguished hole.

The reason this is called differentiation is that it obeys the familiar laws of calculus.

| Calculus law | Structural meaning |
|---|---|
| \(1'=0\) | An empty structure has nowhere to put a hole |
| \(X'=1\) | A singleton with its label removed is an empty context |
| \((F+G)'=F'+G'\) | The hole belongs to the selected alternative |
| \((FG)'=F'G+FG'\) | The hole lies in one component or the other |
| \((F\circ G)'=(F'\circ G)G'\) | A nested hole determines an outer context and an inner context |

These are the differentiation laws given in Section 3.3. <!-- Original chat citation: turn116048view0 -->

What is wonderful is that we can explain them without appealing to numerical limits or infinitesimals.

### The product rule

Suppose you have a pair of structures:

```text
(F, G)
```

And you want exactly one hole.

There are only two possibilities:

```text
[F: □] [G: ●]       [F: ●] [G: □]

     F′G                  FG′
```

\[
(FG)'=F'G+FG'
\]

The product rule arises from the logic of locating a hole.

This is a combinatorial explanation of differentiation itself.

### The chain rule

The chain rule is even more interesting.

Suppose we have an outer structure containing several inner structures, and one of those inner structures contains a hole.

```text
[[● ● ●] [● □ ●] [● ● ●]]
                ↓
[[G] [□] [G]]    ×    [● □ ●]
 Outer context        Inner context
```

\[
\boxed{(F\circ G)'=(F'\circ G)\cdot G'}
\]

To describe the location of the hole, you need two kinds of information:

1. Which inner structure the hole belongs to, together with the surrounding outer structure.
2. Where the hole occurs within that inner structure.

That is the chain rule.

For a programmer, this is a remarkable general account of hierarchical navigation.

For mibz2, think about locating a position in an expanded word represented by a grammar. You need the context surrounding the selected grammar occurrence and the context within its expansion.

But remember that a shared grammar node may occur many times in the expanded word. A pointer to that node alone does not necessarily identify the occurrence being differentiated.

This suggests that a rigorous calculus of **occurrences versus shared identities** could be worth developing in species-calculus.

## 9. Deriving a data structure rather than designing one

Let's revisit the list equation:

\[
L=1+XL
\]

Differentiate both sides:

\[
L'=0+X'L+XL'
\]

Since X′ = 1:

\[
L'=L+XL'
\]

Rearrange, working formally:

\[
(1-X)L'=L
\]

And recall that \(L=(1-X)^{-1}\).

Therefore:

\[
\boxed{L'=L^2}
\]

Strictly speaking, the subtraction and inversion in this derivation are justified in the algebra of virtual species. There is also a direct combinatorial proof that requires neither.

A one-hole list consists of the list before the hole and the list after it.

```rust
struct ListContext<T> {
    before: Vec<T>,
    after: Vec<T>,
}
```

This is the data structure that the equation has revealed.

Now we can go further. What happens if we differentiate twice?

\[
L''=(L^2)'=2L'L
\]

Substitute our existing result:

\[
L''=2L^3
\]

And again:

\[
L'''=6L^4
\]

In general:

\[
\boxed{L^{(k)}=k!\,L^{k+1}}
\]

Why the factorial?

Because the holes introduced by successive differentiations have distinct identities. They can occur in any relative order.

*Two distinguishable holes give two possible arrangements of the holes and three intervening lists.*

```text
[L₀] ① [L₁] ② [L₂]
[L₀] ② [L₁] ① [L₂]
```

\[
L''=2L^3
\]

For a compression algorithm, we may instead want multiple cuts that are ordered by their positions in a word.

By retaining just one relative order of the distinguished holes, we obtain the corresponding \(L^{k+1}\) construction.

Actual gap cuts, as opposed to distinguished element positions, need their own convention about whether adjacent or empty segments are permitted.

This is a good example of how species theory forces you to make precise distinctions that could otherwise remain implicit in an implementation.

---

## 10. Bringing the calculus into the path-DAG research

I've revisited your actual [December 2 step-split path-DAG investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-step-split-path-dag.md).

It reports an exact original-step splitting construction that shares existing subpaths in O(height) arena operations. A path representing \(3\cdot2^{60}\) steps was split in just 62 node visits, whereas skew paths can require linear visits. The investigation explicitly avoids claiming universal compactness or a production decoder improvement.

This is a very good place to put the preceding mathematics to work.

Consider a conceptual grammar of nonempty paths:

\[
T=X+T\cdot T
\]

For now, X represents a distinct step occurrence, and the product represents a binary concatenation.

In Rust, a simplified representation might be:

```rust
enum Path {
    Step(StepId),
    Join {
        left: NodeId,
        right: NodeId,
        length: u64,
    },
}
```

The mathematical species describes the unfolded expression tree; the Rust arena can represent that tree with sharing.

Differentiate the equation:

\[
T'=1+T'T+TT'
\]

This tells us that a one-hole path context consists of exactly one of three possibilities:

```rust
enum PathContext {
    Hole,

    HoleInLeft {
        context: Box<PathContext>,
        right: NodeId,
    },

    HoleInRight {
        left: NodeId,
        context: Box<PathContext>,
    },
}
```

We have mathematically derived a context type for navigating and reconstructing an expression tree around a distinguished step occurrence.

```text
                  Join
                 /    ╲
              Join    Join
              /  \    ╱  \
             a    b  ★    d
          Retained       Retained
          subtree        sibling

Only the route to the hole needs to be exposed.
```

*The differentiated tree retains the siblings along the path to the distinguished occurrence. Those siblings can remain compressed.*

The context is essentially a sequence of ancestor decisions together with their complementary subtrees.

This gives a structural explanation for why local operations can scale with the height of the grammar rather than the length of its expansion.

However, the species derivative by itself does not locate the hole. For that, you require the length annotations that allow an original-step index to be routed through the tree.

Nor does it automatically retain the intermediate row geometry. Those annotations and identities belong to the additional mathematical structure of the path.

### Where I think the opportunity lies

Rather than simply rediscovering the existing split algorithm, species-calculus could investigate a general theorem:

Given a recursively composed structure with shared subexpressions and compositional annotations, under what conditions can operations on its differentiated contexts be realised without unfolding the original structure?

There are three distinct ingredients:

| Mathematical ingredient | Computational role |
|---|---|
| Species derivative | Describes the information surrounding an occurrence |
| Compositional measures | Allow the occurrence to be located |
| Shared representation | Allows unaffected parts to remain compressed |

This could explain an entire family of compressed navigation algorithms rather than a single path-DAG operation.

---

## 11. Interpreting one structure in different algebras

There is another particularly interesting connection to your [RLE1–CRC transfer-summary investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-rle1-crc-transfer-summary.md).

That investigation establishes an associative composition of state-dependent transfers that incorporates emitted length and CRC, including correction for arbitrary incoming repeated bytes.

This can be understood through the distinction between a structural specification and its interpretation.

Take a binary concatenation tree again.

```text
           Join
          /    \
       Join     c
       /  \
      a    b
```

We can interpret this same tree in different mathematical environments.

| Interpretation | Meaning of a leaf | Meaning of a join |
|---|---|---|
| Length | 1 | Addition |
| Word | Byte | Concatenation |
| Symbol counts | Unit count vector | Vector addition |
| State transformer | Primitive transition | Sequential composition |
| RLE1–CRC summary | Boundary transfer | Summary composition |

This is essentially the programming concept of a fold, expressed algebraically.

```python
def fold(tree, leaf, join):
    tag, *args = tree

    if tag == "leaf":
        return leaf(args[0])

    left, right = args

    return join(
        fold(left, leaf, join),
        fold(right, leaf, join),
    )
```

But what happens if we differentiate that tree before interpreting it?

We get an expression with a distinguished variable position.

Instead of interpreting the whole structure as a value in a monoid M, we can interpret its context as a function:

\[
K:M\longrightarrow M
\]

If our binary operation is associative, this context takes the general form:

\[
K(x)=uxv
\]

And contexts compose according to:

\[
(u,v)*(a,b)=(ua,bv)
\]

We have now recovered the construction from your *Condensation through displacement* journal entry, but from the perspective of differentiated recursive structures.

```mermaid
flowchart TD
    A["Recursive structural specification<br/>T = X + T²"] -->|Differentiate| B["One-hole tree contexts<br/>T′ = 1 + T′T + TT′"]
    B -->|Interpret concatenation in a monoid M| C["Context action<br/>K(u,v)(x) = uxv"]
    C -->|Compose contexts| D["Context monoid<br/>M × Mᵒᵖ"]
```

This is the kind of mathematical circulation your research infrastructure is intended to facilitate.

One researcher could study structural differentiation, another could develop efficient state-transfer monoids, and a third could discover that the two constructions compose.

For example, a hypothetical compressed grammar might cache the RLE1–CRC summaries of unaffected subtrees. Replacing a selected occurrence would then allow the resulting summary to be reconstructed using its context rather than rescanning the entire expanded word.

Whether this is economical in a real decoder depends on summary sizes, update frequency, construction costs and sharing semantics. But the mathematical construction itself is clear.

---

## 12. Cardinality restriction

The last operation introduced in Section 3 is deceptively simple.

Given a species F, restrict it to structures of a particular size n:

\[
F_n[U]=
\begin{cases}
F[U]& |U|=n\\
\varnothing&\text{otherwise}
\end{cases}
\]

More generally, we can restrict the species by a predicate on its size.

For example:

\[
L_{\mathrm{even}}=1+X^2+X^4+\cdots
\]

This species describes even-length lists.

We could express it recursively:

\[
L_{\mathrm{even}}=1+X^2L_{\mathrm{even}}
\]

Or introduce two interacting species:

\[
\begin{aligned}
L_{\mathrm{even}}&=1+XL_{\mathrm{odd}}\\
L_{\mathrm{odd}}&=XL_{\mathrm{even}}
\end{aligned}
\]

This is beginning to look like a finite-state machine.

```mermaid
stateDiagram-v2
    [*] --> Even
    Even --> Odd: X
    Odd --> Even: X
    Even --> [*]
```

*Each additional element changes the parity of the list length.*

This exposes a further bridge between structural algebra, language theory and finite-state computation.

In mibz2, your RLE1 boundary states are considerably richer than parity states. Nevertheless, the general idea of mutually recursive structural specifications indexed by states is relevant.

If a representation is defined by which state transitions it admits, can its construction be obtained from a system of structural equations?

That is a question sitting at the intersection of species theory, formal languages and the algebra of automata.

We will encounter more of this territory when we reach generating functions and weighted species.

---

## 13. Section 4 — Unlabelled structures

We've now reached Section 4 of the actual paper, which is titled *Unlabeled structures*. My opening reading outline incorrectly called it *Virtual species*; virtual species are treated later among the extensions.

This section is relatively short but conceptually essential, especially for your algebra of forgetting.

Consider three labelled lists:

```text
[a, b, c]
[b, c, a]
[c, a, b]
```

They are different labelled structures.

However, there exists a bijective relabeling transforming any one into any other.

Consequently, they all have the same unlabelled shape:

```text
[•, •, •]
```

Yorgey defines unlabelled structures through equivalence under relabeling. <!-- Original chat citation: turn116048view0 -->

We can express this using the action of the symmetric group:

\[
\widetilde F[n]=F[n]/S_n
\]

This is the set of orbits under the relabeling action.

Be careful about two different questions:

**Symmetry:** Which relabelings leave a particular labelled structure unchanged?

**Shape equivalence:** Which relabelings transform one labelled structure into another?

The former concerns stabilizers. The latter concerns orbits.

Together, these are the beginnings of a powerful mathematical language for classification.

### Counting shapes

For a regular species, every unlabelled structure of size n has exactly n! distinct labellings.

Thus:

\[
|\widetilde F[n]|=\frac{|F[n]|}{n!}
\]

For non-regular species, this is no longer true, because some relabelings preserve the structure.

More generally, the orbit-stabilizer theorem tells us:

\[
|\operatorname{Orb}(f)|
=
\frac{n!}{|\operatorname{Aut}(f)|}
\]

This is why the symmetries of a structure matter when counting, classifying or generating it.

Consider a directed cycle on four distinct labels.

There are:

\[
4!=24
\]

linear arrangements, but every directed cycle can be represented by four rotations of a linear arrangement.

Hence:

\[
\frac{24}{4}=6
\]

labelled directed cycles.

And all six have the same unlabelled cyclic shape.

### The connection to permutation compression

Let's consider all permutations of four rows.

There are 24 labelled permutations.

But there are only five unlabelled cycle types.

| Cycle type | Labelled permutations |
|---|---:|
| 4 | 6 |
| 3 + 1 | 8 |
| 2 + 2 | 3 |
| 2 + 1 + 1 | 6 |
| 1 + 1 + 1 + 1 | 1 |

*5 unlabelled cycle types; 24 labelled permutations.*

Cycle type is a complete invariant for permutations up to conjugation.

That is, two permutations have the same cycle type precisely when there exists a relabeling that transforms one into the other.

But consider how much information has disappeared when we retain only the cycle type.

We can still answer questions such as:

- How many cycles exist?
- What is the length of the longest cycle?
- What is the order or parity of the permutation?

We cannot determine the successor of a specific original row.

And if those rows carry bytes, cycle lengths alone do not determine the words encountered along the cycles.

This is precisely the distinction your algebra of forgetting seeks to formalise.

### Not every useful quotient is a shape quotient

I would particularly emphasise this point for your research.

Species theory provides a canonical equivalence relation based on relabeling. But mibz2 often needs equivalence relations based on computational observations instead.

For example, two different decorated permutations might emit the same word from a distinguished row.

They could be equivalent for emission but inequivalent for exact splitting.

The natural question becomes whether we can develop observation-dependent quotients that are compatible with the structural operations of species theory.

That would go beyond applying the existing calculus. It would be a genuine mathematical research direction.

---

# What we have learned from this part of the paper

We've progressed from the definition of a species to an algebra with which we can actually do mathematics.

| Construction | What it enables |
|---|---|
| Primitive species | Elementary structural building blocks |
| Sum | Alternative constructions |
| Product | Disjoint allocation of constituents |
| Fixed points | Recursive structural specifications |
| Isomorphisms | Reversible structural transformations |
| Composition | Hierarchical constructions |
| Differentiation | Local contexts and structural navigation |
| Restriction | Families satisfying size constraints |
| Symmetries | Understanding indistinguishable arrangements |
| Unlabelled structures | Classification by intrinsic shape |

But I think the most important thing to take away is not any individual operation.

It is that **algebraic equations involving species can serve as generators of computational ideas**.

For example, we began with a familiar recursive type:

\[
T=X+T^2
\]

Then differentiated it:

\[
T'=1+T'T+TT'
\]

And obtained a type describing a navigable context. We interpreted that context in a monoid and recovered an algebra of composable operations.

That progression is worth dwelling upon.

It is a concrete instance of the ambition behind your research programme: moving from mathematical structure to computational capability through derivation, rather than through ad hoc invention.

## Where I would direct species-calculus after this reading

The most interesting research question emerging from this instalment, in my view, is the relationship between **structural differentiation, shared representations and observation-preserving quotients**.

Ordinary differentiation exposes a context within a mathematical structure.

Compressed computation introduces two further questions:

- Can that context be recovered efficiently from a representation that shares substructures?
- Does the information retained by the representation suffice to interpret the recovered context in the desired algebra?

Your step-split obstruction is already an example where information retained for one interpretation is insufficient for another.

A general mathematical treatment could potentially explain why some compressed representations admit efficient local operations and others do not.

That would be more valuable than merely adding a collection of species-inspired algorithms to mibz2.

---

## Next instalment — Beyond regular species

In Part III, we'll move into Section 5 of the paper.

This is where the subject begins to escape the expressive power of ordinary algebraic data types. We'll encounter unordered collections, cycles, more sophisticated product operations and the treatment of symmetry as a first-class mathematical feature.

It should be particularly pertinent to the BWT side of mibz2, because cycles and permutations are intrinsically non-regular structures.

Ultimately, I want us to reach the point where an expression such as

\[
\mathcal P=\mathcal E\circ\mathcal C
\]

is not something you merely recognise as the equation for permutations, but something you instinctively want to manipulate, differentiate, enrich, restrict and interpret.

That is when species theory starts to become a working mathematical language.

*Source note:* I recovered the indexed full text of Yorgey's paper and checked its section organization, although the PDF page-rendering endpoint remains inaccessible. I also consulted the actual mibz2 research records linked above. The Rust and Python examples, extended derivations and proposed research connections are my exposition, rather than claims that the paper itself makes about mibz2.

<!-- Original paper: https://repository.upenn.edu/server/api/core/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/content -->
