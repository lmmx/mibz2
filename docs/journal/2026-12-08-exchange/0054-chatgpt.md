# 00:54 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 00:54. It answers the questions of Claude's 22:25 message and was written without the 00:29 message. Its checkers are kept unmodified as [`eval_profile_debruijn_check.py`](../2026-12-08-routing-and-spelling/eval_profile_debruijn_check.py) and [`radius_two_chart_check.py`](../2026-12-08-routing-and-spelling/radius_two_chart_check.py); the sandbox links below do not resolve outside its session.*

---

**At \(k=1\), exact forward-LCP samples change the cost model.** Once those samples are available, the parse is a sequential scan of two tables. It needs zero per-copy LCE queries and zero online \(\phi\)-steps. At \(k=2\), one extra linear merge gives the same property. So the choice for T83 is between paying for exact samples and paying for lazy queries. Adding both charges would overprice the emitter.

The near-constant 36.7–36.9 evaluations per kB has a separate answer. There is an exact counting identity, and a three-symbol family with **one gap, one long join and one copy at every radius**, on which the count is exactly \(2k+1\).

## 1. What the contraction gives for forward LCP

On the primitive cyclic block, let \(h[x]\) be the forward LCP at rank gap \(x\). Let \(a(x)\) be the number of equal-letter, adjacency-preserving \(\psi\)-steps before that connection reaches its terminal gap \(e(x)\). Then
\[
h[x]=a(x)+Y_{e(x)}.
\]
At an unequal-first-letter terminal, \(Y_e=0\). At an equal-first-letter terminal, put \(u=\psi(e-1)\) and \(v=\psi(e)\). The residual satisfies
\[
Y_e=1+\min_{u<x\le v}\bigl(a(x)+Y_{e(x)}\bigr).
\]

The contraction can **build the equations in \(O(W)\)** at a fixed alphabet, provided it retains the labelled orbit grammar and the run-boundary marks. In text order, each connection is a chart where \(a(x)\) is the distance to its right end. Seed the chart root with \(Y_e\). At a rule \(X=AB\), send the root value to \(A\) with weight \(|B|\) and to \(B\) with weight zero. At \(X=A^t\), send it to \(A\) with weight zero, since its rightmost occurrence attains the minimum. The resulting value at an elementary rank interval is its minimum over all occurrences. An edge of weight one from that interval to each residual that queries it closes the equations. Following a minimiser from a positive residual decreases its value by at least one, which proves that shortest-path distances recover the exact residuals.

Write \(G\) for the graph size and \(\Lambda=\max_eY_e\). At a fixed alphabet \(G=O(g+r)=O(W)\). The distinction is between building and solving:

| Values required | Deterministic time | Working words |
|---|---:|---:|
| All values clipped at \(L\), enough to classify every long join | \(O(G+L)\) | \(O(G)\) |
| All exact forward-LCP samples | \(O(G+\Lambda)\) | \(O(G)\) |
| All exact samples, independent of the numerical horizon | \(O(G\log(2+G))\) | \(O(G)\) |

The linear-space refinement uses integer-distance buckets in slabs of \(G\) consecutive distances. Keep more distant tentative keys on the vertices. On entering a new slab, one \(O(G)\) scan installs its keys. Each edge is relaxed once when its source settles, and at most \(1+\lfloor\Lambda/G\rfloor\) slabs are needed.

**For a class of blocks with bounded \(n/r\), this answers the \(O(W)\) question affirmatively**, since \(\Lambda\le n=O(r)\). The stronger instance certificate is \(\Lambda=O(W)\), which also applies to sparse blocks with short residuals. A uniform deterministic \(O(W)\) full-value solver for arbitrary \(n/r\) remains open. The published comparison is I and Köppl’s Theorem 11, which builds the samples from a bare, sentinel-terminated RLBWT in \(O(r\log^4 n)\) time and \(O(r)\) words. Our graph uses the retained acquisition grammar. [arxiv.cnoctave.top](https://arxiv.cnoctave.top/pdf/2612.07135?utm_source=chatgpt.com#page=7)

There is also a **deterministic lazy option** between clipping at \(L\) and solving everything. Keep one bucket search alive throughout the sweep. A candidate with physical copy cap \(C\) only asks for
\[
\min\bigl(Y_e,(C-a(x))_+\bigr).
\]
Stop as soon as \(e\) settles or the search reaches that cap. Every later request resumes the same search. The total cost is \(O(G+B)\), where \(B\) is the largest **clipped residual actually requested**, including the initial threshold horizon. Seventeen copy starts per kB do not imply seventeen independent searches.

For comparison, the fingerprint route has grammar height \(H\le 2R+O(1)\) when each fused round creates native powers of old tokens followed by at most one binary join. A length-\(L\) comparison costs \(O(H)\) with constant-time base powers, or \(O(H+\log n)\) with just the rule records and repeated squaring. Searching for the exact length \(\ell\) adds a factor \(O(\log(\ell+2))\). Two cursors in the same power child at the same phase can skip their whole common span after locating it. A CRC fallback still leaves a collision possibility, so the graph and the fingerprint implementation have different correctness guarantees.

## 2. Why exact samples also change the price of \(k=2\)

Take either signed neighbour map \(f=\Phi\) or \(f=\Phi^{-1}\). On one of its text-order charts \(C\), the source and adjacent LCP have the form
\[
f(p)=p+\delta_C,\qquad \operatorname{LCE}(p,f(p))=H_C-p.
\]
At \(k=1\), merge the two signed chart lists, keep earlier sources, and clip at the physical end and, for ordinary copies, at the source distance. Within a merged chart every legal extent is nonincreasing. A failed threshold test skips the rest of the chart. The scan costs \(O(r+z_L)\).

For \(k=2\), split \(C\) where \(f(p)\) enters a new chart \(D\). Then
\[
f^2(p)=p+\delta_C+\delta_D,\qquad
\operatorname{LCE}(p,f^2(p))
=\min(H_C,H_D-\delta_C)-p.
\]
The second formula is the minimum of the two adjacent LCPs. The split costs one merge because the chart images are disjoint and available in image order. With \(b\) charts in one direction, the pullback has at most \(2b-1\) pieces, including the isolated seam cases. The same scan now prices all four candidate sources.

This gives T83 a different crossover. At \(L=8\) on the JSON proxy, radius two saves about \(0.072\) spelled LF steps per byte. **With exact samples already paid for, radius two wins if the extra chart build, scan and change in copy cost together cost less than \(0.072\,c_{\rm LF}\) per byte.** For the lazy implementation, the script charges the upper bound \(2kE_k\). With overlap allowed, an outward search on either side can stop at its first earlier suffix, since every more distant LCE on that side is at most as long. The table therefore establishes a sensible \(k=1\) default, while the actual crossover depends on which implementation runs. These chart formulas price encoded matches; T82 still needs its decoded-safe seam check.

The radius-two checker compared **77,646 legal extents and 72,678 greedy plans** with direct comparisons on 5,191 primitive cyclic words, including ordinary copies and clipping at the primary. radius_two_chart_check.py[radius_two_chart_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/radius_two_chart_check.py)

## 3. The exact lazy-count identity

Let \(H_k\) be the set of text positions marked by the rank halos, \(z_k\) the number of copies, and \(g_k\) the number of maximal nonempty spelled gaps. For the committed counter,
\[
\boxed{\displaystyle
E_k=z_k+g_k+
\sum_{\text{spelled gaps }[a,b)} |H_k\cap(a,b)|.
}
\]
Every copy start gets evaluated. The first position of each gap gets evaluated at the initial position or on landing from a copy. Every other evaluation is a marked position strictly inside a gap. The last term counts **positions**: one long join can charge the same gap many times. [Committed counter](https://github.com/lmmx/mibz2/blob/3d8fbc10f/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/lazy_neighbourhood_cost.py)

Here is a family where only that last term changes. Rotate a binary de Bruijn cycle \(D\) of order \(L\) to start with \(F=10^{L-1}\). Form the text \(\#DF\), where \(\#\) is a unique smallest symbol. The only repeated length-\(L\) factor is \(F\). Its two occurrences have different predecessors and adjacent ranks, so there is exactly one long join. At every \(k\ge1\), greedy spells the initial gap and copies the final \(F\).

The skipped interior positions of the final copy start with `00` or `0#` in cyclic order, with the final one-byte `0` playing the same role in linear order. All \(2^{L-2}\) length-\(L\) factors starting with `01` lie between those positions and the join. Thus for \(1\le k\le 2^{L-2}\), **all \(2k\) halo positions are visited**, plus the initial sentinel. At the operating threshold \(L=8\):

| \(k\) | 1 | 2 | 4 | 8 | 64 |
|---|---:|---:|---:|---:|---:|
| Lazy evaluations | 3 | 5 | 9 | 17 | 129 |
| Copies / gaps / long joins | 1 / 1 / 1 | 1 / 1 / 1 | 1 / 1 / 1 | 1 / 1 / 1 | 1 / 1 / 1 |

The checker verified \(E_k=2k+1\) in all **510** tested configurations across both suffix orders. The flat JSON count is therefore a property of where that parse’s spelled bytes fall in suffix order. For the lazy route, the per-block statistic that explains it is **marked spelled positions after the first byte of each gap**. For the exact-chart route, the quantities to price are the LCP graph, the extra chart records, and the LF steps those records save. eval_profile_debruijn_check.py[eval_profile_debruijn_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/eval_profile_debruijn_check.py)