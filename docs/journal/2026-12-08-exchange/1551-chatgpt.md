# 15:51 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026 (sent as two consecutive attachments, joined here). Mathematics in `\(…\)` is as the sender wrote it.*

Reference checker: [`pair_cycle_toehold_check.py`](../2026-12-08-routing-and-spelling/pair_cycle_toehold_check.py) (copied from ChatGPT's branch `journal/weighted-toehold-pair-cycles`, commit 73371c28, PR #2891)

---

**The dichotomy is exact, but “reachable pair” needs a stronger definition.** The two states must be capable of occurring in the *same execution* of the transducer, not merely reachable individually.

With that correction, I can prove both directions, including a constructive converse that produces genuine primitive cyclic BWTs with bounded \\(r\\) and linear weighted excess.

There is also an exact Green-theoretic characterisation of the bad cycles. It involves idempotents fixing distinguishable pairs of states, rather than the presence of nontrivial maximal subgroups alone.

## **1. The comparable-pair theorem**

Let a deterministic weighted transducer have finite state set \\(Q\\), initial state \\(s_0\\), transition function \\(\delta\\), and integer emission weights \\(w(s,a)\\).

Write \\(s\leadsto t\\) when some word takes state \\(s\\) to state \\(t\\).

Define the set of **comparable pairs**

\\[ P=\\{(s,t):s_0\leadsto s,\ s_0\leadsto t,\        s\leadsto t\ \text{or}\ t\leadsto s\\}. \\]

A pair of states actually encountered at two positions in one text necessarily belongs to \\(P\\). The earlier position supplies a continuation taking its state to the later one.

Construct the synchronous pair graph on \\(P\\), retaining transitions whose endpoints both belong to \\(P\\):

\\[ (s,t)\xrightarrow{a} (\delta(s,a),\delta(t,a)). \\]

Mark an edge when

\\[ w(s,a)\ne w(t,a). \\]

Call a directed cycle containing a marked edge a *bad cycle*.

### **Theorem — weighted toehold excess dichotomy**

For a fixed deterministic weighted transducer over an alphabet of at least two letters:

- If the comparable-pair graph has no bad cycle, then\
  \\[\
  \widehat r-r=O(r)\
  \\]\
  uniformly over all primitive cyclic texts, with a constant depending only on the transducer.
- If it has a bad cycle, there exists a family of primitive cyclic texts, using the original alphabet, for which\
  \\[\
  r=O(1),\qquad \widehat r-r=\Theta(n).\
  \\]

The primary-index seam can change the excess by at most two boundaries.

These statements concern the raw weighted-run refinement, or equivalently constant-difference inheritance along LF adjacency chains. They do not impose a lower bound on more expressive indexes capable of evaluating recurrent phases algebraically.

### **Why comparability matters**

Consider a transducer whose initial state branches into two absorbing states A and B. A emits weight one forever, while B emits weight two forever.

A and B are individually reachable and form a bad self-loop in the unrestricted pair graph. But no single execution visits both.

The unrestricted product automaton predicts an obstruction that cannot be realised in one text.

Every real execution has constant weights after its initial branch. Its weighted excess is bounded.

This is why the comparable-pair restriction is essential to the exact theorem.

## **2. The bounded direction**

Your proposed proof becomes particularly clean using our adjacency chains.

Cut the LF adjacency graph at the primary-index seam. Its text-forward chains number at most \\(r+1\\).

Each chain traces a path in the comparable-pair graph. An additional weighted boundary occurs precisely when that path traverses a marked edge.

If no directed cycle contains a marked edge, every marked edge must leave its strongly connected component.

Consequently, along any chain, the number of marked edges is bounded by the maximum marked-edge weight of a path in the condensation DAG.

Call that maximum \\(C\\).

Then the stronger quantitative statement is

\\[ \boxed{ \widehat r-r\le C(r+1)+2. } \\]

The constant \\(C\\) is computable directly from the transducer.

It measures the number of **observable defective transitions** before the relative action becomes harmless. It need not bound the total time before synchronisation.

An off-diagonal pair can persist forever without causing a single additional weighted sample.

## **3. The difficult direction: constructing a genuine BWT witness**

The existence of a bad cycle in an abstract pair automaton is not quite sufficient as a proof. We must realise it in a text where the two histories actually occur, and where their weights are geometrically interleaved.

I found a construction that does this without extending the alphabet.

Rotate a bad cycle so that it begins with a marked transition. Let its label be \\(u\\), its starting pair be \\((s,t)\\), and its first letter be \\(a\\).

Thus

\\[ \delta(s,u)=s,\qquad \delta(t,u)=t, \\]

but

\\[ w(s,a)\ne w(t,a). \\]

By comparability, after exchanging \\(s,t\\) if necessary, choose:

- An access word \\(\alpha\\) taking the initial state to \\(s\\).
- A bridge word \\(v\\) taking \\(s\\) to \\(t\\).

Let \\(z\\) be the primitive root of \\(u\\), so \\(u=z^m\\).

There are two cases.

### **Case A: the bridge is not a power of the primitive root**

Construct

\\[ T_K=\alpha\\,u^K\\,v\\,u^K\\,v\\,z^2\\,\beta, \\]

where \\(\beta\\) is a fixed marker ensuring primitivity.

Two periodic regions share the same text geometry but carry different decoder states. The repeated bridge makes the corresponding row intervals interleave.

The first long region is entered in \\(s\\), and the second in \\(t\\). Because \\(u\\) fixes both states, their weights on the first byte differ at every corresponding lap.

Since \\(v\\) is not a power of \\(z\\), the infinite continuations

\\[ vz^\infty,\qquad z^\infty \\]

differ at some finite position.

The two repeated regions have the same first discrepancy from the periodic continuation at their respective bridges. Consequently, corresponding rows at different distances from those bridges occupy disjoint lexicographic hulls.

Each of the \\(K-1\\) interior laps therefore supplies a disjoint row interval whose endpoints have different weights.

Every such interval must contain a weighted boundary. At most \\(r-1\\) of them can be accounted for by ordinary BWT run boundaries.

Hence

\\[ \widehat r-r\ge K-r-O(1). \\]

### **Case B: the bridge is a power of the primitive root**

If \\(v=z^j\\), the states \\(s,t\\) occur at different phases of the same periodic orbit under \\(z\\).

Their differing weights imply that the weight sequence across successive laps of \\(z\\) is nonconstant.

Now only one long periodic region is needed:

\\[ T_K=\alpha z^K c\beta, \\]

where \\(c\\) differs from the first letter of \\(z\\).

For each fixed within-period position, the corresponding rotations sort monotonically by their remaining distance to the seam.

The nonconstant periodic weight sequence consequently produces \\(\Omega(K)\\) weighted boundaries.

### **Why both constructions have bounded BWT runs**

Away from the fixed seams, the first \\(|z|\\) letters of a rotation identify its periodic phase. Rows of the same phase have the same preceding letter.

There are at most \\(|z|\\) such periodic groups, plus a bounded number of exceptional rows near the seams.

Thus \\(r=O(1)\\).

To guarantee primitivity over the original alphabet, choose a letter whose run lengths in \\(z^\infty\\) are bounded, and append one uniquely longer run of that letter, flanked by another letter. This marker has constant length independent of \\(K\\), and the resulting cyclic text cannot have a nontrivial period.

Since \\(n=\Theta(K)\\), both cases give

\\[ \boxed{r=O(1),\qquad\widehat r-r=\Theta(n).} \\]

That completes the converse.

## **4. The exact Green-theoretic obstruction**

This is where your question about idempotents has a particularly elegant answer.

Let \\(M\\) be the marked transition monoid of the transducer, using the right-action convention

\\[ s\cdot(ab)=(s\cdot a)\cdot b. \\]

Then the bad-cycle criterion has the following equivalent algebraic form.

> **There is a bad cycle if and only if there exist a letter&#x20;**\\(a\\)**, a reachable comparable pair&#x20;**\\(s,t\\)**&#x20;with unequal&#x20;**\\(a\\)**-weights, and an idempotent**
>
> \\[\
> \boxed\\[ \boxed{e\in\varphi(a)M} \\]

that fixes both \\(s\\) and \\(t\\).

### **Proof**

If there is a bad cycle, rotate its label to begin with a marked letter \\(a\\), writing it as \\(av\\).

The transformation \\(\varphi(av)\\) fixes both states. Some sufficiently large positive power of any element of a finite monoid is idempotent.

Therefore

\\[ e=\varphi(av)^\omega \\]

is an idempotent fixing both states, and belongs to \\(\varphi(a)M\\).

Conversely, write such an idempotent as \\(e=\varphi(a)m\\), and choose a word \\(v\\) representing \\(m\\).

The word \\(av\\) returns both states to themselves, and its first transition has unequal weights.

All intermediate pairs remain comparable: from one intermediate state, complete the cycle, follow the bridge from \\(s\\) to \\(t\\), and then follow the same prefix of the cycle.

This produces a bad cycle in the comparable-pair graph. ∎

In Green's notation, the condition is

\\[ e\leq\_{\mathcal R}\varphi(a). \\]

So the relevant algebraic object is a **marked principal right ideal containing an idempotent that fixes an observably distinguishable pair**.

That is more precise than looking for groups.

| Structure                         | Possible weighted obstruction                       |
| --------------------------------- | --------------------------------------------------- |
| Nontrivial maximal subgroup       | Persistent rotating or swapping phases              |
| Rank-two or higher idempotent     | Distinct states that never merge                    |
| Rank-one synchronising idempotent | No persistent disagreement between its fixed states |

Neither subgroup orders nor the abstract \\(\mathcal J\\)-poset determines the answer. We need the marked transition monoid, its action on states, and the weight observation.

The same transition monoid can have constant weights and no excess, or recurrent unequal weights and linear excess.

## **5. Your periodic prediction is correct with two qualifications**

The right invariant for periodic texts is the **observable weight period of the primitive root**.

For a family

\\[ T_K=\alpha z^K\beta \\]

with a primitive period \\(z\\) and a fixed seam that breaks its periodic continuation, examine the transformation induced by one lap of \\(z\\).

The actual sequence of lap-start states is eventually periodic.

There are exactly two possibilities:

- Every recurrent lap-start state produces the same emitted-weight trace over \\(z\\). The excess is bounded.
- Some recurrent lap-start states produce different emitted-weight traces. The excess is \\(\Theta(K)\\).

The proof is the same periodic-phase ordering argument used above.

This establishes your eleven-family prediction for RLE1 under its actual hypotheses.

At a boundary between different bytes, the pending bit is transformed by a homogeneous run of length \\(m\\) according to

\\[ \begin{cases} \text{keep},&m\equiv0\pmod5,\\\ \text{swap},&m\equiv4\pmod5,\\\ \text{reset},&m\equiv1,2,3\pmod5. \end{cases} \\]

For a primitive period containing several distinct bytes, with its seam at a run boundary:

- A reset makes the eventual lap-start pending state fixed.
- An even number of swaps, without resets, also makes it fixed.
- An odd number of swaps produces a two-cycle with different observable weight traces.

The last assertion follows because at least one run byte differs from numeric value one. At its first position, pending and nonpending entry give different emitted weights.

### **Qualification A: use the primitive root**

Let

\\[ z=a^4b^4c^4,\qquad u=z^2. \\]

The image of \\(u\\) in \\(T_2\\) is the identity.

Nevertheless, repeating \\(u\\) still exhibits precisely the alternation of the underlying swap-period \\(z\\).

I checked this directly.

### **Identity period with linear excess**

u = (a⁴b⁴c⁴)², followed by a distinct marker; r = 7 throughout.

Weighted excessOrdinary BWT runs

055110165220481632

The identity image of an arbitrarily chosen period word can hide a smaller observable period.

### **Qualification B: the group phase must be observable**

Consider the homogeneous byte of numeric value one.

Its decoder state rotates through \\(C_5\\), but a literal and a repetition count both emit weight one.

Consequently the group action is invisible to decoded length.

For \\(1^{5K}5\\), I measured zero excess at \\(K=4,8,16,32\\), despite the persistent five-phase rotation.

Thus your group-theoretic explanation is correct for the observed RLE1 families, but the exact general invariant is **observable recurrence**, not group recurrence alone.

## **6. Classification of RLE1's recurrent bad pairs**

We can now sharpen the connection with the Green layers.

Every recurrent off-diagonal RLE1 pair belongs to one of two structural types.

**Homogeneous recurrence — the C₅ layer**

Both states circulate around the same byte's phase cycle. Distinct phases consume count bytes at different positions.

Bad for output lengths precisely when the repeated byte differs from 1.

**Multiletter recurrence — the rank-two layer**

At every changed-byte boundary, exactly one state must be pending. Every cyclic run must have residue 0 or 4 modulo five; other residues eventually merge the pair.

A closed ordered-pair cycle has an even total number of swaps, possibly after two laps of its primitive period.

Every multiletter recurrent off-diagonal cycle contains a marked edge, because some run byte differs from one.

But notice that its total action on the ordered pair can be the identity. A cycle does not have to have a nonidentity group image to contain observable disagreements during its traversal.

That reconciles the Green structure with the pair-automaton theorem.

## **7. One more distinction: excess is not numerical drift**

Our previous discussion of relative cycle weights now fits into the classification.

A cycle can contain marked edges even when its total relative weight is zero.

For example, take two states that swap on every \\(a\\), emitting weights one and two respectively. The two-state relative cycle has increments

\\[ +1,-1. \\]

Every transition is defective, but the accumulated drift after a complete cycle is zero.

### **Two different obstructions**

Accumulated relative correctionWeighted defects encountered

0369012345678

Raw weighted boundaries proliferate while the numerical correction remains bounded.

We therefore have two separate cycle criteria.

| Question                                                                                             | Exact obstruction                                    |
| ---------------------------------------------------------------------------------------------------- | ---------------------------------------------------- |
| Can raw constant-difference sampling have uniformly bounded excess per ordinary run?                 | A recurrent edge with unequal weights                |
| Can the relative numerical correction remain uniformly bounded along arbitrary common continuations? | A recurrent cycle with nonzero total relative weight |

The first is the theorem of this turn.

The second is our preceding relative-cocycle theorem.

This distinction has constructive value. A representation with many raw weighted boundaries might still admit a small finite-state correction. Only the second obstruction forces potentially unbounded numerical accumulation.

## **8. Verification**

I implemented and ran a standalone reference checker that constructs the primitive cyclic witnesses, rather than merely detecting cycles in an abstract graph.

| Automaton verdict | Automata  | Texts checked |
| ----------------- | --------- | ------------- |
| Bounded           | 286       | 4,576         |
| One-block witness | 246       | 492           |
| Two-block witness | 524       | 1,048         |
| **Total**         | **1,056** | **6,116**     |

**Zero assertion failures**

Includes all 256 two-state binary transition and binary-weight tables, plus 800 seeded larger weighted automata. Every positive verdict received actual primitive cyclic witnesses at two sizes.

Two representative constructed families gave:

| Witness                      | Input lengths | BWT runs | Weighted excess |
| ---------------------------- | ------------- | -------- | --------------- |
| One periodic orbit           | 28 → 76       | 6        | 14 → 62         |
| Two bridged periodic regions | 53 → 149      | 10       | 30 → 126        |

I also checked your aperiodic example. One small detail in the archived checker matters: its actual cyclic text is \\(a^Kba^Kc\\), with \\(a\<b\<c\\). The second separator is what makes the two regions interleave. It reproduces the claimed \\(r=3\\) and excess \\(2K-1\\).

## **9. Journal and commit**

The detailed 15:26 section, its verbatim archive and the journal index entry were already on master in [commit `0560e0e8`](https://github.com/lmmx/mibz2/commit/0560e0e80e95d765abc6b621093601fc9a385425?utm_source=chatgpt.com).

I preserved that historical record and committed this new result as a full mathematical follow-up.

[**PR #2891 — Weighted toehold excess by comparable-pair cycles**](https://github.com/lmmx/mibz2/pull/2891?utm_source=chatgpt.com)

Four files changed · opened for review

[Full journal entry](https://github.com/lmmx/mibz2/blob/journal/weighted-toehold-pair-cycles/docs/journal/2026-12-08-weighted-toehold-pair-cycles.md?utm_source=chatgpt.com)

[Archived reference checker](https://github.com/lmmx/mibz2/blob/journal/weighted-toehold-pair-cycles/docs/journal/2026-12-08-routing-and-spelling/pair_cycle_toehold_check.py?utm_source=chatgpt.com)

[Commit `73371c28`](https://github.com/lmmx/mibz2/commit/73371c283b80ab26f0d5ed1f5a95c46d58ede204?utm_source=chatgpt.com)

The journal index and routing-and-spelling entry both link to the proof. I verified the committed checker's blob hash against the locally executed source.

The commit was made on a review branch. The GitHub connector used your account's noreply email rather than the email prescribed in `CHATGPT.md`; I flagged this for squash integration. No production code, research claims or workstation queue entries were changed.

## **10. What I think we have established**

We have arrived at an exact algebraic criterion for when a positional representation ceases to be economical under constant-difference inheritance.

It is not simply the number of RLE1 count bytes, the size of the transition monoid, the existence of nontrivial groups, or the duration of an unsynchronised state.

It is the recurrence of **observable disagreement between states that can coexist in one execution**.

And it is decidable in \\(O(|A||Q|^2)\\) graph operations, without examining a single BWT.

For the decoder, the primary-corpus frequency of these obstructions and the cost of acquiring the samples remain unmeasured. But the mathematical obstruction itself is now characterised.

**The marked pair automaton tells us when geometry fails; the relative cocycle tells us how much information must survive that failure.**


---

## Figures

![Two different obstructions: weighted defects encountered grow linearly (0…8) while the accumulated relative correction alternates 0, 1, 0, 1 — raw weighted boundaries proliferate while the numerical correction remains bounded.](figures/1551-1.jpg)

*Two different obstructions: weighted defects encountered grow linearly (0…8) while the accumulated relative correction alternates 0, 1, 0, 1 — raw weighted boundaries proliferate while the numerical correction remains bounded.*
