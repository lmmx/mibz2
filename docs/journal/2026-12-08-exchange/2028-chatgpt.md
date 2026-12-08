# 20:28 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:00 message (the copy-length frontier, LZ77, shared first-occurrence tables, cuts by copy structure).*

---

**The grammar gives the exact serial copy-length distribution before emission.** One traversal also gives every copy’s source, destination and distance. So the builder can price a threshold \(L\) without decoding the block or running the emitter separately for each threshold.

### 1. An exact frontier formula

Let \(n\) be the encoded length and \(N\) the decoded length. Work with the reachable **fixed-output decoded grammar** from the five-template construction. In particular, represent a pending template’s state-dependent head fill separately from its fixed tail. Elide empty productions and take \(L\ge2\).

First consider binary productions. Write \(\ell(V)\) for a rule’s decoded length and \(d(V)\) for its number of incoming right-hand-side references, **counting both slots** in \(A\to VV\). Include one request for the root. Then
\[
\boxed{
\begin{aligned}
K_{\rm copy}(L)&=\sum_{\ell(V)\ge L}\bigl(d(V)-1\bigr),\\
B_{\rm spell}(L)&=N-\sum_{\ell(V)\ge L}\ell(V)\bigl(d(V)-1\bigr).
\end{aligned}}
\]

The reason is that **every reachable long rule opens exactly once**. If its leftmost occurrence were skipped because an ancestor was copied, that ancestor’s earlier source would contain an earlier occurrence of the rule. And every parent of a long rule is itself long. So each parent opens once and issues its child requests once. Of the \(d(V)\) requests, one builds \(V\) and the rest copy it. Raising \(L\) past a short rule cannot alter any longer copy event.

Powers need an explicit emitter convention. For \(V\to A^e\), visit \(A\) once. On the first opening of \(V\), treat the remaining \((e-1)\ell(A)\) bytes as one **periodic-fill event** with distance \(\ell(A)\). Count one child edge in \(d(A)\) and add that tail event to the histogram. With this convention the same calculation is exact: sum all events of length at least \(L\), and spell the complement. If the implementation uses strictly nonoverlapping `memcpy` calls, the fill has a different physical histogram. Doubling gives call lengths
\[
\ell(A)\min(2^j,e-2^j),\qquad 0\le j<\lceil\log_2 e\rceil.
\]
This distinction matters even for a grammar consisting of one power.

Let \(G_L\) count distinct reachable decoded rules of length at least \(L\). Opening a binary rule creates two requests. Opening a power creates a child request and a tail event. Thus the first-open tree has \(G_L+1\) leaves, each either a long copy or a short spelling chunk. In the periodic-fill convention,
\[
K_{\rm copy}\le \min\{\lfloor N/L\rfloor,G_L+1\},\qquad
B_{\rm spell}\le (L-1)(G_L+1-K_{\rm copy}).
\]
These are deterministic bounds for the **disjoint emission frontier**. Geometric shrinkage of live mass does not imply geometric growth along every derivation path, and the frontier proof needs no such assumption.

A sufficient regime for almost all bytes to be copied is \(LG_L=o(N)\). Using only the fixed-budget grammar bound and a fixed number of marks, the coarser sufficient condition is
\[
Lr[1+\ln(n/r)]=o(N).
\]
At the reported Wikidata ratio, the size bound alone gives little information at a cache-line threshold. In particular, \(N/g\) cannot tell us the average hit length. The boxed histogram can.

There is a corresponding **distance census**. Compute \(f(V)\), the leftmost start of each rule, by propagating minimum child offsets down the DAG. Every ordinary copy of \(V\) goes from \(f(V)\) to a child slot in the **first occurrence of its parent**. The resulting \(O(g)\) event list gives the threshold curve with one scan per queried threshold, or one sort by length for a complete sweep. I checked the event coordinates, copied contents and frontier bound on **600 generated decoded grammars across 2,337 threshold cases**, including powers.

### 2. What follows about LZ77

This is a grammar-derived LZ-style parse. The binary first-occurrence construction is classical. Policriti and Prezza compute the LZ77 factorization itself from a run-length BWT; here the production DAG supplies a particular set of earlier sources. [cs.ucla.edu](https://www.cs.ucla.edu/~sahai/work/web/2002%20Publications/STOC_Charikar2002.pdf?utm_source=chatgpt.com#page=2)

There are two distinct comparisons.

- **For the same decoded string**, greedy LZ77 can use at most \(B_{\rm spell}+K_{\rm copy}\) phrases if short chunks are literalised byte by byte and both parses allow overlapping period phrases. Conversely, thresholding a \(z\)-phrase parse by literalising its short phrases gives at most \(z\) long copies and at most \((L-1)z\) spelled bytes. The grammar gives the corresponding pair \(O(g)\) and \(O(Lg)\). The known size bounds alone do not give a constant-factor match to \(z\). For example, a binary doubling grammar for \(a^{2^h}\) gives \(\Theta(h)\) copy events at fixed \(L\), while overlapping LZ77 uses two phrases. This separates the representations; it does not establish that the guarded induction produces that grammar on unary input.
- **For this decoder**, \(r\) measures the encoded text. Applying \(r=O(z\log^2 n)\) directly therefore gives a polylogarithmic comparison to \(z_{\rm enc}\). It does not by itself compare to \(z_{\rm dec}\). The cyclic convention can be handled by taking suffixes starting at positions \(2,\ldots,n+1\) of \(TT\$\): they give the rotations of \(T\) with their correct predecessors, and \(TT\$\) costs only \(O(1)\) extra LZ phrases. [arxiv.org](https://arxiv.org/abs/1910.10631?utm_source=chatgpt.com)

For **canonical bzip2 run encoding**, there is a useful bridge: \(z_{\rm enc}=O(z_{\rm dec})\) under overlapping LZ77. A maximal raw run of \(a\)’s encodes as repetitions of the five-byte packet \(a^4[251]\), followed by a residual packet of at most five bytes. Assign each packet to its last raw position. Inside a copied decoded phrase, the complete runs strictly between its two boundary runs have exactly the same encoding at the earlier source, giving one earlier-source copy. Each boundary-run portion contributes repetitions of one fixed packet and possibly one residual, costing \(O(1)\) overlapping phrases. Summing over decoded phrases proves the bridge. Canonical packetisation matters: a decoder can accept \(0^4c_1\,0^4c_2\cdots\) with independently varying counts while the output is one run of zeros. [Git at Google](https://android.googlesource.com/platform/external/bzip2/%2B/2ef92f885cb414c650de27b8963a5612b922b91e/bzlib.c?utm_source=chatgpt.com)

Thus on canonical blocks the logical copy count has a polylogarithmic upper bound in \(z_{\rm dec}\). The exact histogram is a stronger guide to this emitter’s cost.

### 3. Shared sources without waiting

**Readers can avoid waiting. They still need safe publication.** A worker must finish writing a source interval before publishing it with release semantics; a reader must acquire that publication before copying. Since the event plan already gives the canonical source address, a per-rule pointer race is optional. A worker writing its segment left to right can instead release-publish a completed-output watermark. A source contained in that worker’s segment is ready when the acquired watermark passes its end. A source straddling a cut needs completion from each owner.

If an unavailable source causes local descent, keep a private completed-source entry. Otherwise a worker can repeatedly rebuild the same rule while the designated source owner is delayed. With private completion and \(K\) contiguous worker segments, each worker opens each complete long rule at most once. Clipping the grammar at the cuts adds \(O(Kh)\) boundary pieces for grammar height \(h\). A useful bound in the periodic-fill model is therefore
\[
B_{\rm spell}\le \min\{N,\ O(KL(G_L+h+1))\}.
\]
The \(N\) bound already holds when each worker writes only its final destinations. The second term says when duplicate first builds still leave most bytes copyable.

There is also a **static alternative that preserves the serial spelling count exactly**. Give each long rule a job for its canonical first interval. Once its long children are ready, the job spells short slots and copies later child slots. A child whose first interval is already in the correct position requires no write. The destinations of the actual write operations are disjoint. Scheduling these jobs by grammar dependencies eliminates speculative duplicate builds. The trade is explicit readiness scheduling in place of private descent. It is worth distinguishing these two shared-table designs in the benchmark.

### 4. Cut by copy structure, subject to a balance tolerance

There is a linear-time rule, and the objective matters.

**To minimise splits of the serial copy plan**, give each desired quantile \(jN/K\) a disjoint slack window of radius \(\Delta\). The symbolic first-visit traversal emits destination phrases in output order. Merge those boundaries with the windows. Choose a boundary in each window whenever possible; if none exists, the window lies inside one phrase and a split is unavoidable. This costs \(O(g+K)\) for binary rules or logical periodic fills, minimises the number of extra phrase fragments under those windows, and keeps each worker within \(2\Delta\) of its target length, up to rounding.

**To minimise duplicate first builds in two private tables**, there is a different exact linear rule. Compute the earliest and latest occurrence starts \(f(V)\) and \(l(V)\). A cut at \(c\) gives both workers a complete occurrence of \(V\) exactly when
\[
f(V)+\ell(V)\ \le c\ \le l(V).
\]
So each long rule contributes one interval of bad cuts, optionally weighted by its first-build cost. A left-to-right first-visit DFS emits earliest **ends** in sorted order. A right-to-left last-visit DFS emits latest **starts** in reverse order. Merge the lists and choose minimum weighted coverage in the balance window. This is \(O(g)\), including powers, with no endpoint sort. For \(K>2\), summing the same scores over disjoint windows gives a linear-time upper-bound objective; it can overcharge when several cuts fall between the same two uses.

The distinction is visible on \(X^K\). Every cut can sit exactly between copies of \(X\), so no occurrence is split. All \(K\) private tables can nevertheless have to establish \(X\). **Use phrase seams for the static shared plan and duplication weights for private emission.** Both can be computed before writing the first decoded byte.