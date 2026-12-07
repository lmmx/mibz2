# Synthesis — beyond interval exchanges: an algebra of reconstruction laws

5 December 2026 — conversation response following the establishment and first mathematical contributions of word-algebra. Archived as a new synthesis in the Algebra of Computational Structures journal. The prose is preserved; interactive diagrams and cards are rendered as static Markdown/Mermaid, and the transient chat citation is replaced by the source link already present in the response. The archival verification note at the end distinguishes the checks reproduced during archiving from claims of the original response. This is research direction, not an assignment or an adoption decision.

## Owner prompt

> Where shall we take this or rather where is the natural maximal utility direction that is insisting on itself given all this? We already had a go at this synthesis as you saw in the journal but now we have substantially more condensed materia we ought revert. What direction do you see as emerging here and what ideas in particular will be valuable to mibz2 and reaching new heights of perf? We made only one such big leap there which was the reframing as Rauzy Veech induction for BWT inversion and since then it's been a lot of incremental and engineering improvements over mathematics. The recent choice of directions was in pursuit of this goal. You have read all this in the journals. So now, I want you to really pick up the mathematical development here, enough of partial results, we want breakthroughs. Think like Groethendieck. Don't hold back.

---

# I. What I think the mathematics is telling us

I have gone back into the mathematical records produced by species-calculus and word-algebra, and compared them with the earlier attempts to escape Rauzy–Veech induction in mibz2.

The conclusion I am moving towards is quite specific.

**We should stop searching primarily for a better representation of the inverse permutation, and start searching for an algebra of its reconstruction.**

Those are different mathematical undertakings.

Rauzy–Veech was successful because you changed the unit of computation. An individual permutation step became a manifestation of the movement of an interval. The structure of the new object permitted computations that were unavailable when the permutation was regarded as an array of successors.

To achieve another movement of that magnitude, we need to discover what the *induction itself* is a manifestation of.

### Why I would not simply revive the old directions

The December 2 [paid-gap synthesis](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-synthesise-paid-gap-locus.md) is particularly illuminating.

The trigram return-map experiment found a representation with substantially cheaper consumption. But its construction was so expensive that it defeated the entire purpose:

**The economics of the trigram constructor**

*Historical held-out VM experiment; not whole-decoder timings.*

| Quantity | Value |
|---|---:|
| Maximum affordable propagation | 62–90 ms |
| Actual propagation | 593–621 ms |
| Dependent constructor steps | 14.95M |
| Existing consumer visits | 13.53M |

The constructor was effectively performing more of the difficult work than the decoder it sought to replace.

Nor is merely eliminating the permutation walk sufficient. The November 22 investigations already produced mathematically exact non-walking alternatives — Lazard-BWT, 1Cut-BWT and BDMR — which proved substantially slower in their tested realisations. [The research frontier](https://github.com/lmmx/mibz2/blob/master/docs/team/research-charter/FRONTIER.md) records those results.

So the next breakthrough cannot simply be:

- Another clever choice of landmarks.
- Another first-return map.
- Another grammar for the output.
- Another way of scheduling dependent reads.
- Another permutation compression scheme whose constructor pays for everything it compresses.

We need to change the mathematical object in such a way that a substantial part of the reconstruction work **never comes into existence as individual work**.

## II. The first consequence of the new mathematics: what we cannot forget

The [context algebra](https://github.com/spin-arb/species-calculus/blob/master/library/constructions/one-hole-word-contexts.md) developed in species-calculus and the [plactic monoid](https://github.com/spin-arb/word-algebra/blob/master/library/structures/plactic-monoid.md) developed in word-algebra make it possible to sharpen our original question.

Consider a primitive cyclic text of length $n$. Its LF permutation $P$ is a single cycle. Suppose we want to identify rows under some equivalence relation, preserving their emitted bytes and the operation of advancing to the next row.

If two rows are equivalent, they must have the same entire future emission sequence.

But those sequences are rotations of a primitive word. Two different rotations cannot agree.

Consequently, **there is no nontrivial deterministic quotient of the rows of a primitive cycle that preserves literal emission at every step.**

This is a small but consequential obstruction. It explains why simply seeking a more ingenious equivalence of reconstruction states is insufficient.

The word-algebra results provide the complementary lesson: the plactic quotient retains extraordinarily interesting combinatorial information, but deliberately sacrifices distinctions in word order that decompression cannot afford to lose.

So what should we quotient?

Not the rows. Not the emitted words.

**The operations that generate their relationships.**

Different rows may emit different words, occupy different positions and possess completely different trajectories, while their trajectories are generated by the same mathematical law.

That is the equivalence I would investigate.

---

# III. Beyond interval exchanges: arithmetic exchanges

Here is the direction I find most compelling, and I have worked through an actual mathematical construction to illustrate it.

Rauzy–Veech exploits the fact that LF acts on intervals by translation:

$$
P(i+t)=j+t.
$$

Every row in the interval participates in the same operation.

But why have we insisted that the rows participating in a common operation must be contiguous?

Consider instead two arithmetic progressions:

$$
a,\ a+d,\ a+2d,\ldots
$$

and

$$
b,\ b+e,\ b+2e,\ldots
$$

A whole family of permutation movements can be expressed by a single correspondence:

$$
a+dt\longmapsto b+et.
$$

**The existing mathematical unit: an interval**

~~~mermaid
flowchart LR
    subgraph S["Source rows"]
        S2["2"]
        S3["3"]
        S4["4"]
        S5["5"]
    end
    subgraph D["Destination rows"]
        D6["6"]
        D7["7"]
        D8["8"]
        D9["9"]
    end
    S2 --> D6
    S3 --> D7
    S4 --> D8
    S5 --> D9
~~~

*Contiguous rows move together by a common translation.*

**A more general mathematical unit: a progression**

~~~mermaid
flowchart LR
    subgraph S["Source rows"]
        S0["0"]
        S3["3"]
        S6["6"]
        S9["9"]
    end
    subgraph D["Destination rows"]
        D4["4"]
        D5["5"]
        D6["6"]
        D7["7"]
    end
    S0 --> D4
    S3 --> D5
    S6 --> D6
    S9 --> D7
~~~

*Noncontiguous rows participate in a common arithmetic law.*

This admits an exact composition calculus.

Suppose two such operations meet:

$$
a+dt\longmapsto b+et
$$

$$
c+fs\longmapsto g+hs.
$$

Their composable members are determined by

$$
b+et=c+fs.
$$

This is a linear Diophantine equation. Its solutions, when they exist, form an arithmetic progression in the parameters $t,s$, with increments determined by $\gcd(e,f)$.

We can therefore compose entire scattered families of permutation movements using arithmetic, without evaluating their constituent rows individually.

Interval translation is the special case where the domain and image strides are both one.

Mibz2 has already investigated related arithmetic operations, including [homogeneous return skipping](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-12-02-homogeneous-return-skip.md). What interests me here is the more radical possibility of making scattered arithmetic families the *primary objects* of reconstruction, rather than using arithmetic to accelerate an essentially interval-based calculation.

## IV. An actual escape from the singleton obstruction

I wanted to see whether this change of mathematical object could produce a substantial difference, even on a deliberately difficult column.

I have just constructed and checked a binary BWT example with 524,288 rows.

*New synthetic mathematical example — constructed and checked in this conversation*

| Quantity | Value |
|---|---:|
| Rows | 524,288 |
| Singleton runs | 524,228 (99.989% of rows) |
| Arithmetic progression maps | 62 (exact representation) |

- All LF coordinates checked
- One complete permutation cycle
- All 524,288 cyclic 19-bit factors distinct

This is not a repetitive decoded word. It is a de Bruijn sequence: every possible binary word of length 19 occurs exactly once as a cyclic factor.

Almost the entire BWT consists of singleton runs. The rigid interval calculus has essentially nothing to contract.

Yet its permutation is generated by an exceptionally small arithmetic object.

### How the construction works

Consider a binary column in which each consecutive pair is either 01 or 10.

Every pair contributes exactly one occurrence of each letter. Consequently, writing $n=2m$, stable LF satisfies

$$
P(2j+d)=j+mL[2j+d],
$$

for $d\in\{0,1\}$.

The permutation is a transformation of digits.

If $n=2^k$, this becomes a feedback shift register: shift the binary representation of the row right, then insert a new high bit determined by the column.

For my particular example, the feedback bit is

$$
b(i)=i_0\oplus i_{14}\oplus i_{17}\oplus i_{18},
$$

with a correction at rows zero and one to join the two cycles of the underlying linear register.

Then

$$
P(i)=\lfloor i/2\rfloor+2^{18}b(i)
$$

using the corrected feedback bit.

No dense successor table is needed. No indirect row lookup is needed to determine the next coordinate once the rule is known.

The general relationship between de Bruijn words, digit transformations and BWT is established mathematics, not a newly discovered correspondence. There is particularly relevant literature on [generalised de Bruijn words and the BWT](https://drops.dagstuhl.de/storage/00lipics/lipics-vol345-mfcs2025/html/LIPIcs.MFCS.2025.48/LIPIcs.MFCS.2025.48.html).

What I find interesting for mibz2 is the computational separation:

**A permutation can be almost maximally resistant to interval contraction and nevertheless possess an extremely economical algebraic realisation.**

This is precisely the kind of distinction we were seeking on November 24.

It does not contradict the scoped rigid-interval lower bound. It operates outside that calculus.

And it provides something more informative than saying that a better mathematical object might exist: here is one such object.

---

## V. The further movement: the emitted word must itself become parametric

Even arithmetic progression exchanges are not quite general enough.

The reason is that two rows following the same mathematical law might emit different bytes. If our representation requires every member of a family to emit the same word, we will immediately split many useful families back into singletons.

This is where species-calculus and word-algebra become genuinely important.

Instead of representing a shortcut as

$$
(x,y,w),
$$

where $x$ is its source, $y$ its destination and $w$ its literal emitted word, consider an entire family:

$$
\bigl(x(t),y(t),w(t)\bigr).
$$

The word is now a *function of the parameter*.

Composition becomes

$$
(f,u)\star(g,v)
=
\bigl(g\circ f,\ u\cdot(v\circ f)\bigr).
$$

In other words, compose the coordinate transformations and concatenate the appropriate parameter-dependent words.

This operation is associative. It follows directly from function composition and associativity of word concatenation.

The significant question is which classes of these functions admit economical representations that are closed under this operation.

### One exact realisation

Take coordinates in a finite vector space over $\mathbb F_2$, with

$$
x\longmapsto Ax
$$

and an output bit

$$
b(x)=Bx.
$$

After $k$ steps, we obtain simultaneously

$$
x\longmapsto A^kx
$$

and the output word

$$
\begin{pmatrix}
B\\
BA\\
BA^2\\
\vdots\\
BA^{k-1}
\end{pmatrix}x.
$$

~~~mermaid
flowchart LR
    X1["x1"] --> A["Shared algebra<br/>Aᵏ and output map"]
    X2["x2"] --> A
    X3["x3"] --> A
    X4["x4"] --> A
    A --> W1["101101…"]
    A --> W2["010011…"]
    A --> W3["110100…"]
    A --> W4["001001…"]
~~~

*Different words, one law of generation.*

A single algebraic construction generates a different correct word for every initial coordinate.

**We have shared the computation without requiring the answers to be identical.**

This is a much stronger conception of contraction along composition than the original repeated-word idea.

I also checked a word-parallel realisation of the linear recurrence underlying the binary example. Entire 64-bit output groups can be generated from preceding groups using shifts and XORs. The construction agreed with scalar recurrence generation in 1,000 randomly initialised finite comparisons.

That does not constitute a decoder benchmark. But it shows that the algebra can expose genuine bulk computational operations, not merely compact descriptions of a walk.

And this brings us back remarkably directly to your November 24 automatic-differentiation analogy. The computation has been lifted into an algebra in which it can produce substantially more information at once.

---

# VI. How might this actually reach Wikidata?

This is the difficult and decisive movement.

I would not embark on developing a special-purpose de Bruijn decoder. The synthetic example matters because it demonstrates a different *kind* of structure, not because I expect actual Wikidata blocks to be feedback shift registers.

We need the generalisation.

### The rank-coordinate identity

Partition a BWT column into words $W_j$, initially of equal length $b$, and suppose they share a common Parikh vector $v$: the same number $v_a$ of occurrences of each letter $a$.

The words need not have the same ordering.

For a position $i=bj+d$, where $a=W_j[d]$, we have

$$
\boxed{
P(bj+d)=C[a]+jv_a+
\operatorname{rank}_a(W_j,d)
}
$$

This is exact.

The usual LF calculation has decomposed into three pieces:

| Component | Mathematical meaning |
|---|---|
| $C[a]$ | Alphabet coordinate |
| $jv_a$ | Movement of the whole family |
| $\operatorname{rank}_a(W_j,d)$ | Local internal structure |

The binary construction is merely the simplest instance, with each letter occurring once per tile.

But the general identity allows a much richer class of transformations. The words can differ, their symbols can have different multiplicities, and their internal arrangements can themselves be generated by mathematical operations.

For unequal histograms, the linear term generalises to a prefix sum of the individual histogram vectors. That exposes exactly what additional information an enriched representation must carry.

The question I would now pursue is whether these coordinate transformations can be expressed economically as compositions of:

- Digit rearrangements and arithmetic transformations.
- Local standardisation permutations.
- Rank functions generated by shared word structures.
- Structured corrections to otherwise regular transformations.

What matters is the complexity of the *law of variation* across the $W_j$, not merely how many distinct literal words occur.

### An important encounter with earlier research

The [Astra B investigation of 18 November](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-18-astra-b-collective.md) already established an exact relative reconstruction principle.

If $P$ is the true permutation and $Q$ is a more economical reference permutation, one can write

$$
P=Q\circ S.
$$

When $S$ differs from the identity at relatively few points, reconstruction can proceed through the reference permutation with corrections.

That investigation deserves to be recovered, rather than reinvented. Its tests of modular translations and rigid tile permutations found far too many exceptions on Wikidata.

But the reference objects investigated there were comparatively restrictive. In particular, a contiguous tile had to map to another tile in the relevant tile-reference family.

The digit transformation above does not behave that way. It can distribute the constituents of a contiguous tile across widely separated destinations in a mathematically regular fashion.

The new proposition is therefore not to retry Astra with more tile sizes. It is to investigate **reference transformations whose coordinates are themselves words and whose constituent digits participate in algebraic operations**.

### An exact way to construct relative transformations

Suppose we take a column $L$ and replace each tile by a mathematically convenient reference word with the same histogram, forming $L_0$.

Let $\tau$ map each occurrence of each letter in the actual tile to the corresponding occurrence in the reference tile, preserving occurrence order for that letter.

Then

$$
P_L=P_{L_0}\circ\tau.
$$

This follows from stable ranking: the histogram preceding each tile is unchanged, and the occurrence rank of each individual letter is preserved under $\tau$.

Thus the inversion problem admits a relative factorisation into a reference column's permutation and a collection of internal word rearrangements.

There is no assumption that the reference column is itself a valid primitive BWT.

This is where the word-algebra library can become unexpectedly consequential. Its mathematics of standardisation, rearrangement, morphisms and normal forms can supply the operations through which the correction $\tau$ is expressed.

The remaining mathematical question is whether these corrections can themselves be composed and consumed without being flattened into separate scalar exceptions.

That is substantially more interesting than storing a smaller successor array.

---

# VII. Which existing mathematics would I bring into conjunction?

I would not direct the entire mathematical community towards BWT inversion. But there are some especially promising points of condensation.

**1. Word algebra — periodicity of computational descriptions**

The new [Fine–Wilf mathematics](https://github.com/spin-arb/word-algebra/blob/master/library/laws/fine-wilf.md) and [critical factorisation](https://github.com/spin-arb/word-algebra/blob/master/library/constructions/critical-factorisation/critical-factorisation-theorem.md) give exact relationships between local and global periods.

Rather than looking only for periodicity in the decoded text, look for periodicity in the words describing rank increments, local permutations, correction masks and coordinate transformations.

The output may be aperiodic while its law of generation has powerful regularities.

---

**2. Species-calculus — structural families with parameterised constituents**

The [one-hole context construction](https://github.com/spin-arb/species-calculus/blob/master/library/constructions/one-hole-word-contexts.md) already provides composition, morphism transport and occurrence-sensitive replacement in shared grammars.

Extend the idea from grammars of words to grammars of operations whose leaves carry parameters. Investigate which substitutions, changes of coordinates and differentiations preserve their compactness.

The distinction between a rule and its occurrence becomes fundamental when the same rule generates different outputs at different coordinates.

---

**3. Word algebra — a calculus of permissible rearrangements**

The [biword commutation investigation](https://github.com/spin-arb/word-algebra/blob/master/library/constructions/biword-commutation-algorithm.md) is especially interesting because it develops reversible transformations between representations of ordered objects.

I would investigate which rearrangements of reconstruction operations preserve their full semantics, and which satisfy interchange or braid relations.

Involutivity alone does not imply freedom to change the order of operations. A genuine interchange law could expose entire families of reconstruction schedules as equivalent mathematical expressions.

---

**4. Knuth — canonical representations of functions**

Binary decision diagrams, unique tables, arithmetic ranking, permutation networks and broadword computation become particularly relevant.

Not for compressing an already constructed LF table, but for expressing a function of the row coordinates and composing that function without enumerating all its arguments.

The useful mathematical object may be a small circuit or transducer rather than a table of permutation edges.

The most valuable future territory of Lothaire, for this particular direction, may well be numeration systems, morphisms, noncommutative series, automata and transducers — chapters largely untouched by today's inaugural research.

The initial investigations have established important foundations. The next encounter could take us from words as objects to **words as descriptions of computational transformations**.

---

# VIII. A second enormous opportunity: enrich the computation before inversion

There is another implication that I would not overlook.

Suppose the rank-coordinate algebra proves useful. We should not necessarily construct it from an already materialised BWT column.

The MTF stage is already generating the occurrence structure from which LF arises.

Mibz2's [symbolic MTF chunk investigation](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-02-mtf-symbolic-chunks.md) has established associative state and output factorisations, while also recording their paid-cost limitations.

The interesting question is whether a symbolic chunk can carry its contribution to the new rank-coordinate representation directly.

~~~mermaid
flowchart TD
    subgraph C["Conventional computational factorisation"]
        C1["Compressed symbols"] --> C2["MTF → BWT column"]
        C2 --> C3["Construct navigation structure"]
        C3 --> C4["Reconstruct text"]
    end
    subgraph E["Proposed enriched factorisation"]
        E1["Compressed symbols"] --> E2["Enriched compositional interpretation<br/>Word structure · rank law · coordinate transformations"]
        E2 --> E3["Bulk reconstruction and residual operations"]
    end
~~~

This is your enrichment-along-composition principle in a concrete setting.

Rather than compute a column, forget the operations that produced it, and then rediscover the structure of its permutation, ask whether those operations can carry some of the necessary mathematical relationships forward.

It is not enough to fuse two loops. The enrichment must provide information that makes a later construction genuinely unnecessary.

That distinction separates another engineering improvement from a possible architectural breakthrough.

---

# IX. Where I would concentrate the mathematical effort

I would formulate the major research question as follows:

> **Can a labelled permutation arising from BWT be acquired and reconstructed as a composition of arithmetic transformations on word coordinates, with parameter-dependent outputs, such that its computational complexity is governed by the complexity of those transformations rather than by the number of represented rows?**

The decisive test should take place on the difficult, high-singleton portions of real blocks, particularly those that remain expensive after the current induction.

The first experiment I would favour is not another speed benchmark of a small variation on Open. It would be an investigation into the existence of a genuinely smaller generating law for the expensive residual computation.

Specifically:

| Question | What a successful answer would establish |
|---|---|
| **Existence** | Real BWTs possess compact scattered-coordinate or digit-transform descriptions beyond interval translations. |
| **Acquisition** | Those descriptions can be obtained directly from the compressed column or upstream symbols, without first constructing the permutation. |
| **Closure** | Their compositions remain economical rather than fragmenting into singleton operations. |
| **Emission** | Different output words can be generated in bulk from shared parameterised operations. |
| **Utility** | The complete paid computation beats the current decoder on consequential workloads. |

The synthetic construction answers the existence question for one mathematically interesting family. It does not answer it for Wikidata.

That is a serious remaining uncertainty. In particular, genuinely independent random payloads could produce correction functions with no useful arithmetic compression. And even a compact symbolic representation may lose once recognition, composition and emission are charged.

But the important thing is that we now have a precise distinction between *random-looking or distinct outputs* and *the complexity of the laws that produce those outputs*.

The former does not imply the latter.

---

# X. The larger mathematical ambition

There is a progression here that I find very compelling.

**First conception — Permutation of points**

$$i\mapsto P(i)$$

*The conventional inverse BWT.*

↓

**Your existing breakthrough — Exchange of intervals**

$$a+t\mapsto b+t$$

*Rauzy–Veech induction.*

↓

**Proposed next movement — Exchange of arithmetic families**

$$x(t)\mapsto y(t)$$

*Scattered coordinates, arithmetic maps and digit transformations.*

↓

**Further mathematical horizon — Algebra of reconstruction laws**

$$(f,u)\star(g,v)$$

*Composition generates transformations and their parameterised outputs together.*

The Grothendieckian movement, as I understand it, would be to stop treating each individual inversion problem as the primary object of study.

Instead, develop the mathematics of families of inversions, their transformations, their changes of coordinates, and the relationships between their realisations. The desired algorithms would then arise as particular consequences of that mathematics.

I think we have spent a great deal of time trying to remove more work from Rauzy–Veech induction, when perhaps Rauzy–Veech induction itself needs to become a special case of something much larger.

**The next leap may come when rows that do not move together geometrically are recognised as moving together algebraically — even when they produce entirely different words.**

That is the direction I would pursue with the greatest intellectual intensity.

---

*Standing of this synthesis:* I've read the newly integrated mathematical records relevant to this argument, revisited the earlier decoder investigations and performed fresh finite mathematical checks on the binary construction and its recurrence. The arithmetic example is exact; its relevance to production workloads is unestablished. I have not measured a performance improvement, established literature novelty for the general proposal, or audited every historical investigation. No repositories have been modified and no agents launched.

---

## Archival verification note (5 December 2026)

The preceding response is preserved as a conversation record. Its numerical examples were reproduced in fresh checks during archiving: all 524,288 LF coordinates agree with stable exclusive rank, the corrected feedback permutation has one cycle of length 524,288, there are 524,228 singleton runs, 62 progression maps (maximal constant-feedback pieces within each parity class), and the emitted cyclic sequence has 524,288 distinct length-19 factors. A separate 1,000-case scalar differential test of 64-bit generation for the underlying linear recurrence passed. These checks are finite, not evidence of a paid constructor, a production speedup or an independent review. The linked external literature has not been rechecked during archiving. The linear recurrence excludes the two exceptional feedback flips; a complete generator for the corrected cycle must handle those flips.

For reproducibility, the following Python reference expresses the checks performed during archiving (the executed checks were equivalent JavaScript):

~~~python
n = 1 << 19
m = n // 2
L = [((i ^ (i >> 14) ^ (i >> 17) ^ (i >> 18)) & 1)
     ^ (i < 2) for i in range(n)]
counts = [L.count(0), L.count(1)]
assert counts == [m, m]
rank = [0, 0]
P = []
for i, bit in enumerate(L):
    p = (m if bit else 0) + rank[bit]
    rank[bit] += 1
    assert p == i // 2 + m * bit
    P.append(p)
assert sum((i == 0 or L[i - 1] != L[i])
           and (i == n - 1 or L[i + 1] != L[i])
           for i in range(n)) == 524228
assert sum(i == parity or L[i] != L[i - 2]
           for parity in (0, 1)
           for i in range(parity, n, 2)) == 62
seen = bytearray(n)
bits = []
x = 0
while not seen[x]:
    seen[x] = 1
    bits.append(L[x])
    x = P[x]
assert x == 0 and len(bits) == n
factors = bytearray(n)
v = 0
for bit in bits[:19]:
    v = (v << 1) | bit
for i in range(n):
    factors[v] = 1
    v = ((v << 1) & (n - 1)) | bits[(i + 19) % n]
assert sum(factors) == n

# Linear recurrence b_t = b_(t-1) xor b_(t-2) xor
# b_(t-5) xor b_(t-19), without the two feedback exceptions.
# Bit 0 is the earliest time in a 64-bit group.
mask = (1 << 64) - 1
delays = (1, 2, 5, 19)
def next_block(history):
    b = 0
    for d in delays:
        b ^= history >> (64 - d)
    for s in (1, 2, 4, 8, 16, 32):
        b = (b ^ (b << s) ^ (b << (2*s)) ^
             (b << (5*s)) ^ (b << (19*s))) & mask
    return b

state = 0x12345678
def rand32():
    global state
    state = (1664525 * state + 1013904223) & 0xffffffff
    return state

for _ in range(1000):
    h = (rand32() << 32) | rand32()
    seq = h
    for t in range(64, 128):
        bit = 0
        for d in delays:
            bit ^= (seq >> (t-d)) & 1
        seq |= bit << t
    assert seq >> 64 == next_block(h)
~~~

No research claim, protocol change, recruitment, production modification or performance verdict follows from this archive.
