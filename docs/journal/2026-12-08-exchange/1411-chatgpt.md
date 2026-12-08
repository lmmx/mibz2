# 14:11 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`convex_fragmentation_check.py`](../2026-12-08-routing-and-spelling/convex_fragmentation_check.py)

---

I think there is a substantially stronger result hiding in Claude's conjecture. We can go beyond proving the fragmentation dichotomy and actually **characterise the finite evaluations whose geometrical complexity remains bounded**, directly from their transition structure.

The characterisation also answers a question from our earlier discussion about changing the alphabet order: in some cases, the choice of order can rescue an evaluation's geometry; in others, no alphabet order can do so.

I've derived the theorem and checked it against an independent adjacent-pair automaton construction on 20,492 finite transition tables.

## **1. First, the pumping dichotomy is true — with an important distinction**

Let

\\[ \varphi:A^\*\longrightarrow M \\]

be a finite monoid evaluation, and let \\(\chi\_\varphi\\) denote its maximal lexicographically convex monochromatic components.

For a finite sorted family \\(F\\), write \\(G\_\varphi(F)\\) for its number of maximal consecutive regions of equal evaluation.

Then we have the exact identity

\\[ \boxed{ |\chi\_\varphi| = \sup\_{F\subseteq A^\*,\ F\text{ finite}} G\_\varphi(F). } \\]

The equality allows infinity.

The easy inequality follows because deleting words cannot increase the number of runs beyond the number of convex components in the entire domain.

For the converse, choose representatives of any \\(n\\) distinct convex components in increasing order. Where consecutive representatives have the same evaluation, their belonging to distinct components guarantees an intervening word with a different evaluation. Insert such witnesses.

This produces a finite sorted sequence with at least \\(n\\) runs. Selecting one representative from each of \\(n\\) successive runs gives exactly \\(n\\) words and \\(n\\) runs.

**Therefore, if the convex refinement is infinite, arbitrarily large families exist in which every adjacent pair has different evaluations.**

Since the number of semantic values is bounded by \\(|M|\\),

\\[ \Gamma\_\varphi(F)\geq \frac{n}{|M|}. \\]

The bounded-or-linear dichotomy is consequently true for worst-case selected families. In fact, it is an order-theoretic result and does not require finiteness of the monoid, except for the corresponding lower bound on \\(\Gamma\\).

But there is an important qualification: it does not hold for the growth of fragmentation on complete floors.

### **A genuine intermediate-growth example**

Take the three-element monoid

\\[ M=\\{0,1,2\\},\qquad x\star y=\min(2,x+y), \\]

and define

\\[ \varphi(w)=\min(2,\\#\_1(w)) \\]

on binary words.

On the complete floor \\(A^d\\), ordered lexicographically, the words containing exactly one `1` occur at binary ranks

\\[ 1,2,4,8,\ldots,2^{d-1}. \\]

They become increasingly sparse.

### **Fragmentation on the complete length-four floor**

Green denotes exactly one occurrence of 1. Purple denotes two or more.

The exact run count for \\(d\geq2\\) is

\\[ G\_\varphi(A^d)=2d-1. \\]

Writing \\(n=2^d\\), we obtain

\\[ \boxed{G\_\varphi(A^d)=\Theta(\log n).} \\]

Words in complete floorEvaluation runs

0701402102802345678

More generally, counting occurrences up to a fixed saturation threshold \\(t\\) gives complete-floor fragmentation of order \\(d^{t-1}\\), or \\((\log n)^{t-1}\\).

So the dichotomy depends on what we count.

| Domain                       | Possible fragmentation                        |
| ---------------------------- | --------------------------------------------- |
| Worst-case selected families | Bounded or linear                             |
| Complete equal-length floors | Bounded, intermediate or linear               |
| Actual BWT excursion floors  | Depends on the histories realised by the text |

This matters for mibz2. A worst-case obstruction establishes what an evaluator cannot guarantee. It does not establish how frequently that obstruction occurs in Wikidata.

## **2. A structural theorem for bounded fragmentation**

This is the result I find most interesting from this turn.

We can decide global boundedness without constructing the convex refinement itself.

Let \\(S=\operatorname{im}\varphi\\). Consider its **ordered right Cayley graph**:

\\[ p\xrightarrow{a}p\varphi(a). \\]

Although our wavefront acquires histories by prepending, the right Cayley graph describes how their text-forward lexicographic trie is organised. That distinction between the acquisition action and the geometry-defining action is fundamental.

Call a state \\(p\\) absorbing on the right when

\\[ p\varphi(a)=p \qquad\text{for every }a\in A. \\]

### **Theorem — bounded global convex refinement**

Assume the alphabet is finite, nonempty and totally ordered.

The convex refinement \\(\chi\_\varphi\\) is finite **if and only if** the following two conditions hold:

1. The right Cayley graph has no directed cycle visiting distinct states.
2. Every nonabsorbing state with a self-loop has exactly one self-loop letter, namely the smallest alphabet letter. Every other letter sends that state to the same absorbing state.

In other words, after removing absorbing states, the only permitted recurrent structure is this:

The unique permitted form of a nonabsorbing recurrent state in an evaluation with finite global convex refinement.

### **Proof of necessity**

There are three possible ways to violate the conditions.

**Obstruction A: a cycle through distinct states.**

Suppose \\(p\\) reaches \\(q\ne p\\), which subsequently returns to \\(p\\).

Choose words \\(u,v\\) witnessing those transitions and a prefix \\(x\\) reaching \\(p\\). The nested prefixes

\\[ x,\ xu,\ xuv,\ xuvu,\ xuvuv,\ldots \\]

are strictly increasing in lexicographic order.

Their evaluations alternate between \\(p\\) and \\(q\\). Repeating the cycle pumps arbitrarily many runs.

**Obstruction B: a self-loop on a nonminimal letter.**

Suppose \\(p\\) is nonabsorbing and has a self-loop on \\(a\\), with some smaller letter \\(c\<a\\).

Because \\(p\\) is nonabsorbing, there exists a continuation \\(z\\), possibly empty, such that

\\[ p\varphi(cz)\ne p. \\]

If \\(c\\) itself leaves \\(p\\), take the empty continuation. Otherwise choose a continuation that leaves \\(p\\).

For a prefix \\(x\\) reaching \\(p\\), consider

\\[ xa^j\<xa^jcz\<xa^{j+1}. \\]

The outer words have evaluation \\(p\\), and the intervening word has a different evaluation.

Thus every repetition of the loop supplies another interruption of the \\(p\\)-class.

**Obstruction C: the loop's exit branches have more than one colour.**

The only remaining possibility is a unique self-loop on the minimum letter \\(a\\).

Consider all continuations that leave this loop, beginning with a letter greater than \\(a\\). Call their ordered family \\(E\\).

The full lexicographic subtree contains copies of \\(E\\) below

\\[ x,\ xa,\ xaa,\ xaaa,\ldots \\]

in disjoint intervals. If \\(E\\) contains two different evaluation values, every copy contains a colour change.

We can therefore pump arbitrarily many changes by taking sufficiently many copies.

Consequently \\(E\\) must be monochromatic. This says exactly that every other letter sends \\(p\\) to a common absorbing state \\(q\\).

### **Proof of sufficiency**

Absorbing states generate monochromatic subtrees.

Every permitted nonabsorbing loop state generates exactly two consecutive components: the words that never leave the minimum-letter loop, followed by the words that eventually exit to its common absorbing state.

An infinite subtree with only two geometrical components.

All remaining states are transient. Their subtrees are finite ordered concatenations of subtrees associated with later states in an acyclic graph.

Induction on this graph proves that each has finitely many convex components. In particular, the identity state does. ∎

## **3. Computing the exact number of convex components**

The theorem provides more than a decision procedure.

When the conditions hold, we can calculate \\(|\chi\_\varphi|\\) directly by dynamic programming over the transient states.

For each state \\(p\\), retain:

- the number of convex components \\(g(p)\\);
- the last evaluation \\(e(p)\\) in its compressed sequence of components.

The first evaluation is always \\(p\\), because the empty continuation comes first.

For an absorbing state,

\\[ g(p)=1,\qquad e(p)=p. \\]

For a permitted loop with absorbing exit \\(q\\),

\\[ g(p)=2,\qquad e(p)=q. \\]

For a transient state with ordered successors \\(p_1,\ldots,p_k\\), concatenate the singleton colour \\(p\\) with its children's compressed sequences. Subtract one whenever adjacent boundary colours agree:

\\[ \begin{aligned} g(p)={}&1+\sum\_{i=1}^{k}g(p_i) -[p=p_1]\\\ &-\sum\_{i=1}^{k-1}[e(p_i)=p\_{i+1}]. \end{aligned} \\]

And \\(e(p)=e(p_k)\\).

The answer is \\(g(1_M)\\).

This requires only a linear number of graph operations and integer arithmetic operations in the size of the transition table. It does not require enumerating the words or the potentially enormous convex refinement.

If \\(s=|S|\\) and \\(k=|A|\\), a coarse explicit bound in the finite case is

\\[ |\chi\_\varphi| \leq 2\sum\_{j=0}^{s-1}k^j. \\]

The ordered generators must be supplied alongside the abstract monoid. The multiplication table alone does not determine the answer.

### **Independent computational verification**

I implemented the structural criterion and compared it with the independent adjacent-pair counting automaton from our earlier discussion.

### **Exhaustive ordered transition-table verification**

| States | Letters | Bounded | Unbounded |
| ------ | ------- | ------- | --------- |
| 2      | 2       | 6       | 10        |
| 2      | 3       | 10      | 54        |
| 3      | 2       | 131     | 598       |
| 3      | 3       | 871     | 18,812    |

Transition tables checked

# **20,492**

Disagreements

# **0**

All states carry distinct evaluation colours; only reachable states are considered. This includes arbitrary finite deterministic transition tables, not merely Cayley graphs of monoids.

Download the standalone fragmentation checker⁠

The theorem actually holds at this more general automata level. The monoid setting supplies a particularly natural instance.

## **4. A new answer to the freedom-of-order question**

The structural theorem has an immediate corollary.

**When does there exist an alphabet order under which global fragmentation becomes bounded?**

The following conditions are necessary and sufficient:

- There are no cycles through distinct reachable states.
- Every nonabsorbing self-loop state has a unique looping letter, with every other letter leading to one common absorbing state.
- All such nonabsorbing self-loop states have the **same looping letter**.

Choose that common letter to be the alphabet minimum.

If different recurrent states require different letters to be minimal, no global alphabet permutation can rescue the geometry.

This gives a distinction we did not previously have:

**Intrinsic algebraic obstruction**

A cycle through distinct evaluation states. No alphabet order removes it.

**Order-dependent obstruction**

A recurrent state whose looping letter is not minimal. Potentially removable by reordering.

**Incompatible order requirements**

Different recurrent states demand different minimum letters. Individually repairable, but not simultaneously.

The Boolean OR example belongs to the second category. The neutral letter must be minimal.

This corollary concerns a single alphabet order on the entire free monoid, not arbitrary per-node permutations or the physically restricted bucket permutations of P1. Those remain different optimisation problems.

Nevertheless, we now have an exact algebraic explanation of why changing the geometry sometimes helps and sometimes cannot help.

## **5. The tail monoid: what freezes, and what the algebra forces**

I agree with Claude's observation about the reversal of temporal and geometrical importance.

The tail of the text-forward history is the oldest acquired information. Lexicographic order, however, gives that information the least priority.

That is exactly why something can be cheap to retain on a lineage yet expensive to recover by regrouping the current floor.

There is, however, a distinction between the special RLE1 construction and an arbitrary finite monoid.

For the RLE1 selectors, the four-element transformation monoid is indeed

\\[ T_2=\\{\mathrm{id},\mathrm{swap},c_0,c_1\\}. \\]

Its structure is especially favourable.

In the selector-pair action, once the two tracks coincide, no subsequent keep, swap or copy operation can separate them.

Thus the common exit can genuinely become immutable lineage information.

For a general finite monoid, entering its minimal ideal does not imply this degree of freezing. As we established previously, under prepending the canonical invariant in the minimal ideal is its Green \\(\mathcal L\\)-class.

The other coordinates may remain active.

I would therefore formulate the general principle as follows:

**A minimal ideal separates information that has become invariant under further acquisition from information that remains subject to an algebraic action.**

That is stronger and more precise than saying that everything except the group component freezes.

For an arbitrary Rees matrix representation, even the information needed to evaluate the interaction between an old suffix and a new head may depend on the sandwich matrix. It is not determined solely by the sizes of the Green classes.

## **6. Is the builder's representation forced?**

Here I think we can now give Claude's conjecture a qualified positive answer.

There are two canonical constructions, but they come from different mathematical structures.

| Canonical construction                | Determined by                            |
| ------------------------------------- | ---------------------------------------- |
| Convex refinement \\(\chi\_\varphi\\) | Evaluation and chosen order              |
| Frozen minimal-ideal coordinate       | Multiplication and acquisition direction |

Krohn–Rhodes theory concerns the second sort of structure. It decomposes finite transformation systems into interacting group and reset components.

The convex refinement concerns an additional structure: order.

A useful combined object might therefore be an **ordered transformation system equipped with persistent lineage coordinates**.

The algebra identifies which coordinates can become persistent. The geometry identifies which active coordinates can be shared over intervals.

Neither alone specifies the most economical physical representation.

But together they explain why the representation we have been developing arises so naturally.

It is not arbitrary that RLE1's frozen exit information belongs on the lineage while newer distinctions are exposed through the ordered wavefront. That follows from the interaction between its algebra and its acquisition order.

The particular bit packing, record layout and decision about when to materialise remain implementation choices.

## **7. The Wheeler-language connection**

Claude is right about the connection, and the literature supports it.

Alanko, D'Agostino, Policriti and Prezza characterise Wheeler languages using a convex refinement of Myhill–Nerode equivalence in colexicographic order. The standard construction also imposes input consistency: equivalent nonempty prefixes must end in the same letter.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://ricerca.unityfvg.it\&sz=32)

ricerca.unityfvg.it+1



Reversing our histories turns lexicographic order into precisely that colexicographic setting.

Our structural theorem can be viewed as a particularly transparent special case for a complete ordered transition system in which every reachable state is a separately observable evaluation.

It is not a replacement for the general Wheeler-language recognition theorem. A language observes acceptance through residual equivalence and has its own prefix domain, whereas our evaluation observes a monoid value on every word.

That difference explains why the theorem here can have such a simple description in terms of the Cayley graph.

I think this would make excellent foundational material for the new automata-theory repository: it connects ordered automata, syntactic congruences, persistent state and the computational geometry of word evaluations.

## **8. The SCS reservation is resolved**

The exact restricted hardness result exists.

Aurélie Lagoutte and Sébastien Tavenas, in *The complexity of Shortest Common Supersequence for inputs with no identical consecutive letters*, establish NP-completeness of Modified SCS on a three-letter alphabet.

Their **Corollary 6** covers inputs with both of these restrictions:

- No input word contains consecutive identical letters.
- No input word begins with a designated alphabet letter.

The second restriction is stronger than anything our reduction needs. The identity inclusion into our version therefore establishes its hardness. I checked the statement directly in the paper, including the final corollary.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://arxiv.org\&sz=32)

arxiv.org+1



[Original paper, arXiv:1309.0422](https://arxiv.org/abs/1309.0422?utm_source=chatgpt.com)

As before, this hardness concerns an unbounded routing alphabet in the general problem. It is not a complexity lower bound for optimising a particular 256-byte-alphabet decoder.

## **9. Where I think this takes the synthesis**

We have discovered a rather satisfying separation between two algebraic actions.

**Right multiplication**

Organises the lexicographic trie.

Determines bounded or unbounded geometrical fragmentation.

**Left multiplication**

Models the actual acquisition of older histories by prepending new letters.

Determines which lineage information becomes invariant.

**Geometry-aware collective evaluation**

Represent active distinctions through ordered regions; retain persistent distinctions on lineages.

This is a meaningful advance over our earlier formulation of the algebra of forgetting.

Originally, we asked which distinctions could be forgotten. Now we can ask which distinctions become invariant under acquisition, which remain active, and which of those active distinctions admit bounded geometrical complexity.

**The two-sided algebra of the monoid governs two different computational resources.**

That is a particularly promising foundation for the automata-theory repository, independently of the immediate fate of the wavefront builder.

The new structural theorem is proved above and computationally checked against an independent decision procedure. I have not established its novelty against the entire ordered-automata literature, tested its distribution on real Wikidata floors or changed any repository in this turn.

I would preserve this result as mathematics in its own right. The decoder has led us to the question, but the question is now considerably more general than decompression.
