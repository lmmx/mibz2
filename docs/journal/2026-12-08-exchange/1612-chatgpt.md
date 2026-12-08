# 16:12 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 15:51 message.*

Reference checker: [`rauzy_sample_check.py`](../2026-12-08-routing-and-spelling/rauzy_sample_check.py)

---

**Yes. Accelerated induction can acquire run-boundary positions from the bare RLBWT without walking the block.** Tomohiro I and Dominik Köppl posted the direct result on **4 December 2026**, four days ago. Their Lemmas 15 and 21 give both suffix-array endpoints of every BWT run in deterministic **\(O(r\log^2 n)\) time and \(O(r)\) words**. The \(O(r\log^4 n)\) bound in their abstract includes the LCP samples. They use the mechanism you proposed: first-return words, accelerated Rauzy induction, and offsets of marked rows. [arxiv.org](https://arxiv.org/abs/2612.07135?utm_source=chatgpt.com)

For the decoder, there are two further results. **Prescribed cuts** can receive their true RLE1 entering states and decoded offsets by carrying ordered actions through induction. **Unknown weighted boundaries** can also be discovered from the ordinary runs, in output-sensitive time. The second result uses the comparable-pair construction from our earlier exchange.

## 1. The worst-case step count

Count one Zorich phase as a maximal sequence of strict Rauzy steps with the same winner. Treat an integer tie as a contraction that removes a band. I and Köppl prove **\(O(d\log n)\) phases and fewer than \(d\) ties** for a single-cycle exchange on \(n\) rows with \(d\) bands. Their result is worst-case. It requires no Diophantine hypothesis. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

Their argument gives a slightly sharper bound if we charge the ties explicitly. Let \(w_i\) and \(x_i\) be the width of the winner before and after phase \(i\). At a change of winner, the first subtraction in the new phase removes the preceding winner’s residual \(x_{i-1}\). Hence
\[
w_i\ge x_i+x_{i-1}\ge 2\sqrt{x_i x_{i-1}},
\qquad
1\le \log_2(w_i/x_i)+\tfrac12\log_2(x_i/x_{i-1}).
\]
The second term telescopes between ties. At the end of such a stretch, the last residual is exactly the width of the band deleted at the tie. Its endpoint term can therefore be charged to the decrease in the product of the surviving widths. If the original widths are \(\lambda_1,\ldots,\lambda_d\), this gives
\[
\boxed{\#\text{phases}+\#\text{ties}
\ \le\ 2d+\sum_i\log_2\lambda_i
\ \le\ 2d+d\log_2(n/d).}
\]
For a general integer exchange with several cycles, a common last band can be peeled as a finished component. A single marked origin then describes only its own cycle.

**At fixed \(d\), logarithmic growth is sharp on actual BWTs.** A two-band rotation with consecutive Fibonacci widths has one orbit and takes \(\Theta(\log n)\) phases. Labelling its bands in image order realizes it as a cyclic LF map. At the other extreme, widths \(1,10^{12}\) take one strict phase and one tie. The acceleration handles the \(10^{12}-1\) repeated subtractions by division.

The dependence on \(d\) can also be attained by single-cycle examples if the alphabet may grow. Splice \(k\) Fibonacci rotations through singleton bands. For consecutive Fibonacci numbers \(a>b\), give block \(i\) top order \(A_i,P_i,C_i\) with widths \(b,1,a-1\), and bottom order \(P_{i-1},C_i,A_i\), cyclically in \(i\). The \(P_i\) join the rotations into one orbit. While the rightmost block is large, a \(C_i\) win followed by an \(A_i\) phase over \(C_i,P_i\) replaces \((a,b)\) by \((a-b,2b-a)\), two Fibonacci indices down. Removing that block reconnects the remaining ports. Thus \(d=3k\), \(n=k(a+b)\), and the construction takes \(\Omega(k\log(a+b))\) phases. Distinct letters in image order realize it as LF. The upper bound applies unchanged to bytes. This joint lower-bound construction uses a growing alphabet.

## 2. What induction carries, and how the samples come out

Use \(\Psi=\mathrm{LF}^{-1}\) with the byte in \(F\). Its orbit reads in physical text order, so the RLE1 state has the correct orientation. For each band retain its width, its positions in the two orders, and its return word \(W\) through a summary. If \(\alpha\) is last on top and \(\beta\) last on the bottom, the affected excursion reads **\(W_\beta W_\alpha\)** in all three cases. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

| Comparison | Geometry | Updated word |
|---|---|---|
| \(\lambda_\alpha>\lambda_\beta\) | Shorten \(\alpha\) by \(\lambda_\beta\). Move \(\beta\) after \(\alpha\) in the bottom order. | \(W_\beta\gets W_\beta W_\alpha\) |
| \(\lambda_\alpha<\lambda_\beta\) | Shorten \(\beta\) by \(\lambda_\alpha\). Move \(\alpha\) after \(\beta\) in the top order. | \(W_\alpha\gets W_\beta W_\alpha\) |
| Equal widths | Delete \(\alpha\). Put \(\beta\) in its former bottom position. | \(W_\beta\gets W_\beta W_\alpha\) |

The current translation is the difference between the band’s image and domain starts. Along an excursion, original signed translations sum to its endpoint displacement. Durations and supplied scalar weights also add. If \(B_{ij}\) counts visits to old band \(i\) by new band \(j\), those scalar columns transform by \(B^\mathsf T\).

For a decoder, write \(f_U(s)\) for the exit state after \(U\), and \(g_U(s)\) for the decoded length from entering state \(s\). The complete update is
\[
f_{UV}=f_V\circ f_U,\qquad
g_{UV}(s)=g_U(s)+g_V(f_U(s)).
\]
That formula carries the selector product and both length tracks. If using a separate row-labelled selector, the band count in an itinerary bound must cover the common refinement of its labels and the scalar weights. Folding the forward byte action avoids having to acquire those selector labels first.

**For prescribed samples**, split at the requested rows so that each is a singleton. A strict winner has width at least two, so its return word cannot contain a singleton mark: that would visit the marked row at least twice on a single orbit. At final contraction the marks occur once each, in physical cyclic order. Their intervening words carry ordered decoder actions. Start at the primary row in the actual initial state and fold those actions. At each mark this gives its text position, entering state and decoded offset. This also handles a noninvertible copy action: no subtraction of monoid prefixes is needed. The mark-free winner invariant is Lemma 13 of the preprint. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

The acceleration survives noncommutativity. In one phase, a range of losers receives a power of the unchanged winner, either entirely on the left or entirely on the right. One order tree can accumulate prepends and the other appends. They act on a word as \(U\,W\,V\), so the two sides can be maintained independently while preserving order on each side. For a fixed-size weighted action, binary powering fits inside the phase budget. This gives the same **\(O((r+k)\log^2 n)\)** time for \(k\) prescribed marks, with \(O(r+k)\) live summaries using the marked-gap bookkeeping. This ordered-action extension is a deduction here. The paper proves the additive case, including counts of visits to a supplied union of intervals. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

**Holonomy is linear on the lifted visit counts.** On an edge labelled \(a\) entered by a comparable pair \((s,t)\), assign
\[
\omega(s,t,a)=g_a(t)-g_a(s).
\]
The gain of an induced loop is the dot product of \(\omega\) with its counts of **pair-state edges**. The ordinary Rauzy matrix loses information here. Take two states, let \(a\) swap them with equal emissions, and let \(b\) fix them with emissions \(1,2\). From the ordered pair \((0,1)\), both \(abab\) and \(aabb\) close the pair and visit each letter twice. Their relative gains are respectively \(0\) and \(2\). A particular induction exposes the pair loops traversed by its return words. It need not exhibit every obstruction in the transducer.

## 3. Acquiring the weighted boundaries when their locations are unknown

Knowing how to sample a row leaves a genuine input question: **which rows should be marked?** Starting with \(\hat r\) labelled bands would already assume the answer. For a letter-driven transducer such as RLE1, the ordinary \(r\) runs suffice.

1. **Recover the ordinary chains.** Orient each adjacency chain in forward text order. Its source is a gap \(i\) with \(L[i]\ne L[i+1]\). The two initial text positions \(p=\mathrm{SA}[i]\) and \(q=\mathrm{SA}[i+1]\) are ordinary run-end samples. The left projections of all chains cover every text position once except \(\mathrm{SA}[n-1]\), using zero-based ranks. Sort the source positions together with that one missing position. The distance to the next cut gives the chain’s vertex count. A chain with \(m\) vertices reads \(m-1\) shared bytes. Split at the decoder seam if necessary.

2. **Skip words on which the two states agree.** Retain the ordered return-word grammar. For each word \(U\), let \(D_U(s,t)\) count the byte positions where the two executions emit different lengths. Then
   \[
   D_{UV}(s,t)=D_U(s,t)+D_V(f_U(s),f_U(t)).
   \]
   Prefix evaluation from the primary gives the actual entering pair at \(p,q\). A zero count skips the whole grammar node, even when the states stay different. Descending through positive counts reports precisely the extra weighted cuts. For a nonempty RLE1 word headed by \(x\), the five entering length profiles are ordinary, streaks \(x^1,x^2,x^3\), and pending. **Ten unordered off-diagonal counts per word suffice.**

3. **Put each hit back in BWT order.** If the differing byte is at \(p+j,q+j\), it belongs to \(L\) at the **destination gap**, whose lower rank is \(\mathrm{ISA}[p+j+1]\), with cyclic indexing. This \(+1\) matters. A grammar prefix already gives inverse-SA access: sum the original signed \(\Psi\)-translations and add the primary row. The same prefix gives the physical decoder state and offset.

There is an output-sensitive bound for this construction. Store concatenations as grammar handles during the two-tree acceleration. Each phase creates \(O(\log n)\) binary rules, including powers, giving grammar size \(G=O(r\log^2 n)\). A straight-line grammar can be balanced to logarithmic depth in \(O(G)\) time and size. A chain substring then has an \(O(\log n)\)-node cover, and each reported mismatch costs at most another root-to-leaf path. For RLE1 this gives
\[
\boxed{O\!\left(r\log^2 n+\hat r\log n\right)\text{ time},\qquad
O(r\log^2 n)\text{ working words, plus output}.}
\]
This is a bound for the grammar construction and reporting algorithm derived above. The balancing theorem is due to Ganardi, Jeż and Lohrey. [arxiv.org](https://arxiv.org/abs/1902.03568?utm_source=chatgpt.com)

The single-cycle assumption matters for bzip2. It holds with a unique endmarker and for primitive cyclic blocks. For a cyclic text \(v^k\) with primitive root \(v\), every BWT row of \(v\) is repeated \(k\) times. In fact \(k\) is the gcd of the run widths: a larger common divisor on the primitive root would make LF preserve residue classes and contradict its single orbit. Divide the widths by \(k\), recover the anchored period, and power its decoder action across laps. Physical cuts in this case need a lap coordinate because the entering RLE1 state can change between copies.

## 4. Where the prior art lands

| Work | Input and acquisition result |
|---|---|
| **Nishimoto–Tabei, OptBWTR** | The move structure makes LF steps cheap. Their construction of the SA samples explicitly evaluates the \(n-1\) successive LF moves. They give \(O(n+r\log r)\) time and \(O(r)\) working words. [arxiv.org](https://arxiv.org/pdf/2006.05104?utm_source=chatgpt.com) |
| **Kempa, SODA 2019** | Already computes run-start SA values from the **RLBWT**. One stated setting preprocesses in \(O(n/\log n+r\log^5 n)\) time and \(O(n/\log^2 n+r\log^2 n)\) working words, then obtains the run-start values in \(O(r\log^3 n)\) time. This is sublinear for sufficiently repetitive inputs. [arxiv.org](https://arxiv.org/pdf/1712.04886?utm_source=chatgpt.com) |
| **Kempa–Kociumaka** | Their sublinear CSA constructions use packed text. Their \(O(\delta\,\mathrm{polylog}\,n)\) construction uses an LZ77 parse. Those input distinctions matter for a decoder holding only run records. [arxiv.org](https://arxiv.org/abs/2106.12725?utm_source=chatgpt.com) |
| **I–Köppl, December 2026 preprint** | The direct precedent. Bare RLBWT to both SA endpoints in \(O(r\log^2 n)\), with \(O(r)\) words. Known scalar visit counts are already part of their marked-orbit theorem. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com) |

The repository also has an implementation to build on. Its November 10 entry records a Rauzy grammar of **1.812\(r\)** binary rules across 233 Wikidata blocks, with byte reconstruction checked. The decoder-specific work here is acquiring true entering states and offsets at selected cuts, and finding the additional cuts where two executions actually emit different lengths. [Repository journal](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-rauzy-veech.md)

**For intra-block parallelism, the smaller target is prescribed work cuts.** Once the anchored grammar carries decoded lengths, descend it for each worker’s target output offset, evaluating each child in its actual entering state. Its signed displacement gives the restart row. If a target falls inside a count emission, moving to the next encoded boundary shifts it by at most one byte’s expansion. This route can produce a handful of independent jobs without constructing all \(\hat r\) samples.

The reference checker takes run records and a primary row through quotient-batched induction. Across **1,282 exchanges**, it verified **10,097 anchored SA/decoded-offset samples** and discovered all **1,645 additional weighted gaps** against direct decoding. It uses explicit band lists and an unbalanced grammar. These checks cover exactness; the balanced-tree implementation and its wall time remain unmeasured. rauzy_sample_check.py[rauzy_sample_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/rauzy_sample_check.py)
