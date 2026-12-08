# Species, Part IV — Counting, symmetry and the extended calculus of structures

## User prompt

Now take me onto the next part of the paper (not a small bit, I want to go through the paper in maybe three or four sections, not too narrow, I want to make a big chunk of the exposition and understand it and go over how we can relate it to mibz2 project)

## Assistant response

# Part IV — Counting, symmetry and the extended calculus of structures

*Reading Yorgey: Section 7, Generating functions and counting, and Section 8, Extensions and applications.*

We have reached the final instalment of our guided reading of Brent Yorgey's *Species and Functors and Types, Oh My!*

I think this final part is where the wider intellectual significance of species theory becomes particularly apparent.

In the previous three instalments, we learned to conceive mathematical structures independently of their storage representations, to manipulate entire families of structures algebraically, and to combine multiple structures inhabiting a common domain.

Now we will learn how to interpret those structural descriptions in other mathematical environments.

In particular, we will explore how to move between:

```mermaid
flowchart TD
    A["Structural specification<br/>What mathematical objects exist?"]
    A --> B["Enumeration<br/>How many objects exist?"]
    A --> C["Symmetry<br/>Which distinctions are intrinsic?"]
    A --> D["Weights<br/>What properties do objects possess?"]
    A --> E["Inversion<br/>Can we reverse a structural construction?"]
```

Yorgey's Section 7 develops exponential generating functions, while Section 8 introduces weighted, multisort, virtual and molecular species, concluding with applications to testing and programming-language design. Ordinary generating functions and cycle index series are mentioned but not developed in detail. I will expand on those concepts because they are particularly relevant to mibz2. <!-- Original chat citations: turn521583search10, turn521583search12, turn905174search3 -->

There is a theme I want to carry throughout this discussion.

**A generating function is itself a representation of a mathematical structure, and different generating functions forget different things.**

This means that the final part of the paper is intimately connected with your *algebra of forgetting*.

---

# 1. Generating functions as mathematical representations

Suppose we have a function that returns the number of structures of a particular size.

```python
def count(n: int) -> int:
    ...
```

We might call it for successive values of n and obtain:

```python
[1, 1, 2, 6, 24, 120, 720, ...]
```

You recognise this sequence as the factorials.

It counts linear orderings of n distinct labels.

But it also counts permutations of n distinct labels.

Those are different species, yet the sequence of counts is identical.

A generating function takes such an infinite sequence and packages it into a formal algebraic object.

For example, given coefficients:

```python
[1, 2, 3, 4, 5, ...]
```

we can construct the formal power series:

\[
1+2x+3x^2+4x^3+5x^4+\cdots
\]

There is a particularly elegant way of expressing this series:

\[
\frac{1}{(1-x)^2}
\]

These are two descriptions of the same formal mathematical object.

One is an infinite sequence of coefficients. The other is a finite expression that generates them.

For a programmer interested in compression, this should already feel familiar.

There is a resemblance to a straight-line grammar representing a much longer expanded word. We replace an explicit sequence with a construction that determines it.

The analogy is not exact, but the underlying distinction between an extensional object and an intensional description is similar.

### What makes it *formal*?

We do not need to assign a numerical value to x.

We can treat x as a symbolic marker of size.

For example:

\[
3+7x+12x^2
\]

can simply mean:

- Three structures of size zero.
- Seven structures of size one.
- Twelve structures of size two.

Addition and multiplication of series become operations on those collections of coefficients.

We need not concern ourselves with numerical convergence when performing valid formal power series operations.

This is what makes generating functions such powerful instruments for exact combinatorial computation.

---

# 2. Exponential generating functions

Yorgey associates each species F with an exponential generating function (EGF):

\[
F(x)=\sum_{n\geq0}f_n\frac{x^n}{n!}
\]

where:

\[
f_n=|F[n]|
\]

The factorial in the denominator is the crucial feature.

Why do we divide by n!?

Because we are counting structures on distinct labels, and distributing those labels between constituent structures introduces binomial and multinomial coefficients.

The normalization makes the algebra of power series correspond remarkably closely to the algebra of species.

Here are the fundamental examples from Section 7.

| Species | Number of labelled structures | Exponential generating function |
|---|---:|---|
| 0 | Always 0 | 0 |
| 1 | 1 at size zero | 1 |
| X | 1 at size one | x |
| L — Lists | n! | \(1/(1-x)\) |
| E — Sets | 1 | \(e^x\) |
| C — Cycles | (n−1)!, for n≥1 | \(-\log(1-x)\) |

For the list species:

\[
L(x)=\sum_{n\geq0}n!\frac{x^n}{n!}
\]

The factorials cancel:

\[
L(x)=1+x+x^2+x^3+\cdots
\]

Hence:

\[
\boxed{L(x)=\frac1{1-x}}
\]

For sets:

\[
E(x)=\sum_{n\geq0}\frac{x^n}{n!}
=e^x
\]

For cycles:

\[
C(x)=\sum_{n\geq1}(n-1)!\frac{x^n}{n!}
\]

Simplifying:

\[
C(x)=x+\frac{x^2}{2}+\frac{x^3}{3}+\cdots
\]

Therefore:

\[
\boxed{C(x)=-\log(1-x)}
\]

The exponential, reciprocal and logarithm now have combinatorial interpretations.

They are no longer merely operations from numerical mathematics.

They express families of possible structures.

# 3. Why the factorial normalization matters

Let's return to the partitional product of species:

\[
H=F\cdot G
\]

Suppose we have n labels to distribute between F and G.

If F receives k labels, there are three independent choices:

1. Choose which k labels belong to F.
2. Construct an F-structure on those labels.
3. Construct a G-structure on the remaining labels.

Therefore:

\[
h_n=
\sum_{k=0}^{n}
\binom nk f_k g_{n-k}
\]

This is a binomial convolution.

In Python:

```python
from math import comb

def species_product(f, g, n):
    return sum(
        comb(n, k) * f(k) * g(n - k)
        for k in range(n + 1)
    )
```

But now consider multiplying the corresponding exponential generating functions:

\[
F(x)G(x)
=
\left(\sum_{k\geq0}f_k\frac{x^k}{k!}\right)
\left(\sum_{j\geq0}g_j\frac{x^j}{j!}\right)
\]

The coefficient of \(x^n\) is:

\[
\sum_{k=0}^n
\frac{f_k g_{n-k}}{k!(n-k)!}
\]

Multiply by n! to recover the labelled count:

\[
n![x^n]F(x)G(x)
=
\sum_{k=0}^n
\binom nk f_k g_{n-k}
\]

That is precisely the species product.

Consequently:

\[
\boxed{(F\cdot G)(x)=F(x)G(x)}
\]

This is the central mathematical trick.

By changing the representation of the counting sequence, we have turned a complicated combinatorial operation into ordinary multiplication.

### An example: subsets

In Part III, we established that the species of subsets is:

\[
\wp=E\cdot E
\]

The two sets describe the selected elements and their complement.

Its generating function is therefore:

\[
\wp(x)=e^xe^x=e^{2x}
\]

Expand:

\[
e^{2x}=
\sum_{n\geq0}2^n\frac{x^n}{n!}
\]

Immediately:

\[
|\wp[n]|=2^n
\]

We recovered the number of subsets by multiplying two generating functions.

The important thing is not that we found a particularly difficult counting result. It is that we have a **general algebraic mechanism** that produces such results.

---

## 4. The correspondence between structural and numerical algebra

We can now establish the principal correspondence underlying Section 7.

| Species operation | Operation on exponential generating functions |
|---|---|
| Sum F + G | Addition |
| Partitional product F · G | Multiplication |
| Substitution F ∘ G | Function composition |
| Derivative F′ | Formal differentiation |
| Pointing X · F′ | Multiplication by x after differentiation |

The mathematical term for such a correspondence is a homomorphism: an interpretation that preserves specified operations.

For example:

\[
(F\circ G)(x)=F(G(x))
\]

assuming the usual admissibility conditions for species substitution.

And:

\[
(F')(x)=\frac{d}{dx}F(x)
\]

Why does differentiation work?

Recall that:

\[
F'[n]=F[n+1]
\]

in the sense that the latter has one additional distinguished label.

Therefore:

\[
(F')(x)=
\sum_{n\geq0} f_{n+1}\frac{x^n}{n!}
\]

But this is precisely the formal derivative of:

\[
\sum_{n\geq0} f_n\frac{x^n}{n!}
\]

What we previously understood as the extraction of a one-hole context is now interpreted as differentiation of a power series.

### Returning to the two products

There is also a correspondence for the Cartesian product.

If:

\[
H=F\times G
\]

then:

\[
h_n=f_ng_n
\]

This is pointwise multiplication of labelled counts, not ordinary multiplication of their EGFs.

Functor composition, meanwhile, satisfies:

\[
|(F\square G)[n]|=f_{g_n}
\]

where \(g_n=|G[n]|\).

Each operation has its own numerical interpretation.

The programmer's lesson is that the choice of representation determines which operations become simple.

This is an idea that runs through virtually all of your mibz2 research.

---

# 5. Counting permutations without enumerating them

In Part III, we established:

\[
\mathcal P=E\circ C
\]

A permutation is an unordered collection of directed cycles.

Using the generating function correspondence:

\[
\mathcal P(x)=E(C(x))
\]

Substitute the primitive generating functions:

\[
\mathcal P(x)
=
\exp(-\log(1-x))
\]

Simplify:

\[
\boxed{\mathcal P(x)=\frac1{1-x}}
\]

We recover:

\[
|\mathcal P[n]|=n!
\]

This is a satisfying mathematical derivation of a familiar fact.

But consider the more important consequence.

We have:

\[
L(x)=\mathcal P(x)
\]

Yet:

\[
L\not\cong\mathcal P
\]

The list species and permutation species have identical exponential generating functions but are not isomorphic.

| Linear orders of three labels | Permutations of three labels |
|---|---|
| [a b c] | (a)(b)(c) |
| [a c b] | (a b)(c) |
| [b a c] | (a c)(b) |
| [b c a] | (b c)(a) |
| [c a b] | (a b c) |
| [c b a] | (a c b) |
| 6 labelled list structures | 6 labelled permutation structures |
| One unlabelled shape | Three unlabelled shapes |

Both sides contain six objects. Therefore, we can certainly construct a bijection between those two finite sets.

But we cannot construct one that commutes with arbitrary relabeling.

Why?

Because the identity permutation is preserved by every relabeling, whereas no linear ordering of three distinct labels has that property.

An isomorphism of species must preserve this difference.

This is a particularly clear mathematical example of your algebra of forgetting.

The EGF has forgotten the action of relabeling. It retains cardinality, but not the internal symmetry of the family.

Two structural descriptions can therefore be quantitatively indistinguishable and nevertheless be fundamentally different mathematical objects.

---

# 6. A worked application: counting anchored cycles

Now let's take the mathematical construction we developed in Part III and interpret it as a generating function.

Recall:

\[
C\times\wp_+\cong C\circ L_+
\]

This is the species of cycles containing a nonempty subset of distinguished anchor locations.

The corresponding segmented cycle consists of a cycle of nonempty lists.

The nonempty list species has EGF:

\[
L_+(x)=\frac{x}{1-x}
\]

Therefore:

\[
(C\circ L_+)(x)
=
-\log\left(1-\frac{x}{1-x}\right)
\]

Simplify:

\[
=
-\log\left(\frac{1-2x}{1-x}\right)
\]

Hence:

\[
\boxed{
(C\circ L_+)(x)
=
\log(1-x)-\log(1-2x)
}
\]

Expanding the logarithms:

\[
=
\sum_{n\geq1}\frac{2^n-1}{n}x^n
\]

Recover the labelled counts:

\[
\boxed{
|(C\circ L_+)[n]|
=
(n-1)!(2^n-1)
}
\]

This is exactly the formula we derived directly in Part III.

Yorgey actually uses this very structural expression as an example of the counting capabilities of his Haskell library. <!-- Original chat citation: turn521583search12 -->

That gives us two independent routes to the same result.

**Cycles with selected anchors**

\[
C\times\wp_+\cong C\circ L_+
\]

| Direct counting | Generating function |
|---|---|
| \((n-1)!(2^n-1)\) | \(\log\frac{1-x}{1-2x}\) |

*Both produce the same sequence*

**0, 1, 3, 14, 90, 744, 7560, …**

Think about this in the context of systematic testing.

You can have one interpreter that constructs all possible anchored cycles, another that counts them, and another that constructs the corresponding first-return representations.

The independently obtained counts become useful verification conditions.

Agreement does not by itself prove that the enumerator is correct, but discrepancies immediately establish that something is wrong.

This is one example of how structural mathematics can generate its own computational consistency checks.

---

## 7. Solving structural equations with Newton iteration

Yorgey also mentions something that deserves particular attention given the mathematical research programme in your journal: computing generating functions of recursively defined species using a combinatorial analogue of Newton's method.

You are probably familiar with numerical Newton iteration:

\[
y_{k+1}
=
y_k-\frac{f(y_k)}{f'(y_k)}
\]

Normally, the object being approximated is a real number.

But we can also use Newton iteration to approximate a formal power series.

Consider the species of binary parenthesizations:

\[
T=X+T^2
\]

Its EGF satisfies:

\[
T(x)=x+T(x)^2
\]

Rearrange:

\[
T-x-T^2=0
\]

Then formal Newton iteration gives:

\[
\boxed{
T_{\mathrm{new}}
=
T+\frac{x+T^2-T}{1-2T}
}
\]

Starting with \(T_0=0\), the first iteration gives:

\[
T_1=x
\]

The next gives:

\[
T_2=x+\frac{x^2}{1-2x}
\]

Expand:

\[
T_2=x+x^2+2x^3+4x^4+\cdots
\]

The exact solution begins:

\[
T=x+x^2+2x^3+5x^4+14x^5+\cdots
\]

Under the appropriate formal conditions, Newton iteration approximately doubles the precision at each step, measured by the number of correct initial coefficients.

This means we are solving a recursive equation whose solution describes an infinite family of mathematical structures.

There are substantially deeper combinatorial Newton constructions that operate on structural specifications themselves, rather than merely numerical coefficients. Yorgey briefly refers to this direction; it is developed much more extensively in the literature on implicit species equations.

For species-calculus, the important question is whether an abstract structural equation can produce general-purpose construction algorithms.

For mibz2, this might eventually be relevant to recursively specified grammar families or systems of admissible transitions.

However, fast convergence of a generating series does not imply that actual path grammars can be constructed at the same cost. Those are distinct algorithmic questions.

# 8. Ordinary generating functions — counting shapes rather than labellings

We have now reached the point where Yorgey introduces two additional interpretations of species: ordinary generating functions and cycle index series.

The paper mentions them relatively briefly, so I want to develop their meaning rather more extensively.

Recall that an unlabelled structure is an equivalence class of labelled structures under relabeling.

The ordinary generating function (OGF) associated with a species is:

\[
\widetilde F(x)=
\sum_{n\geq0}\widetilde f_n x^n
\]

where \(\widetilde f_n\) is the number of unlabelled F-structures of size n.

Notice that there is no factorial normalization.

For the list species, there is only one unlabelled linear ordering of every size.

Consequently:

\[
\widetilde L(x)=\frac1{1-x}
\]

But what about permutations?

An unlabelled permutation is determined by its cycle type.

For example, a permutation of four locations can have the following five cycle types:

| Cycle type | Labelled permutations |
|---|---:|
| 4 | 6 |
| 3 + 1 | 8 |
| 2 + 2 | 3 |
| 2 + 1 + 1 | 6 |
| 1 + 1 + 1 + 1 | 1 |

**5 unlabelled shapes; 24 labelled objects.**

These are precisely the integer partitions of four.

Consequently, the ordinary generating function of permutations is the generating function of integer partitions:

\[
\boxed{
\widetilde{\mathcal P}(x)
=
\prod_{k\geq1}\frac1{1-x^k}
}
\]

Why does this infinite product arise?

For each possible cycle length k, we can choose to have zero cycles of that length, one cycle, two cycles, and so on.

That choice contributes:

\[
1+x^k+x^{2k}+\cdots
=
\frac1{1-x^k}
\]

Multiplying these independent choices describes every possible multiset of cycle lengths.

Compare the two species:

| Size n | Labelled lists | Labelled permutations | List shapes | Permutation shapes |
|---:|---:|---:|---:|---:|
| 0 | 1 | 1 | 1 | 1 |
| 1 | 1 | 1 | 1 | 1 |
| 2 | 2 | 2 | 1 | 2 |
| 3 | 6 | 6 | 1 | 3 |
| 4 | 24 | 24 | 1 | 5 |
| 5 | 120 | 120 | 1 | 7 |
| 6 | 720 | 720 | 1 | 11 |
| 7 | 5,040 | 5,040 | 1 | 15 |
| 8 | 40,320 | 40,320 | 1 | 22 |

The ordinary generating function distinguishes two species that the exponential generating function could not distinguish.

But we have not yet reached the richest enumerative representation.

---

# 9. Cycle index series — making symmetry calculable

This is perhaps the most mathematically important new object in the entire instalment.

Yorgey identifies the cycle index as a common generalization of ordinary and exponential generating functions. For a fuller treatment, a useful supplementary exposition is Hardt, McNeely, Phan and Troyka's [Combinatorial species and graph enumeration](https://arxiv.org/abs/1312.0542). <!-- Original chat citation: turn686236academia37 -->

To understand the cycle index, we need to stop merely counting structures.

We need to count **structures that survive particular transformations**.

Suppose our label set is:

\[
U=\{a,b,c\}
\]

There are six bijections from U to itself.

These fall into three kinds according to their cycle structure.

| Relabeling type | Example | Number of such relabelings |
|---|---|---:|
| Identity | (a)(b)(c) | 1 |
| Transposition | (a b)(c) | 3 |
| Three-cycle | (a b c) | 2 |

Now ask which structures are preserved by each kind of relabeling.

For example, consider the unordered set containing a, b and c.

Every relabeling preserves it.

But consider the directed cycle:

\[
a\to b\to c\to a
\]

Rotating the labels preserves that structure. Exchanging only two labels does not.

And consider the list:

\[
[a,b,c]
\]

Only the identity relabeling preserves it.

These differences can be recorded numerically.

**Fixed structures under relabeling**

*All structures are built from the same three distinct labels.*

| Relabeling | Lists | Cycles | Sets |
|---|---:|---:|---:|
| Identity | 6 | 2 | 1 |
| Swap two labels | 0 | 0 | 1 |
| Rotate three labels | 0 | 2 | 1 |

*The numbers count structures left unchanged by a representative relabeling of each type.*

This table tells us considerably more than the ordinary or exponential generating function alone.

The cycle index packages this kind of information for every possible support size.

## The formal definition

For a permutation σ of n labels, let \(c_i(\sigma)\) denote the number of cycles of length i in σ.

For example:

\[
\sigma=(1\ 2)(3\ 4\ 5)(6)
\]

has:

\[
c_1=1,\quad c_2=1,\quad c_3=1
\]

We encode this cycle type by the monomial:

\[
p_1p_2p_3
\]

The cycle index series of a species F is:

\[
\boxed{
Z_F=
\sum_{n\geq0}
\frac1{n!}
\sum_{\sigma\in S_n}
|\operatorname{Fix}_F(\sigma)|
\prod_{i\geq1}p_i^{c_i(\sigma)}
}
\]

Here:

\[
\operatorname{Fix}_F(\sigma)
=
\{s\in F[n]:F[\sigma](s)=s\}
\]

It is the collection of structures that remain unchanged under relabeling by σ.

The variables \(p_1,p_2,\ldots\) record the cycle lengths of the **relabeling permutation**, not necessarily the cycles of the structure being relabeled.

That distinction is very important.

We are studying transformations acting upon structures, not merely the structures themselves.

### A concrete example: sets of size three

There is precisely one unordered set on three supplied labels.

It is preserved by every possible relabeling.

Therefore:

\[
\boxed{
Z_{E_3}
=
\frac{p_1^3+3p_1p_2+2p_3}{6}
}
\]

For directed cycles on three labels:

\[
Z_{C_3}
=
\frac{2p_1^3+4p_3}{6}
\]

For linear orders:

\[
Z_{X^3}=p_1^3
\]

These three expressions describe different symmetry profiles.

## 10. Recovering both generating functions from the cycle index

Here is where the construction becomes especially elegant.

Suppose we take the cycle index and substitute:

\[
p_1=x,\quad p_2=p_3=\cdots=0
\]

Only identity relabelings survive, because every nonidentity permutation contains at least one cycle of length greater than one.

The result is the exponential generating function:

\[
\boxed{
F(x)=Z_F(x,0,0,\ldots)
}
\]

But suppose instead we substitute:

\[
p_i=x^i
\]

Every permutation of n labels contributes a monomial of total weight \(x^n\).

Then Burnside's lemma tells us that averaging the number of fixed structures over all relabelings gives the number of equivalence classes under relabeling.

Consequently:

\[
\boxed{
\widetilde F(x)=Z_F(x,x^2,x^3,\ldots)
}
\]

**Cycle index series**

\[
Z_F(p_1,p_2,p_3,\ldots)
\]

*Fixed-structure counts classified by relabeling cycle type*

| EGF | OGF |
|---|---|
| \(Z_F(x,0,0,\ldots)\) | \(Z_F(x,x^2,x^3,\ldots)\) |
| Counts labelled structures | Counts unlabelled shapes |

The cycle index is thus a richer intermediate representation from which two simpler observations can be recovered.

Think about this in terms of your algebra of forgetting.

The cycle index supports both labelled and unlabelled enumeration.

The EGF does not generally support the latter.

You could deliberately retain the cycle index instead of the EGF when you anticipate needing symmetry-sensitive computations later.

There is a general lesson here about the design of sufficient mathematical summaries.

---

## 11. The cycle index of permutations

Let's derive something particularly relevant to mibz2.

The relabeling action on permutations is conjugation:

\[
\pi\longmapsto\sigma\pi\sigma^{-1}
\]

A permutation π is fixed under relabeling by σ precisely when:

\[
\sigma\pi\sigma^{-1}=\pi
\]

Equivalently:

\[
\sigma\pi=\pi\sigma
\]

So the permutations fixed by σ are precisely those commuting with σ.

They form a mathematical object known as its **centralizer**.

Suppose σ has \(m_i\) cycles of length i.

Its centralizer has cardinality:

\[
z_\lambda=
\prod_{i\geq1}i^{m_i}m_i!
\]

There is a straightforward structural explanation.

Every cycle of length i can be rotated in i ways, and cycles of equal length may be exchanged with one another.

For example, consider:

\[
\sigma=(a\ b\ c)(d\ e\ f)
\]

There are:

- Three rotations of the first cycle.
- Three rotations of the second cycle.
- Two ways to exchange the cycles.

Therefore:

\[
|\operatorname{Aut}(\sigma)|
=
3^2\cdot2!=18
\]

Now recall that the number of permutations of cycle type λ is:

\[
\frac{n!}{z_\lambda}
\]

Insert these quantities into the cycle index definition.

The number of relabelings of a given cycle type is \(n!/z_\lambda\), and the number of permutations fixed by each is \(z_\lambda\).

The factors cancel:

\[
Z_{\mathcal P}
=
\sum_{\lambda}
p_\lambda
\]

where the sum runs over all integer partitions, including the empty partition.

We can rewrite this as:

\[
\boxed{
Z_{\mathcal P}
=
\prod_{i\geq1}\frac1{1-p_i}
}
\]

Now look at what happens under the two substitutions.

For labelled structures:

\[
Z_{\mathcal P}(x,0,0,\ldots)
=
\frac1{1-x}
\]

For unlabelled structures:

\[
Z_{\mathcal P}(x,x^2,x^3,\ldots)
=
\prod_{i\geq1}\frac1{1-x^i}
\]

We have recovered both generating functions from a single symmetry-sensitive construction.

### Why this could matter computationally

Imagine a test generator for permutation algorithms.

Instead of sampling arbitrary permutations without distinguishing their internal geometry, we might construct them according to their cycle types, their centralizers or their decorated symmetries.

There may be algorithms whose difficult cases correspond to very particular symmetry profiles.

For example, permutations containing many identical orbit types may admit forms of repeated structure that arbitrary permutations almost never exhibit.

The cycle index gives us an algebraic instrument for studying such distinctions systematically.

It does not, by itself, provide a compressed permutation algorithm. Its value is in helping us classify and construct the mathematical objects on which such algorithms operate.

---

# 12. From cycle indices to combinatorics on words

There is another particularly beautiful use of cycle indices that connects directly with the Lothaire side of your research programme.

Suppose we take a directed cycle of four locations and assign each location a symbol from an alphabet of size q.

We now consider the resulting cyclic words equivalent up to rotation.

There are \(q^4\) linear assignments, but generally fewer necklaces.

Why?

Because several assignments may describe the same cyclic word.

The four possible rotations behave as follows:

| Rotation | Cycles of the rotation | Assignments it preserves |
|---|---|---:|
| 0° | Four singletons | \(q^4\) |
| 90° | One four-cycle | q |
| 180° | Two two-cycles | \(q^2\) |
| 270° | One four-cycle | q |

A colouring is preserved by a rotation precisely when it is constant on each cycle of that rotation.

Applying Burnside's lemma:

\[
\boxed{
N_4(q)=\frac{q^4+q^2+2q}{4}
}
\]

For a binary alphabet:

\[
N_4(2)=\frac{16+4+4}{4}=6
\]

**The six binary necklaces of length four**

```text
   0       0       0
 0   0   1   0   1   0
   0       0       1
 0000    0001    0011

   0       0       1
 1   1   1   1   1   1
   0       1       1
 0101    0111    1111
```

*Rotating any of these necklaces produces another representation of the same object.*

We can generalize the result to necklaces of length n:

\[
\boxed{
N_n(q)=
\frac1n
\sum_{d\mid n}
\varphi(d)\,q^{n/d}
}
\]

Here \(\varphi\) is Euler's totient function.

This counts all necklaces, including periodic ones.

If we instead want only primitive necklaces, we can apply Möbius inversion:

\[
\boxed{
N_n^{\mathrm{prim}}(q)=
\frac1n
\sum_{d\mid n}
\mu(d)\,q^{n/d}
}
\]

The Möbius function appears because we must remove contributions from repetitions of smaller primitive words.

**Explore necklaces and primitive words**

| Word length n | Alphabet size q | Linear words | Distinct necklaces | Primitive necklaces | Periodic necklaces | Primitive proportion |
|---:|---:|---:|---:|---:|---:|---:|
| 4 | 2 | 16 | 6 | 3 | 3 | 50.00% |
| 6 | 2 | 64 | 14 | 9 | 5 | 64.29% |
| 6 | 3 | 729 | 130 | 116 | 14 | 89.23% |

(Static examples from the interactive calculator; the initial selection was n = 6, q = 2.)

This is exactly the kind of point of contact between species theory and word algebra that your journal has been seeking.

We began with symmetries acting upon labelled structures.

We obtained counts of cyclic words.

We then used inversion to distinguish primitive structures from their repetitions.

The Gessel–Reutenauer correspondence, Lyndon factorization and the extended BWT take us further into this territory.

The important thing is that these mathematical traditions are not merely adjacent topics. There are explicit constructions connecting them.

# 13. Weighted species — counting more than size

We now enter Section 8 of Yorgey's paper, where he begins introducing extensions to the theory.

The first is weighted species.

So far, our generating functions have primarily recorded the size of structures.

But size alone is often an inadequate description of an object.

Two permutations of a million rows might have radically different computational characteristics.

One might consist of long translations that can be represented by a handful of intervals. Another might require almost a million separate intervals.

They have the same cardinality, but very different representational complexity.

A weighted species allows us to attach some additional mathematical quantity to every structure.

For example:

\[
w:F[U]\longrightarrow R
\]

where R might be a suitable semiring of weights.

We require the weight to be invariant under relabeling, with any additional relevant structure transported appropriately.

A weighted generating function then takes the form:

\[
F(x,u)
=
\sum_{n\geq0}
\frac{x^n}{n!}
\sum_{s\in F[n]}u^{w(s)}
\]

The variable x records size.

The variable u records the property we are interested in.

This is the beginning of a much more refined calculus.

### Example: weighting cycles by their anchor count

In Part III, we developed the species of cycles with selected anchors:

\[
C\circ L_+
\]

Every segment contains one distinguished anchor.

We can therefore attach a factor of u to every segment.

The resulting generating function is:

\[
A(x,u)=
-\log\left(1-\frac{ux}{1-x}\right)
\]

Simplifying:

\[
\boxed{
A(x,u)
=
\log\frac{1-x}{1-(1+u)x}
}
\]

Expand:

\[
A(x,u)
=
\sum_{n\geq1}
\frac{(1+u)^n-1}{n}x^n
\]

For any fixed n, the polynomial counting structures by their number of anchors is:

\[
(n-1)!\left((1+u)^n-1\right)
\]

And the coefficient of \(u^k\) is:

\[
\boxed{
(n-1)!\binom nk
}
\]

We can now study an entire distribution rather than a single total.

**Anchored cycles on six labels**

*Number of labelled structures classified by anchor count*

| Anchors | Structures |
|---:|---:|
| 1 | 720 |
| 2 | 1,800 |
| 3 | 2,400 |
| 4 | 1,800 |
| 5 | 720 |
| 6 | 120 |

**Total anchored cycle structures: 7,560**

We can also ask statistical questions.

Differentiating with respect to u and evaluating at u = 1 counts the total number of anchors across all admissible structures.

Dividing by the total number of structures gives the expected anchor count:

\[
\mathbb E[K]
=
\frac{n2^{n-1}}{2^n-1}
\]

For large n, this approaches n/2.

That is not surprising if we think of randomly choosing a nonempty subset.

But the mathematical significance is that differentiation of a **weight variable** has given us a statistical property of a structural family.

We now have two different kinds of differentiation:

| Differentiation | Meaning |
|---|---|
| Species derivative with respect to X | Expose a structural location or context |
| Derivative with respect to weight u | Count occurrences of a measured property |

This provides a natural bridge between structural calculus and quantitative analysis.

---

# 14. A substantial application to mibz2: counting interval-exchange presentations

I want to develop weighted species in a direction that follows directly from the interval-exchange construction in our previous instalment.

Recall:

\[
\mathcal I=(L\times L)\circ L_+
\]

An I-structure consists of two orderings of a common collection of internally ordered, nonempty segments.

We can attach a weight u to each segment, giving us a way of counting presentations by their number of intervals.

Suppose there are n original rows and r intervals.

First, choose a linear ordering of the n labels:

\[
n!
\]

Then choose r−1 cuts between consecutive rows:

\[
\binom{n-1}{r-1}
\]

Finally, choose the second ordering of those intervals:

\[
r!
\]

Consequently:

\[
\boxed{
I_{n,r}
=
n!\binom{n-1}{r-1}r!
}
\]

This counts abstract labelled interval-exchange presentations, including the choice of top ordering.

For mibz2, the numerical ordering of the original rows is ordinarily already fixed.

We therefore remove the factor of n! and obtain:

\[
\boxed{
J_{n,r}
=
\binom{n-1}{r-1}r!
}
\]

This is the number of orientation-preserving interval-exchange presentations on n ordered rows using exactly r nonempty intervals.

But notice the word *presentations*.

These are not necessarily distinct permutations.

And this is where things get particularly interesting.

## The distinction between a presentation and its induced permutation

Consider the identity permutation:

```python
pi = [0, 1, 2, 3, 4, 5]
```

We could represent it by one interval:

```text
ABCDEF → ABCDEF
```

Or two:

```text
ABC | DEF → ABC | DEF
```

Or three:

```text
AB | CD | EF → AB | CD | EF
```

All these presentations induce exactly the same permutation.

**Several presentations of the same permutation**

```text
1 interval:  [0 1 2 3 4 5]
2 intervals: [0 1 2] [3 4 5]
3 intervals: [0 1] [2 3] [4 5]
6 intervals: [0] [1] [2] [3] [4] [5]
```

*Every presentation induces π = [0, 1, 2, 3, 4, 5].*

The map:

\[
q:\mathcal I\longrightarrow\mathcal P
\]

which forgets the particular interval presentation is many-to-one. Here we use the top ordering to establish the row coordinates.

And we can characterize the fibres of this map exactly.

### Mandatory versus optional interval boundaries

Consider a permutation π of n ordered rows.

Within an orientation-preserving interval exchange, successive rows must map to successive rows:

\[
\pi(i+1)=\pi(i)+1
\]

Whenever this equality fails, there must be an interval boundary.

This gives us an elementary characterization of the minimum number of translation intervals:

\[
\boxed{
r_{\min}(\pi)
=
1+
\sum_{i=0}^{n-2}
\mathbf1_{\pi(i+1)\ne\pi(i)+1}
}
\]

For a nonempty permutation, this is both necessary and sufficient.

In Python:

```python
def minimal_interval_count(pi):
    if not pi:
        return 0

    return 1 + sum(
        b != a + 1
        for a, b in zip(pi, pi[1:])
    )
```

Let's take an example.

**The geometry of permutation compression**

*Successor array — toggle optional interval cuts*

```text
Domain:  0  1  2  3  4  5
Image:   4  5  3  0  1  2

Minimal presentation: [4 5] | [3] | [0 1 2]
```

| Successor array | Minimum intervals | Selected intervals (initial) | Equivalent presentations | Optional cut positions |
|---|---:|---:|---:|---:|
| 4, 5, 3, 0, 1, 2 | 3 | 3 | 8 | 3 |
| 0, 1, 2, 3, 4, 5 | 1 | 1 | 32 | 5 |
| 3, 4, 5, 0, 1, 2 | 2 | 2 | 16 | 4 |
| 5, 4, 3, 2, 1, 0 | 6 | 6 | 1 | 0 |
| 0, 2, 4, 1, 3, 5 | 6 | 6 | 1 | 0 |

*Mandatory cuts are red.* (In the static version, indicated by vertical bars.) *Optional cuts can change the presentation without changing π.*

If a permutation has r minimal translation intervals, then n−r of its internal gaps are optional subdivision points.

Any subset of those points can be selected without changing the induced permutation.

Therefore:

\[
\boxed{
|q^{-1}(\pi)|=2^{n-r}
}
\]

And the number of presentations using exactly k intervals is:

\[
\boxed{
\binom{n-r}{k-r}
}
\]

This is an exact measurement of a particular kind of representational redundancy.

### Counting minimally represented permutations

Let \(a_{n,r}\) be the number of permutations on n ordered rows whose minimum interval count is exactly r.

We know that the total number of presentations with k intervals is:

\[
J_{n,k}=
\binom{n-1}{k-1}k!
\]

But each minimally represented permutation contributes some number of subdivisions.

Consequently:

\[
\boxed{
J_{n,k}
=
\sum_{r=1}^{k}
a_{n,r}
\binom{n-r}{k-r}
}
\]

This is a triangular system.

We can invert it to recover the number of permutations classified by minimal interval count:

\[
\boxed{
a_{n,k}
=
J_{n,k}
-
\sum_{r=1}^{k-1}
a_{n,r}\binom{n-r}{k-r}
}
\]

And we obtain the algorithm almost immediately:

```python
from math import comb, factorial


def interval_count_distribution(n):
    if n == 0:
        return [1]

    counts = [0] * (n + 1)

    for k in range(1, n + 1):
        presentations = (
            comb(n - 1, k - 1) * factorial(k)
        )

        subdivisions = sum(
            counts[r] * comb(n - r, k - r)
            for r in range(1, k)
        )

        counts[k] = presentations - subdivisions

    assert sum(counts) == factorial(n)

    return counts
```

For six rows, this gives:

**Minimal interval complexity of all 720 permutations of six rows**

| Intervals | Distinct permutations |
|---:|---:|
| 1 | 1 |
| 2 | 5 |
| 3 | 30 |
| 4 | 110 |
| 5 | 265 |
| 6 | 309 |

*Most uniformly chosen permutations admit little compression by orientation-preserving translation intervals.*

I checked the counting identity by exhaustive enumeration of every permutation through size seven. The computed distributions agree.

This leads to a useful consequence for benchmarking.

For a uniformly random permutation, the probability that two adjacent domain rows map to an increasing consecutive pair is \(1/n\).

By linearity of expectation:

\[
\boxed{
\mathbb E[r_{\min}]
=
n-1+\frac1n
}
\]

An arbitrary random permutation is therefore almost maximally fragmented.

If we use uniformly generated permutations to evaluate interval-compression algorithms, we should expect to encounter a family overwhelmingly biased toward the incompressible end of this particular structural measure.

That might be appropriate for stress testing. It is unlikely to be representative of the structured BWT columns your research targets.

**This is a concrete example of mathematical structure informing the design of an experiment.**

There is an important scope distinction: these minimal translation intervals are not necessarily the same as maximal equal-byte BWT runs. A translation interval can span more than one byte class, and arbitrary interval permutations need not satisfy LF compatibility conditions.

Nevertheless, we have derived an exact mathematical characterization of one component of permutation representation complexity.

This is closely connected to your [Rauzy–Veech investigation](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-rauzy-veech.md), where interval-based descriptions are manipulated directly rather than first being expanded into successor arrays.

---

# 15. Multisort species — distinguishing kinds of mathematical locations

The second extension Yorgey introduces is multisort species.

Until now, our structures have been built from a single set of labels.

But sometimes different locations play fundamentally different roles.

Consider a Rust type with two parameters:

```rust
struct Structure<A, B> {
    first: Vec<A>,
    second: Vec<B>,
}
```

We might want separate control over the two kinds of constituent.

Multisort species provide exactly this capability.

Instead of:

\[
F[U]
\]

we have:

\[
F[U,V]
\]

Relabeling acts independently on the two sorts.

We can therefore distinguish X-locations from Y-locations without using ordinary payload values to encode the distinction.

The corresponding generating function becomes multivariate:

\[
F(x,y)
=
\sum_{m,n\geq0}
f_{m,n}\frac{x^m}{m!}\frac{y^n}{n!}
\]

And the calculus now has partial derivatives:

\[
\frac{\partial F}{\partial X},
\qquad
\frac{\partial F}{\partial Y}
\]

One exposes a distinguished location of the first sort.

The other exposes a distinguished location of the second sort.

There is a useful distinction between weights and sorts.

A weight records a property of an existing structure. A sort distinguishes a kind of labelled constituent from the beginning.

## An application to first-return maps

Let's distinguish two sorts of rows:

- A: anchor rows.
- N: non-anchor rows.

A segment beginning at an anchor and continuing through zero or more non-anchor rows has the two-sort species:

\[
S=A\cdot L(N)
\]

```text
[A] [N] [N] [N]
```

\[
S=A\cdot L(N)
\]

*Exactly one anchor followed by an arbitrary linear ordering of non-anchor rows.*

Now suppose we want every cycle of our permutation to contain at least one anchor.

From Part III, we know that such a permutation decomposes into an unordered collection of cycles of these segments.

Therefore its multisort species is:

\[
H=E\circ C\circ S
\]

Substitute the generating functions:

\[
S(a,b)=\frac{a}{1-b}
\]

Since \(E\circ C\) has EGF \(1/(1-x)\):

\[
H(a,b)=
\frac{1}{1-\frac{a}{1-b}}
\]

Simplifying:

\[
\boxed{
H(a,b)=\frac{1-b}{1-a-b}
}
\]

This remarkably simple rational expression describes all permutations for which every orbit encounters a selected anchor.

Let's extract a mathematical consequence.

Expand:

\[
H(a,b)=
\sum_{k\geq0}
\left(\frac{a}{1-b}\right)^k
\]

For k≥1, the coefficient of \(a^kb^m\) is:

\[
\binom{k+m-1}{m}
\]

We must multiply by k!m! to recover the number of labelled structures.

Therefore:

\[
|H[k,m]|
=
k!m!\binom{k+m-1}{m}
\]

Simplifying:

\[
\boxed{
|H[k,m]|=k(k+m-1)!
}
\]

Writing n = k+m:

\[
\boxed{
|H[k,n-k]|=k(n-1)!
}
\]

This is the number of permutations of n distinct rows in which every cycle intersects a particular fixed subset of k anchors.

There are n! permutations altogether.

Hence, for a uniformly random permutation:

\[
\boxed{
\Pr(\text{every cycle hits an anchor})
=
\frac{k}{n}
}
\]

I find this result particularly satisfying.

We began with a structural description of first-return maps and ended with a surprisingly simple exact probability.

**Probability that all permutation cycles encounter an anchor**

| Total rows n | Fixed anchor count k | All cycles hit |
|---:|---:|---:|
| 100 | 10 | 10.0% |
| 100 | 25 | 25.0% |
| 100 | 50 | 50.0% |
| 100 | 100 | 100.0% |

\[
\frac{k}{n}=\frac{10}{100}
\]

*Uniform random permutations, with the anchor subset fixed independently of the permutation.*

This does **not** mean that a particular mibz2 anchor-selection policy has this probability of complete orbit coverage.

LF permutations are not uniformly random, and your anchors may be selected specifically in response to the structure of the permutation.

But it provides an exact mathematical baseline against which other structural families can be understood.

I also verified this counting formula by exhaustive enumeration through seven rows for every nonempty anchor count.

### Deriving a generator from the proof

We can turn this result into a constructive sampling algorithm.

Suppose we have k fixed anchors and m other rows.

Choose a permutation of the anchors. This will become the first-return permutation.

Then distribute the m remaining rows into k ordered lists, one list following each anchor.

There are:

\[
\underbrace{k!}_{\text{return permutation}}
\cdot
\underbrace{m!}_{\text{ordering of other rows}}
\cdot
\underbrace{\binom{m+k-1}{k-1}}_{\text{distribution into lists}}
\]

possibilities.

Every such choice gives exactly one permutation whose cycles all encounter the anchor subset.

And every permutation satisfying that condition can be uniquely decomposed this way, given a fixed enumeration of the anchors.

Here is a Python realization:

```python
import random


def sample_anchored_permutation(
    anchors,
    nonanchors,
    rng=None,
):
    rng = rng or random.Random()

    anchors = list(anchors)
    others = list(nonanchors)

    k = len(anchors)
    m = len(others)

    if k == 0:
        raise ValueError("At least one anchor required")

    # Choose a uniformly random return permutation.
    destinations = anchors.copy()
    rng.shuffle(destinations)

    # Choose an ordering of the remaining rows.
    rng.shuffle(others)

    # Choose a uniform weak composition of m into k parts.
    bars = sorted(rng.sample(range(m + k - 1), k - 1))
    boundaries = [-1, *bars, m + k - 1]

    lengths = [
        b - a - 1
        for a, b in zip(boundaries, boundaries[1:])
    ]

    # Expand each return transition into its original path.
    pi = {}
    offset = 0

    for anchor, destination, length in zip(
        anchors, destinations, lengths
    ):
        interior = others[offset:offset + length]
        path = [anchor, *interior, destination]

        pi.update(zip(path, path[1:]))
        offset += length

    return pi
```

This assumes distinct, disjoint anchor and non-anchor labels.

The generator samples directly from the desired family of permutations, rather than repeatedly generating arbitrary permutations and rejecting those with unanchored cycles.

That is another example of a structural specification becoming an algorithm.

And the mathematical structure tells us why the sampling distribution is uniform.

For a research project like mibz2, this could be useful for generating controlled test families in which orbit coverage is guaranteed from the outset.

---

# 16. Virtual species — the meaning of structural subtraction

The next extension in Section 8 is virtual species.

This is where the algebra becomes substantially more expressive.

Until now, we have treated species as objects that can be added and multiplied.

But what does this expression mean?

\[
L-1
\]

Intuitively, it means the species of nonempty lists.

We remove the empty structure from the species of all lists.

So:

\[
L-1=L_+
\]

There is no difficulty in this particular example because 1 is genuinely a constituent of L.

But can we define subtraction for arbitrary species?

What about:

\[
E-X^2
\]

There is no straightforward set-theoretic interpretation of this difference.

The species E does not contain the species of ordered pairs.

We need a richer mathematical environment.

### The analogy with negative integers

Consider how we construct the integers from the natural numbers.

We can represent an integer as a pair of natural numbers:

\[
(a,b)
\]

interpreted as:

\[
a-b
\]

Different pairs may represent the same integer:

\[
(5,3)\sim(4,2)\sim(2,0)
\]

The equivalence condition is:

\[
(a,b)\sim(c,d)
\iff
a+d=b+c
\]

Yorgey describes the corresponding completion of the algebra of species.

A virtual species is represented by a pair:

\[
(F,G)
\]

with the interpretation:

\[
F-G
\]

And:

\[
\boxed{
(F,G)\sim(H,K)
\iff
F+K\cong G+H
}
\]

The isomorphism in this definition is a species isomorphism, not merely equality of counts.

The resulting mathematical construction is called a Grothendieck completion.

It turns the semiring of species into a ring in which subtraction is meaningful.

### A programmer's intuition

Imagine a symbolic representation:

```rust
struct VirtualSpecies {
    positive: SpeciesExpr,
    negative: SpeciesExpr,
}
```

The two expressions are not evaluated into ordinary collections and subtracted naively.

Rather, we develop algebraic rules governing their equivalence.

This permits mathematical expressions to describe formal cancellations that have no immediate interpretation as conventional data types.

## Structural inversion

We previously derived:

\[
L=1+XL
\]

In the virtual-species algebra, we can legitimately rearrange:

\[
(1-X)L=1
\]

Consequently:

\[
\boxed{
L=\frac1{1-X}
}
\]

This equation is now an equation between species, rather than merely an equation between their exponential generating functions.

That distinction matters.

Consider the species of sets E.

Its exponential generating function is \(e^x\), and its multiplicative inverse must therefore have EGF \(e^{-x}\).

But that does not mean we can obtain the structural inverse simply by alternating positive and negative unordered sets.

To see this, write:

\[
E=1+X+E_2+E_3+\cdots
\]

Suppose its partitional inverse begins:

\[
E^{-1}=1-X+Q_2+\cdots
\]

Multiplying and requiring the degree-two component to vanish gives:

\[
E_2-X^2+Q_2=0
\]

Therefore:

\[
\boxed{
Q_2=X^2-E_2
}
\]

The first terms of the structural inverse are:

\[
E^{-1}
=
1-X+(X^2-E_2)+\cdots
\]

Its degree-two component is itself a virtual combination of different structures.

And yet its numerical interpretation is precisely the degree-two term of \(e^{-x}\).

This illustrates that algebraic inverses at the species level retain distinctions that their generating-function interpretations may forget.

## The combinatorial logarithm

Perhaps the most intriguing possibility Yorgey mentions is a combinatorial logarithm.

Recall that:

\[
F=E\circ G
\]

describes unordered assemblies of G-components.

The EGF interpretation is:

\[
F(x)=\exp(G(x))
\]

We can recover the component-counting generating function through:

\[
G(x)=\log(F(x))
\]

But can we recover the structural component description, rather than merely its counts?

Within virtual-species theory, there is a combinatorial logarithm, commonly expressed using the compositional inverse of the species of nonempty sets.

Let:

\[
\Omega=E_+^{\langle-1\rangle}
\]

where the superscript denotes compositional inversion.

If:

\[
F=E\circ G
\]

and G has no empty structure, then:

\[
F-1=E_+\circ G
\]

Therefore:

\[
\boxed{
G=\Omega\circ(F-1)
}
\]

This is a structural analogue of taking a logarithm.

It allows us to formalize the reversal of an assembly construction.

```mermaid
flowchart TD
    A["Elementary components<br/>G"] -->|Assemble unordered collections| B["Composite structures<br/>F = E ∘ G"]
    B -->|Apply structural logarithm| C["Recover component species<br/>G = Ω ∘ (F − 1)"]
```

The obvious example for your research is:

\[
\mathcal P=E\circ C
\]

Hence:

\[
C=\Omega\circ(\mathcal P-1)
\]

We can recover the cycle species algebraically from the permutation species.

There is something rather profound about this.

Instead of beginning with an object and devising an algorithm to decompose it, we begin with the algebraic law describing its assembly and invert that law.

Of course, the structural inverse does not automatically supply an efficient cycle-decomposition algorithm for an individual compressed permutation. That is a separate realization problem.

But it suggests a research orientation:

**When a computational object is known to arise from a particular structural construction, investigate whether the mathematics admits an inverse construction before designing an ad hoc inverse algorithm.**

---

# 17. Molecular species — the fundamental units of structural symmetry

This is the final major mathematical extension discussed in Yorgey's paper.

And I think it is especially important for your project.

Until now, we have been building complex species out of elementary constructions.

Molecular species allow us to look at the problem in reverse.

Can every species be decomposed into fundamental constituents?

The answer is yes, in a precise sense.

A nonzero species M is molecular if any two M-structures can be transformed into one another by relabeling.

In other words, its structures constitute a single orbit under the relabeling action.

Consider the following families.

| Species | Molecular? | Reason |
|---|---|---|
| X³ | Yes | All three-element lists are relabelings |
| E₃ | Yes | There is one unordered set |
| C₃ | Yes | All directed three-cycles are relabelings |
| L | No | Lists of different lengths cannot be relabelings |
| E | No | Sets of different sizes cannot be relabelings |
| \(\mathcal P_3\) | No | Three different permutation cycle types occur |

Molecular species are the additive building blocks of the algebra of species.

Yorgey explains that every species decomposes into molecules and that these molecules can be classified using subgroups of symmetric groups. <!-- Original chat citations: turn521583search12, turn905174search0 -->

Let's understand why.

## From a shape to its symmetry group

Take an M-structure on n labels.

Select one representative structure s.

The symmetric group \(S_n\) acts by relabeling that representative.

Every structure in the molecule can be obtained through some relabeling.

But different relabelings may give the same resulting structure.

Which ones?

Those that differ by a symmetry of s.

Define its automorphism group:

\[
H=\operatorname{Aut}(s)\leq S_n
\]

Then the molecule is equivalent to ordered n-tuples quotiented by H:

\[
\boxed{
M\cong X^n/H
}
\]

This means that a molecular species is completely determined, up to isomorphism, by the appropriate conjugacy class of a permutation subgroup.

There is a beautiful duality here:

- Structural geometry determines symmetry.
- Symmetry determines the corresponding molecular species.

## The four molecular species of size three

There are four conjugacy classes of subgroups of \(S_3\).

They correspond to four possible fundamental symmetry types on three locations.

| Structure | Molecule | Description | Symmetry group | Distinct labelled structures |
|---|---|---|---|---:|
| [a][b][c] | \(X^3\) | Rigid linear ordering | trivial | 6 |
| [a] {b,c} | \(X\cdot E_2\) | One distinguished location | S₂ | 3 |
| a → b → c → a | \(C_3\) | Directed cycle | cyclic group of order 3 | 2 |
| {a,b,c} | \(E_3\) | Unordered set | S₃ | 1 |

Every species of degree three is isomorphic to a sum of these four basic molecules, potentially with multiplicities.

For example:

\[
\mathcal P_3
\cong
E_3+X\cdot E_2+C_3
\]

Why?

Because a permutation of three labels is one of:

- Three fixed points.
- A transposition and a fixed point.
- A directed three-cycle.

We have decomposed the entire permutation family into its symmetry types.

## Why this matters for your permutation research

Imagine classifying permutations by their intrinsic symmetries rather than solely by their cardinalities.

For a permutation with \(m_i\) cycles of length i, the stabilizer group has the form:

\[
\prod_i
\left(C_i^{\mathrm{grp}}\wr S_{m_i}\right)
\]

Here \(\wr\) denotes the wreath product, and \(C_i^{\mathrm{grp}}\) denotes the cyclic group of order i, rather than the species of cycles.

Don't worry too much about the notation initially.

Its meaning is straightforward: independently rotate each cycle, and exchange cycles of equal length.

A permutation of cycle type 3+3+2, for example, allows two three-cycles to exchange with each other.

A pointed permutation may lose some of those symmetries.

A byte-decorated permutation may lose still more.

A permutation supplied with a complete linear row order becomes rigid under simultaneous relabeling.

This gives us a mathematical account of what happens when more information is attached to an object.

The symmetry group becomes the intersection of the stabilizer groups of its constituent structures.

That recovers our observation from Part III:

\[
\operatorname{Aut}(f,g)
=
\operatorname{Aut}(f)\cap\operatorname{Aut}(g)
\]

The molecular perspective therefore gives us a way to study successive acts of symmetry breaking.

This could be relevant to distinguishing what belongs to a permutation itself, what belongs to its byte decoration, what belongs to its coordinate representation, and what belongs to the particular computational observations we intend to preserve.

---

# 18. An important surprise: even the cycle index forgets information

I want to develop one further example beyond Yorgey's exposition, because I think it may be particularly important to your *Algebra of Forgetting*.

We have learned that the cycle index contains more information than either the ordinary or exponential generating function.

It would be natural to assume that two species with the same cycle index must therefore be isomorphic.

But this is false.

Consider these two species:

\[
F=X^3+2E_3
\]

\[
G=2(X\cdot E_2)+C_3
\]

Their molecular decompositions are different.

F contains a rigid three-location structure and two distinguishable unordered-set variants.

G contains two distinguished-element variants and a directed cycle.

| Species F: \(X^3+2E_3\) | Species G: \(2XE_2+C_3\) |
|---|---|
| Rigid shape: [■ ■ ■ ■ ■ ■] | Distinguished variant 1: [■ ■ ■] |
| Set variant 1: [■] | Distinguished variant 2: [■ ■ ■] |
| Set variant 2: [■] | Cycle: [■ ■] |

*Each box represents one unlabelled shape. Each small square represents one labelled structure within that shape.*

Both species contain eight labelled structures.

Both contain three unlabelled shapes.

But their relabeling orbits have different cardinalities:

\[
F:\quad 6,\ 1,\ 1
\]

\[
G:\quad 3,\ 3,\ 2
\]

They cannot be isomorphic.

Nevertheless, look at their fixed-structure counts.

| Relabeling | Fixed structures in F | Fixed structures in G |
|---|---:|---:|
| Identity | 8 | 8 |
| Transposition | 2 | 2 |
| Three-cycle | 2 | 2 |

Every individual relabeling preserves the same number of structures in both families.

Consequently:

\[
\boxed{Z_F=Z_G}
\]

Indeed, both cycle indices are:

\[
\frac43p_1^3+p_1p_2+\frac23p_3
\]

This means that they also have identical ordinary and exponential generating functions.

**Even knowing how many structures are fixed by every possible relabeling does not determine the species.**

Why?

Because that information does not tell us how the individual fixed structures overlap across different transformations.

For example, we might know how many objects are preserved by transformation A and how many are preserved by transformation B, without knowing which objects are preserved by both.

The molecular decomposition retains distinctions that the cycle index loses.

This is related to the mathematics of Burnside rings and permutation group representations. Labelle and Yeh explicitly investigate that connection in [The relation between Burnside rings and combinatorial species](https://doi.org/10.1016/0097-3165(89)90019-8). <!-- Original chat citation: turn686236search3 -->

### Why I think this is a particularly valuable result for your project

It provides an exact miniature of the problem you have been investigating in compressed computation.

Suppose you retain a very rich collection of observations about an object.

Those observations may be sufficient to answer an enormous number of mathematical questions.

But they may nevertheless fail to determine the object.

We should therefore distinguish:

| Representation of a species | Information retained |
|---|---|
| Exponential generating function | Number of labelled structures |
| Ordinary generating function | Number of shapes |
| Cycle index | Fixed-structure counts by relabeling |
| Molecular decomposition | Relabeling orbit types and their multiplicities |
| Concrete structure | Particular labelled object |

This is not quite a simple linear hierarchy, because the EGF and OGF retain different information. Both, however, can be recovered from the cycle index.

The deeper lesson is that knowing all individual marginal observations does not necessarily determine their joint structure.

That is precisely the kind of obstruction that could arise when representing a permutation by various combinations of interval lengths, orbit statistics, emitted words and boundary summaries.

A collection of individually exact summaries is not automatically an exact summary of their relationships.

And the example above proves that phenomenon in a purely mathematical setting.

---

## 19. Molecular decomposition and virtual cancellation

We can now bring the preceding two topics together.

Suppose a virtual species is represented as:

\[
F-G
\]

How do we know whether this expression represents an ordinary species?

Yorgey's answer is to decompose both F and G into molecular species.

Then cancel matching molecular terms.

For example:

\[
(X^3+2E_3)-(X^3+E_3)
\]

reduces to:

\[
E_3
\]

The result is an ordinary species.

But suppose:

\[
V=X^2-2E_2
\]

The exponential generating function of \(X^2\) is \(x^2\).

The exponential generating function of \(2E_2\) is also \(x^2\).

Consequently:

\[
V(x)=0
\]

But \(X^2\) is a rigid two-location molecule, whereas \(E_2\) is symmetric.

They do not cancel as molecular species.

Therefore:

\[
V\ne0
\]

even though its exponential generating function vanishes.

The stronger example from the preceding section gives:

\[
W=X^3+2E_3-2XE_2-C_3
\]

Here:

\[
Z_W=0
\]

Yet:

\[
W\ne0
\]

Even the cycle index cannot detect that particular nonzero virtual species.

This gives us a mathematically precise notion of the information lost by an interpretation: its kernel.

An interpretation can preserve all relevant algebraic operations and still fail to be faithful.

I think this is an important addition to the conceptual vocabulary of species-calculus.

It invites us to ask not merely which mathematical interpretations are available, but which distinctions they erase.

---

# 20. Yorgey's final applications — automated testing and language design

We have now reached Section 8.2, the final substantive section of the paper.

Yorgey closes by identifying two applications.

The first concerns systematic generation of test data from structural specifications. The second concerns programming languages capable of expressing richer structural semantics, including data types with nontrivial symmetries. <!-- Original chat citation: turn905174search3 -->

I think both have direct relevance to the way you are developing mibz2.

## Automated testing

Consider a conventional property-based test.

You might generate random permutations using a shuffle, then check that a compressed representation evaluates to the same successor array.

That is a useful test.

But it gives you relatively little control over the mathematical anatomy of the generated objects.

A species-based specification could allow you to generate permutations classified by:

| Structural parameter | What it controls |
|---|---|
| Number of rows | Overall domain size |
| Cycle type | Orbit decomposition |
| Number of anchors | Return-map domain |
| Anchor coverage | Unanchored orbits |
| Segment length distribution | Shape of contracted paths |
| Number of translation intervals | Interval representation complexity |
| Byte equality classes | Stable-sort compatibility |
| Word periodicity | Repeated orbit emission |
| Grammar shape | Sharing and navigation behaviour |

We could then use these parameters as the basis of deliberate experiments.

For example, suppose a path-splitting algorithm performs well on balanced grammars but poorly on skew grammars.

A mathematically specified generator can vary grammar shape independently of the expanded word length.

Likewise, an interval-based permutation constructor could be examined on structures with few translation intervals, many translation intervals, or a controlled distribution of their lengths.

This gives us a far better understanding of why particular computational phenomena arise.

It also helps distinguish an implementation failure from a mathematically unavoidable obstruction.

## Language design

Yorgey's second application is more ambitious.

What if a programming language allowed structural symmetries to be declared directly?

For example, Rust lets us write:

```rust
struct Cycle<T>(Vec<T>);
```

But the compiler does not know that cyclic rotations should be considered equivalent.

We must separately implement equality, hashing, iteration and other operations with that semantics in mind.

Now imagine a richer structural specification:

```text
Cycle(T) = NonEmptyList(T) / Rotation
```

A programming environment with native support for that mathematical construction might be able to derive appropriate operations from it.

That is the aspiration.

For your research, however, I would not suggest immediately trying to implement such a programming language.

There is a more interesting mathematical opportunity:

Can we develop a language of structural specifications whose interpretations include several computational representations, together with the conditions under which operations can be transferred between them?

This would move beyond the generation of test data.

It would begin to address the mathematical discovery of computational representations themselves.

---

# 21. A synthesis of the entire paper in relation to mibz2

We have now completed all four instalments.

I want to bring together the mathematical constructions we encountered and distinguish those that I think are already concretely useful from those that remain research ambitions.

## The four stages of the reading

```mermaid
flowchart TD
    A["Part I — Structural identity<br/>Separate labels, shapes, content and representations."]
    A --> B["Part II — Generative algebra<br/>Construct species, solve structural equations and derive contexts."]
    B --> C["Part III — Symmetry and compatibility<br/>Superimpose structures, express relations and derive alternative presentations."]
    C --> D["Part IV — Interpretation and decomposition<br/>Count, weight, classify, invert and investigate information loss."]
```

The most useful way of thinking about the entire paper is as a mathematical calculus whose operands are structural families.

The calculus can then be interpreted in a variety of computational environments.

And the interpretations themselves can be studied mathematically.

---

## 22. The most significant mathematical constructions we have derived

Here is the repertoire that has emerged from our reading.

| Construction | Meaning in mibz2's mathematical territory |
|---|---|
| \(C'=L\) | Opening a cycle at a distinguished location |
| \(\mathcal P=E\circ C\) | Permutation decomposition into orbits |
| \(\mathcal P'=\mathcal P L\) | Distinguish one orbit and retain the residual permutation |
| \(L'=L^2\) | Derive a prefix–suffix context |
| \(T'=1+T'T+TT'\) | Derive navigable grammar contexts |
| \(M\times M^{\mathrm{op}}\) | Algebra of composable monoidal contexts |
| \(C\times\wp_+\cong C\circ L_+\) | Anchor selection and cyclic segmentation |
| \(E\circ(C+C\circ L_+)\) | Selective first-return decomposition |
| \((L\times L)\circ L_+\) | Interval-exchange presentations |
| \(J_{n,r}=\binom{n-1}{r-1}r!\) | Counting interval presentations with fixed top order |
| \(2^{n-r_{\min}}\) | Number of subdivisions of a minimal translation presentation |
| \(H(a,b)=(1-b)/(1-a-b)\) | Permutations whose cycles all encounter anchors |
| \(k/n\) | Exact uniform-permutation anchor-coverage probability |
| \(Z_{\mathcal P}=\prod_i(1-p_i)^{-1}\) | Symmetry-sensitive enumeration of permutations |

These results vary in mathematical sophistication.

Some are standard consequences of species theory. Some are adaptations of existing constructions to your research objects. Others are elementary derivations we have developed during the exposition.

I am not claiming that they are novel results in the research literature.

But taken together, they demonstrate that species theory is not merely an ornamental mathematical vocabulary for mibz2.

It can produce exact constructions, quantitative predictions, invariants and systematic generators of experimental cases.

---

# 23. What I would actually investigate next

Having completed the paper, I think there are four especially promising directions.

## Direction A — A structural calculus of interval exchanges

We have derived:

\[
\mathcal I=(L\times L)\circ L_+
\]

But this is only the beginning.

The next step would be to study operations on these presentations themselves.

For example, given two interval exchanges, what structural construction describes their composition?

Composition may introduce additional interval boundaries. Some boundaries can subsequently be removed. Others are indispensable.

One could investigate a calculus in which refinement, composition and coalescence have precise structural meanings.

The objective would be to understand what can be computed directly from interval presentations without expanding their underlying permutations.

Your existing interval-exchange investigations already approach this territory computationally. The opportunity for species-calculus would be to develop the general mathematics of those transformations.

## Direction B — Differentiation of shared computational structures

In Part II, we differentiated a binary concatenation tree:

\[
T=X+T^2
\]

to obtain:

\[
T'=1+T'T+TT'
\]

This gives the structural context surrounding a distinguished occurrence.

But your path grammars are not ordinary unfolded trees.

They may share enormous substructures.

A shared node can correspond to numerous distinct occurrences in the expanded word.

The research problem becomes:

How does structural differentiation interact with sharing, memoization and compressed representations?

In particular, a context might itself be compressible.

Rather than storing a long sequence of ancestor decisions explicitly, perhaps some families of contexts admit their own algebraic representations.

That seems worth investigating independently of any particular decoder implementation.

Your [original-step path-DAG investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-step-split-path-dag.md) provides a concrete mathematical obstruction and an existing realization against which such a theory could be compared.

## Direction C — The algebra of forgetting as a theory of sufficient representations

This remains the deepest direction in my view.

Suppose we have a structural object S and several representations:

\[
R_1(S),\quad R_2(S),\quad R_3(S)
\]

Each forgets something different.

For example:

- A histogram forgets ordering.
- A word forgets original row coordinates.
- A cycle type forgets constituent identities.
- A minimal interval presentation forgets arbitrary subdivisions.
- A state-transfer summary retains the effect of a word on a computational state.

We can ask whether a requested operation descends through each representation.

For a quotient q and transformation f, the exact condition is:

\[
q(x)=q(y)
\implies
q(f(x))=q(f(y))
\]

But now we can go further.

We can study what happens when several quotient representations are combined.

Perhaps neither \(R_1\) nor \(R_2\) is individually sufficient, but the pair:

\[
(R_1,R_2)
\]

is sufficient.

Or perhaps even the pair loses some relationship essential to the desired computation.

The cycle-index counterexample in Section 18 gives us a mathematical model of this phenomenon: a surprisingly rich collection of individual observations can fail to determine the joint structure.

This suggests a research programme involving the systematic discovery of **minimal additional distinctions** that make computational operations possible.

That is much more ambitious than merely choosing a compression format.

## Direction D — Quantitative mathematics of compressed representations

Species theory provides an algebra of structural construction.

Analytic combinatorics provides instruments for investigating the quantitative consequences of those constructions.

Weighted species could be used to study measures such as:

\[
w(s)=
\begin{cases}
\text{number of intervals}\\
\text{number of anchors}\\
\text{number of grammar nodes}\\
\text{height of a derivation}\\
\text{number of original-step boundaries}
\end{cases}
\]

For a suitable structural family, one could derive a multivariate generating function:

\[
F(x,u,v,w,\ldots)
\]

and examine the distributions of these properties.

That could help us understand when compression opportunities should be expected, when they are exceptional, and how different structural properties correlate.

Of course, grammar sharing, minimal representation size and actual decoder cost are not automatically additive combinatorial weights. Establishing an appropriate weighted specification is itself part of the mathematical work.

I would particularly like to see species-calculus develop the ability to distinguish a count of mathematical objects from a count of their possible representations.

Those are very often different things, as our interval-exchange example demonstrates.

---

# 24. Where to go after Yorgey

I think the next substantial reading project should be Bergeron, Labelle and Leroux's *Combinatorial Species and Tree-like Structures*.

Yorgey is an excellent introduction precisely because he builds the bridge from data types into species theory.

But Bergeron and his collaborators take us into the mathematics itself.

**Combinatorial Species and Tree-like Structures**

François Bergeron, Gilbert Labelle and Pierre Leroux, 1998.

*Encyclopedia of Mathematics and its Applications, volume 67.*

This should become the central reference for the mathematical calculus, including molecular decomposition, cycle indices, weighted species and structural equations.

I would complement it with three more focused readings:

| Reading | Mathematical purpose |
|---|---|
| [Algorithms for Combinatorial Structures: Well-Founded Systems and Newton Iterations](https://arxiv.org/abs/1109.2688) | How structural equations become general construction algorithms |
| [The relation between Burnside rings and combinatorial species](https://doi.org/10.1016/0097-3165(89)90019-8) | Molecular species, group actions and the limits of enumerative interpretations |
| [Combinatorial species and graph enumeration](https://arxiv.org/abs/1312.0542) | A detailed and accessible development of cycle index calculations |

The Newton iteration paper, in particular, establishes a substantial connection between Joyal's structural mathematics and Flajolet and Sedgewick's constructible classes, developing algorithms for well-founded recursive combinatorial systems. <!-- Original chat citation: turn686236search0 -->

This makes it especially relevant to your longer-term ambition of discovering computational operations by manipulating structural specifications.

---

# My concluding interpretation of species theory

I want to return to your original question.

You were trying to understand what a species actually *is*, coming from the perspective of a Python and Rust programmer.

I would now offer a slightly more sophisticated answer than the one I gave you in Part I.

A species is a mathematical description of a family of structures that preserves the distinction between their intrinsic arrangement and the arbitrary identities used to name their constituent locations.

But the theory of species is something considerably greater.

It is an algebra in which those descriptions can themselves be constructed, differentiated, decomposed, superimposed, interpreted, weighted and inverted.

And those mathematical operations can reveal computational capabilities.

For example:

\[
\underbrace{T=X+T^2}_{\text{structural specification}}
\]

\[
\Downarrow\ \text{differentiate}
\]

\[
\underbrace{T'=1+T'T+TT'}_{\text{navigation contexts}}
\]

\[
\Downarrow\ \text{interpret in a monoid}
\]

\[
\underbrace{K(x)=uxv}_{\text{composable operation}}
\]

\[
\Downarrow\ \text{quotient and compress}
\]

\[
\underbrace{\text{Retain only computationally necessary distinctions}}_{\text{representation discovery}}
\]

That progression captures much of what your *Algebra of Computational Structures* programme is attempting to achieve.

Yorgey provides a foundation for the first three stages. Your own research into permutation contraction, interval exchanges, path grammars and associative decoder summaries gives us concrete problems for the subsequent stages.

The opportunity is not simply to apply species theory to bzip2.

It is to allow the problems encountered in bzip2 to suggest new questions about structural mathematics, and then allow the resulting mathematics to suggest new computational constructions.

Mibz2 can be an experimental territory in which mathematical constructions encounter real computational demands.

Species-calculus can be a territory in which those constructions acquire a more general mathematical existence.

Their relationship can be reciprocal without either project becoming subordinate to the other.

That, to me, is the most compelling intellectual possibility emerging from our reading.

---

**The guided reading of Yorgey's paper is now complete.**

*Source and scope note:* I inspected the indexed text of the final three pages of [Yorgey's original paper](https://repository.upenn.edu/server/api/core/bitstreams/70521944-59b5-47ca-bb8f-e4bd71217566/content), covering Sections 7, 8.1 and 8.2. The PDF endpoint and page screenshots remained inaccessible. I expanded the paper's brief treatment of cycle indices and reordered some of the extensions for exposition. The interval-presentation enumeration, anchor-coverage calculation, symmetry counterexamples and associated mibz2 research directions are supplementary mathematical developments. I verified the interval-count and anchor-coverage identities exhaustively through seven rows; the proposed sampling code and research applications have not been tested against mibz2 itself.
