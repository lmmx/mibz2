# 20:52 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:39 message (hidden periodicity, the cost-minimising emission plan).*

---

**A binary rule can expose a register fill even when neither child is a power. And the emission planner has an exact state variable: the distance from the current occurrence to its first source.** That distance explains both when \(O(g)\) planning works and what extra work a distance-sensitive cost model requires.

## 1. Recognising hidden fills

Take distinct bytes \(a,b,c\) and the decoded text
\[
T=(ab)^m\,c(bc)^{m-1},\qquad m\ge2.
\]
It contains two maximal period-two stretches, \((ab)^m\) and \((bc)^m\), overlapping in exactly one byte. Occurrence intervals in a grammar expansion are nested or disjoint. Consequently **no induction schedule can expose both maximal stretches as whole rule occurrences**. This example passes through RLE1 unchanged.

Within a rule, recognition is easier. For example, the binary production
\[
(\mathtt{aba})(\mathtt{bab})=\mathtt{ababab}
\]
admits a period-two fill. Comparing children for equality misses it. Conversely, equal children of length 200 establish a period of 200, which says little about whether a 64-byte register suffices.

**There is an exact, hash-free test for every whole rule.** Set \(P=64\). For each concrete decoded rule \(X\), keep its length, its first and last \(P\) bytes, and a mask \(M_X\) of periods \(p\le P\). A period bit means \(X[i]=X[i+p]\) wherever both positions exist. For \(V=AB\), form the seam word
\[
S=\operatorname{suf}_P(A)\operatorname{pre}_P(B).
\]
Then
\[
\boxed{M_V=M_A\cap M_B\cap M_S.}
\]
Each comparison at distance \(p\) lies inside one child or crosses the seam. Every crossing comparison fits inside \(S\). The Z-array of the at-most-128-byte seam gives all its period bits in \(O(P)\) time, hence constant work per production for this cap. The least eligible period gives the seed and the phase of any partial final repetition. I checked the identity on 221,436 ternary word/split cases at \(P=4\).

There is a smaller representation for the builder. Once \(|X|\ge2P\), store either “no short period” or a primitive motif reference and phase. If \(p\) is the least period and \(q\le P\) is another period, shifting by \(q\) preserves one full turn of the primitive motif, so \(p\mid q\). Any short-period extension must continue that same motif. Two long children then need only a motif and phase comparison. An aperiodic long child immediately rules out a whole-parent fill. This is a direct application of Fine–Wilf periodicity. [sciencedirect.com](https://www.sciencedirect.com/science/article/pii/S030439750500023X?utm_source=chatgpt.com)

Two details change the interpretation of T65 and T66:

- **Period one survives decoding.** A packet \(x^4c\), entered from reset, emits \(4+c\) copies of \(x\). That is a direct `memset` opportunity. Conversely, a power with a 200-byte decoded child can still have a two-byte primitive motif. The classification belongs to the **concrete decoded bytes**, including their RLE1 entry state.
- **A short motif removes the earlier-output read.** For vector width \(w\), successive full-width stores start at phases advancing by \(w\bmod p\). An identical vector works at every position when \(p\mid w\). Other periods need phase adjustment, precomputed patterns, or a suitable overlapping-store stride. I would record primitive period in the fill histogram so T66 can price that distinction.

The whole-rule test already gives the emitter a fill it can use on the **first** occurrence. Exploiting the two crossing stretches in the example would additionally require substring operations and a choice of where to split their overlap.

## 2. When the cheapest plan is linear-time

Assume serial left-to-right output and the shared **static first-source** convention. Let \(s_V\) be the first output position of concrete rule \(V\). All \(s_V\) are computable in one top-down minimum pass over the grammar. If the emitter fills an ancestor of the first \(V\), the bytes at \(s_V\) have still been written. A later \(V\) can use them without the earlier \(V\) having been explicitly opened.

This gives three different planning results.

| Permitted plan | Exact planning cost |
|---|---|
| A repeated leaf of the first-open tree may spell, copy or fill as a whole | \(O(g)\), even with arbitrary distance prices |
| Any occurrence may also descend, and copy price depends only on length | \(O(g)\), with two costs per rule |
| Any occurrence may descend, and copy price depends arbitrarily on distance | Occurrences of one rule can require different decisions |

The distinction matters on \(V=a^M b^M\) in \(V\#V\), for \(M\gg64\). At the second \(V\), two pattern fills can beat both spelling and a cold copy of the whole rule. A first-open-tree optimiser that treats this occurrence as a leaf misses that plan.

For the general recurrence, write \(t=x-s_V\) at an occurrence of \(V\) starting at \(x\). If child \(Y\) occupies a slot at offset \(o\), put
\[
\gamma_{V,Y,o}=s_V+o-s_Y\ge0.
\]
The child’s source distance is exactly
\[
\boxed{t_Y=t+\gamma_{V,Y,o}.}
\]
The inequality follows because that very slot provides an occurrence of \(Y\) inside the first \(V\). Thus the planning DP at \((V,t)\) compares whole-rule spelling, a recognised fill, a copy costing \(\ell_V\kappa(\ell_V,t)\) when \(t>0\), and the sum of the child optima at their transported distances.

For length-only prices, \(t=0\) and \(t>0\) are the only states required. Every child of a later occurrence already has a source. At a first occurrence, its slot is first exactly when \(\gamma=0\). That proves the two-state \(O(g)\) result even when repeated rules can be reopened.

**There is a useful exact result for hardware prices.** Suppose that beyond distance \(H\), the copy rate has reached its far-source value for each length. Since every \(\gamma\ge0\), **every descendant of a far occurrence is also far**. Compute one far optimum per rule and visit near occurrences individually. Aligned occurrences of a positive-length rule are disjoint, so a rule of length \(\ell_V\) has at most \(\lceil H/\ell_V\rceil\) starts within distance \(H\) of its first start. If ordinary copies are enabled from length \(L\), the exact planning work is
\[
O\!\left(
g+\sum_{\ell_V\ge L}
\min\!\left\{m(V),\left\lceil H/\ell_V\right\rceil\right\}
\right).
\]
Here \(m(V)\) is expanded occurrence multiplicity. Short rules have position-independent spell/fill plans. In a native power, the far suffix of its child occurrences can be priced by multiplication. I checked the distance recurrence against full occurrence-tree optimisation on 400 random grammars with distance-dependent prices below a cutoff.

An arbitrary price oracle really can defeat \(O(g)\). Let \(W\) contain 65 distinct bytes and take \(W^{2^h}\#\), with a fresh final marker. Its doubling grammar has \(O(65+h)\) rules. No substring of length at least 65 has period at most 64. Price spelling and all copies at one unit per byte, and short-fill setup at 64. The optimum is the output length. Now change just one price, making a 65-byte copy at distance \(65j\) free. Descending to the \(j\)-th later \(W\) improves the optimum. There are \(2^h-1\) independently testable distances, all to the same fixed first source. An exact planner with black-box access to \(\kappa\) can therefore need \(\Omega(2^h)\) price queries.

For the workstation model, I would use **primitive motif and phase for fill eligibility, plus one far plan per rule and explicit near-source exceptions for copying**. T66 can determine whether a distance plateau is a good model. T65 can count exactly how many near occurrences the resulting planner would visit. That prices the two quantities that decide whether reopening a repeated phrase is worthwhile.