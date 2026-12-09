# 15:26 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`weighted_toehold_check.py`](../2026-12-08-routing-and-spelling/weighted_toehold_check.py)

---

**The toehold argument lifts to RLE1, but we have to distinguish transporting a relative value from recovering it backwards.** Synchronisation destroys information, so the sampling direction becomes important in a way that it was not for suffix-array offsets.

There are actually two lifts:

- A monoid-valued toehold for the relative evaluation of suffixes.
- A weighted toehold for the actual decoded-output coordinates of neighbouring rows.

The second is particularly promising. It leads to an exact sampling bound in terms of the BWT runs and the number of RLE1 count bytes, rather than the number of rows.

## **1. Relative values without inverses**

Start with our weighted two-track action

\\[ U\_{f,t}(V)\_j=V\_{f(j)}+t_j, \\]

where \\(V=(X,Y)\\), \\(f\in T_2\\), and \\(t\in\mathbb Z^2\\).

Suppose neighbouring rows carry payloads \\(V,W\\) and receive the same action.

Define their relative value by

\\[ \Delta=W-V. \\]

Then

\\[ \begin{aligned} \Delta'\_j &=U\_{f,t}(W)\_j-U\_{f,t}(V)\_j\\\ &=W\_{f(j)}-V\_{f(j)}. \end{aligned} \\]

Hence

\\[ \boxed{\Delta'\_j=\Delta\_{f(j)}.} \\]

**The additive cocycle cancels completely.** Only the finite selector action survives.

### **Transport of a relative length vector**

This proves your conjecture in a particularly strong form.

Along a chain of shared weighted actions, the relative vector can visit only

\\[ (u,v),\quad(v,u),\quad(u,u),\quad(v,v). \\]

Before synchronisation, the two differences can be arbitrary integers, but their subsequent evolution requires only a finite selector. After the first copy, the relative vector becomes diagonal, and **every subsequent shared action leaves it unchanged**.

That is the noninvertible counterpart of the usual group-valued relative invariant.

One small orientation correction: for a general noncommutative group acting by left multiplication, it is \\(g_x^{-1}g\_{x+1}\\) that is invariant, rather than \\(g\_{x+1}g_x^{-1}\\).

For RLE1, subtraction and selector transport give us the appropriate replacement for that quotient.

## **2. The adjacency-chain theorem**

Let the LF permutation be \\(P\\), and partition its rows into \\(b\\) intervals on which both of the following hold:

- \\(P\\) is a translation.
- The payload action is constant.

Consider the \\(n-1\\) neighbouring row pairs \\((x,x+1)\\).

Whenever both rows belong to the same interval, connect their pair to

\\[ (P(x),P(x)+1). \\]

LF preserves adjacency there, and the shared action transports their relative value.

Every vertex in this graph has at most one predecessor and one successor.

For a primitive block, cut the LF orbit at the primary index to avoid the wraparound of a linear suffix evaluation. The resulting adjacency graph has no cycles.

It has exactly \\(n-b\\) arcs and \\(n-1\\) vertices, so it consists of

\\[ \boxed{b-1\text{ disjoint chains}.} \\]

Here \\(b\\) includes any extra boundaries introduced by the primary-index cut.

Each adjacency chain needs one initial relative sample. Once a copy collapses the difference, the rest of that chain inherits a single scalar.

This is the precise structural lift of the differential suffix-array observation. The ordinary observation is that neighbouring suffix-array differences remain constant while LF preserves adjacency.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://koeppl.github.io\&sz=32)

koeppl.github.io



There is, however, one crucial change.

**We must sample at the beginning of the chain in the direction of the action.**

For ordinary suffix-array differences, either end works because the difference is invariant.

For our selector action,

\\[ (u,v)\mapsto(u,u) \\]

does not determine the previous \\(v\\). Sampling only at the terminal boundary can lose information that is needed earlier.

We can additionally store the first position at which each chain collapses, together with its resulting scalar difference. Every later query on that chain then needs no further evaluation of its selector product.

This gives \\(O(b)\\) samples and plateau descriptors, although retrieving a relative value before the plateau still requires acquiring the appropriate selector product.

For arbitrary BWT columns with multiple LF cycles, uncut adjacency cycles require separate treatment. The \\(b-1\\) chain statement assumes the primitive linearised case.

## **3. An unexpected simplification: the head-phase index is not necessary**

For the relative-value theorem, we can temporarily return to the five entering cases from #2774.

This is useful because we are storing **five values per sample**, not five counters per row.

Let \\(V_0,\ldots,V_4\\) be the emitted lengths of a nonempty suffix beginning with \\(b\\), for the five representative entering states.

When prepending \\(c\\), the new five-case vector is obtained by a selection and an addition:

\\[ V'\_j=V\_{f(j)}+t_j. \\]

The entire selector is determined by whether \\(c=b\\):

| Condition    | Selector \\(f\\)  |
| ------------ | ----------------- |
| \\(c=b\\)    | \\((1,2,3,4,0)\\) |
| \\(c\ne b\\) | \\((0,0,0,4,0)\\) |

In both cases,

\\[ t=(1,1,1,1,c). \\]

This follows immediately by processing the prepended byte in each of the five entering states and classifying the resulting state relative to the old first byte.

The same selector transports the exit-state vector.

Consequently, the relative length vector satisfies

\\[ \Delta'\_j=\Delta\_{f(j)} \\]

without needing the head-run phase at all.

The action is selected by the static row label

\\[ \boxed{(L[x],F[x]).} \\]

The common refinement of the BWT runs and first-column buckets has at most \\(r+q-1\\) intervals, where \\(q\\) is the number of occurring letters.

Including the primary cut, we therefore obtain \\(O(r+q)\\)**&#x20;relative suffix samples**.

There is a revealing trade-off here:

- The two-counter normal form minimises the carried numerical state.
- The five-case form simplifies the action interface.

Our previous minimisation theory predicted exactly this possibility. Enlarging the payload representation can shrink the geometry needed to select its actions.

For the five-case relative vector, the first different-letter prepend reduces the selector rank from five to at most two. Subsequent synchronisation reduces it to one.

Thus we can use the larger representation only for acquisition at the samples, without insisting on five independent counters throughout the computation.

## **4. A more direct theorem for decoded-output coordinates**

So far we have considered relative suffix evaluations. But I think there is a more useful object for your actual question.

Let \\(T\\) be the pre-RLE1 text, let \\(s_p\\) be the real decoder state immediately before byte \\(T[p]\\), and let \\(Z_p\\) be the number of bytes emitted before that position under the eager RLE1 convention.

For adjacent BWT rows representing text positions \\(p,q\\), define

\\[ \mathcal D(p,q) = (s_p,s_q,Z_q-Z_p). \\]

Suppose LF takes the pair to adjacent rows representing \\(p-1,q-1\\). The common preceding byte is

\\[ c=T[p-1]=T[q-1]. \\]

Now evaluate in the *text-forward* direction, from the earlier pair to the later pair.

If the RLE1 transition on byte \\(c\\) is

\\[ s\mapsto\delta_c(s), \\]

with emitted length \\(w_c(s)\\), the relative update is

\\[ \boxed{ (s,t,D)\mapsto \left( \delta_c(s), \delta_c(t), D+w_c(t)-w_c(s) \right). } \\]

This is a weighted automaton on pairs of decoder states.

Its diagonal is absorbing for the relative computation: whenever \\(s=t\\),

\\[ w_c(t)-w_c(s)=0 \\]

for every subsequent common byte.

Therefore, once the two decoder states synchronise, **the decoded-output distance between the two rows is permanently fixed** along their common context.

The two input positions may initially have different decoder states. After synchronisation, identical emitted lengths preserve their relative output offset.

This gives an exact toehold using ordinary BWT run boundaries, with no head-phase bands needed.

For any deterministic weighted transducer, the canonical starting point is this diagonal action on pairs of states. One can then minimise the relative automaton according to its observable weight differences.

For RLE1, the synchronising structure makes that relative automaton especially favourable.

### **A bound on the repair work**

Every three-byte word \\(abc\\) with \\(a\ne b\\) and \\(b\ne c\\) synchronises the RLE1 state automaton.

Thus, for every adjacency chain, we need only examine the common context until its two states merge.

If \\(B\\) is the number of chains and \\(R\\) is the number of equal adjacent byte pairs in the original linear text, the total number of byte transitions examined before synchronisation or chain termination is bounded by

\\[ \boxed{3B+2R.} \\]

To see this, charge the first three transitions of each chain directly. Every additional unsynchronised transition must have an equal adjacent pair among the preceding three processed bytes.

The left endpoints of the adjacency chains occupy disjoint text positions. Each equal adjacent pair can therefore receive at most two such charges.

There is a corresponding run-granular bound. After the first break, every fully traversed intermediate homogeneous run that postpones synchronisation must have length congruent to zero or four modulo five.

If \\(R_4\\) counts maximal text runs of length at least four, the number of homogeneous-run segments examined before synchronisation is at most

\\[ 3B+R_4. \\]

Exploiting this second bound requires a way to acquire those run segments without paying their full byte lengths.

## **5. The strongest result: a sparse weighted r-index**

There is an even simpler exact representation of the output coordinates.

For every input byte, define its actual emitted weight

\\[ e_p=Z\_{p+1}-Z_p. \\]

For RLE1,

\\[ e_p= \begin{cases} 1,&\text{literal byte},\\\ T[p],&\text{count byte}. \end{cases} \\]

Let \\(\zeta\\) be the number of positions whose weight differs from one.

Now refine the BWT runs by the label

\\[ \boxed{ \widehat L[x] = \bigl(L[x],e\_{\mathrm{SA}[x]-1}\bigr). } \\]

Again, treat the primary-index wraparound separately.

Two adjacent rows within a refined run have both the same preceding letter and the same preceding emitted weight.

Consequently,

\\[ \begin{aligned} Z\_{q-1}-Z\_{p-1} &=(Z_q-e\_{q-1})-(Z_p-e\_{p-1})\\\ &=Z_q-Z_p. \end{aligned} \\]

The scalar decoded-output difference is now exactly invariant under LF, just like the ordinary suffix-array difference.

Every non-unit-weight position can introduce at most two new run boundaries.

Hence the number of refined runs satisfies

\\[ \boxed{ \widehat r\le r+2\zeta+2, } \\]

where the last two account for a possible primary-index seam.

This establishes an exact weighted-coordinate sampling theorem.

> **Actual decoded-output offsets admit a constant-difference toehold representation using&#x20;**\\(O(r+\zeta)\\)**&#x20;samples.**

No RLE1 summary needs to be carried for the subsequent relative-offset queries.

### **The locating operation**

For each terminal adjacency boundary, store the sample

\\[ (p_0,q_0,Z\_{q_0}-Z\_{p_0}). \\]

Given a known text position \\(p\\) corresponding to a row that has a lexicographic successor, find the preceding sample \\(p_0\\) in text-coordinate order.

Because LF moves both positions backwards together until the sampled boundary,

\\[ q=p+(q_0-p_0). \\]

And because the refined run preserves emitted weights,

\\[ \boxed{ Z_q=Z_p+(Z\_{q_0}-Z\_{p_0}). } \\]

This is a direct weighted analogue of neighbouring-row location.

There is also an alternative implementation that does not require refining the BWT at all. Since

\\[ Z_p=p+\sum\_{i\<p}(e_i-1), \\]

an ordinary r-index supplying encoded-text positions can be combined with a sparse prefix-sum directory containing just the \\(\zeta\\) exceptional weights.

Both alternatives give exact output-coordinate queries. They have different acquisition and lookup costs.

## **6. Does the original&#x20;**\\(O(r+\text{bands})\\)**&#x20;conjecture hold?**

Not universally, if we require each row to inherit an unchanged scalar difference from its sample.

I constructed a counterfamily in which:

- The number of BWT runs is constant.
- The number of static head-action bands is constant.
- The number of changes in relative decoded-output offsets grows linearly.

Take

\\[ T_k=(a^4b^4c^4)^{2k}d, \\]

with numeric byte values \\(a=2,b=3,c=4,d=5\\).

These are valid RLE1-encoded texts. Across runs of four equal bytes, the decoder alternates between consuming the first byte as a count and consuming it as a literal. There are three runs per repeated period, so successive periods have opposite states at corresponding positions.

The unique final byte makes the text primitive.

Rows corresponding to successive occurrences of the same periodic context can therefore remain adjacent under LF while having different emitted weights.

The BWT runs remain bounded: away from the unique marker, the first twelve bytes identify one of twelve periodic contexts, and rows sharing such a context have the same preceding letter, apart from the seam.

The head-run lengths are also bounded by four.

But at the first byte of each homogeneous run, the alternating count role causes relative-offset changes between neighbouring occurrences. There are linearly many such occurrences.

I verified this on increasing members of the family.

### **Constant BWT geometry, growing weighted geometry**

| Input bytes | BWT runs | Action bands | Weighted samples |
| ----------- | -------- | ------------ | ---------------- |
| 25          | 7        | 17           | 10               |
| 49          | 7        | 17           | 16               |
| 97          | 7        | 17           | 28               |
| 193         | 7        | 17           | 52               |
| 385         | 7        | 17           | 100              |
| 769         | 7        | 17           | 196              |
| 1,537       | 7        | 17           | 388              |
| 3,073       | 7        | 17           | 772              |

Weighted samplesAction bandsBWT runs

02505007501K258251,6252,4253073

The weighted sample count is for constant-difference inheritance. The counterfamily does not rule out a more compact index that evaluates the alternating phase algebraically.

This is a particularly instructive obstruction.

The geometry of the action remains simple, exactly as you proposed. But a group-like phase can persist through the repeated runs and continue changing the actual output-coordinate difference.

So there are two alternatives:

- \\(O(r+\text{bands})\\) samples, with an additional relative action to evaluate.
- \\(O(r+\zeta)\\) samples, with constant scalar inheritance.

Neither dominates the other universally.

## **7. What happens on our synthetic Wikidata fixture?**

I reran the 27,621-byte JSON fixture through both constructions.

### **Relative-output toehold census**

Same synthetic fixture as the preceding head-phase and spelling experiments

BWT runs

# **12,617**

Ordinary boundary samples

# **12,616**

Non-sampled adjacent pairs

# **15,004**

Additional weighted samples

# **0**

Non-sampled pairs after synchronisation

**14,933 / 15,004**

99.53% lie on a synchronised relative-offset plateau.

Total transitions examined before synchronisation or termination

**1,320**

Maximum transitions examined on any chain

**2**

Every one of the 15,004 non-sampled neighbouring pairs inherited its exact decoded-output difference from an ordinary BWT boundary sample. Even the unsynchronised pairs happened to have equal emitted weights throughout their common contexts.

The independent five-track suffix-relative construction gave:

| Quantity                                           | Count  |
| -------------------------------------------------- | ------ |
| Adjacent suffix pairs                              | 27,620 |
| Initial relative samples                           | 12,618 |
| Non-sampled pairs                                  | 15,002 |
| Pairs reached after selector rank collapsed to one | 13,674 |
| Maximum distinct relative vectors on any chain     | 3      |

The fixture contains only one non-unit-weight byte, so the weighted-offset result should not be extrapolated to more RLE-heavy material.

Nevertheless, the mechanisms are exact. I also checked the ordinary and weighted toehold constructions on 5,325 exhaustive texts and 2,000 random run-heavy texts, with 220,034 direct row-pair queries, as well as 60,000 shared selector updates. The five-track suffix construction received a separate 873-word exhaustive check.

All assertions passed.

Reference checker — weighted toehold and relative cocycles⁠

## **8. The important acquisition qualification**

The sampling theorems establish a representation of decoded-output coordinates. They do not establish that we can construct that representation cheaply from a compressed block.

The samples in my checker were extracted from fully evaluated reference texts.

That leaves two distinct computational questions:

| Question                                                                                                 | Standing                         |
| -------------------------------------------------------------------------------------------------------- | -------------------------------- |
| Can a compact collection of samples represent relative decoded-output coordinates?                       | Proved, within the stated bounds |
| Can the samples and exceptional weights be acquired without performing the original expensive traversal? | Open                             |

Similarly, the suffix-relative theorem assumes a coherent payload field over LF with a suitable seam. An arbitrary sparse excursion wavefront can have different origins and depths; its neighbouring active pieces need not be neighbouring physical BWT rows.

These qualifications are important because they identify exactly where the next mathematical invention would have to occur.

## **9. What I think we have discovered**

We now have three versions of the toehold principle.

**Invariant toehold**

Ordinary suffix-array offsets preserve their difference under a shared translation.

**Equivariant toehold**

Relative weighted payloads transform by a common finite selector. Additive information cancels.

**Synchronising toehold**

A rank-reducing action collapses the relative payload to an invariant scalar, which can be inherited for the remainder of an adjacency chain.

Your intuition about the synchronising monoid was therefore correct. It provides something genuinely different from invertibility: **a relative quantity that eventually ceases to require transport at all.**

And the sparse-weight construction shows that there is another route to exactly the same computational consequence. Instead of carrying the automaton action until it synchronises, we can represent only the exceptional events where its scalar output weight differs from the ordinary translation.

I would particularly like to preserve that equivalence in the synthesis.

One representation retains the algebraic action. The other retains only its observable defects.

Both aim at the same object: decoded-output coordinates available structurally rather than discovered by a dependent traversal.

No repository changes, workstation timing or primary-corpus measurements in this turn. The new checker establishes the identities and the synthetic sampling counts, not the cost of acquiring the samples.

**This is a substantial extension of the toehold idea: from relative positions in a text to relative positions in the output of a transducer.**


---

## Figures

![Adjacency chains: (u,v) –swap→ (v,u) –copy→ (v,v) –keep→ (v,v), sample at the start, constant plateau after the copy; second chain (s,t)→(s,t)→(t,s).](figures/1526-1.jpg)

*Adjacency chains: (u,v) –swap→ (v,u) –copy→ (v,v) –keep→ (v,v), sample at the start, constant plateau after the copy; second chain (s,t)→(s,t)→(t,s).*

![Transport of a relative length vector: keep (u,v), swap (v,u), copy (u,u) — the last invariant under all further selectors.](figures/1526-2.jpg)

*Transport of a relative length vector: keep (u,v), swap (v,u), copy (u,u) — the last invariant under all further selectors.*

![Common text-forward context: states s and t synchronise, after which D changes no further.](figures/1526-3.jpg)

*Common text-forward context: states s and t synchronise, after which D changes no further.*
