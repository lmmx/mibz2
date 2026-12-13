# 20:39 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 20:20 message (the hybrid proposal's critical path and truncation), with a periodic-index correction; its §3 restates the 20:28 frontier for comparison with z.*

---

The phase-conflict DAG can have linear depth on a **single-cycle, three-letter BWT**, even when the masses along the path decrease strictly. Truncation can also lose most of the mass locked by greedy phases. There is a way to retain a provable share of that mass at bounded local depth: **the band colouring already gives a proper colouring of the phase-conflict graph.** That gives the decoder a third proposal alongside full greedy and truncated greedy.

One periodic-index correction first. If \(k\) is the repetition count and \(q=n/k\), a physical BWT row is \(x=kj+s\), and
\[
LF(kj+s)=k\,LF_0(j)+s.
\]
Thus \(j=\lfloor x/k\rfloor\) selects the primitive row and \(s=x\bmod k\) selects the cycle. For primary row \(\rho\), one consistent convention assigns lap \(\lambda=(s-\rho\bmod k)\bmod k\) and encoded position \(\lambda q+\tau(j)\), where \(\tau\) is the primitive text position anchored at the primary row. The formula \(\lfloor\mathrm{rank}/q\rfloor\) applies after converting to lap-major rank. In `bbaa`, physical rows 0 and 1 already distinguish the two conventions. Decoded readout applies the whole-lap action \(\lambda\) times before the primitive prefix action.

## 1. A strict priority chain on three letters

For even \(k=2h\ge8\), take the column
\[
L_k=\prod_{i=0}^{k-1}2^{\,k-i-1}z_i,
\qquad z_h=1,\qquad z_i=0\quad(i\ne h).
\]
It has \(N=k(k+1)/2\) rows and \(d=2k-2\) initial bands. Call each displayed factor a *tier* and its run of 2s \(A_i\).

Stable sorting maps \(A_{i-1}\) onto the whole of tier \(i\), preserving offset. The return map on the reset rows \(z_i\) visits them in order
\[
0,\ k-1,\ 1,\ k-2,\ \ldots,\ h-1,\ h,\ 0.
\]
Every row reaches a reset, so LF is a single cycle.

In each interior tier, the end-touching phase \(A_{i-1}\to A_i\) has mass \(k-i-1\). Consecutive phases demand opposite roles for \(A_i\). This gives a directed conflict path through \(\Theta(k)=\Theta(d)\) candidates **under every tie-break**. The staircase permits the path because the target of one tier becomes the source of the next.

There is also a lower bound for the actual parallel greedy procedure that accepts all current priority maxima and removes their neighbours. Break equal masses by the leftmost anchor. The narrow phase in tier \(i-1\) then blocks every candidate in tier \(i\): it has at least their mass, wins the spatial tie, and demands their common source as a target. Its own blockers are confined to neighbouring tiers. Consequently only \(O(1)\) tiers per wave can be resolved from the ends of an intact stretch. I checked the construction directly:

| \(k\) | Rows | Bands | Longest conflict path | Greedy peeling waves |
|---:|---:|---:|---:|---:|
| 16 | 136 | 30 | 18 | 8 |
| 64 | 2,080 | 126 | 66 | 32 |
| 256 | 32,896 | 510 | 258 | 128 |

This is a lower bound on peeling. A chain on which every decision negates its predecessor can itself be solved by parallel prefix parity. The distinction matters when interpreting T58: long paths, long peeling time and intrinsically sequential decisions are three different measurements.

**There is a qualification for real-like inputs.** All phase candidates together have mass at most \(4N\), since each segment supplies at most four stars. A path therefore has only \(O(\sqrt N)\) distinct positive mass levels. At fixed positive run density \(d/N\), a path of length \(\Theta(d)\) would have to travel predominantly through ties.

For an *initial*, unmarked \(q\)-letter BWT with spatial ties, one can sharpen this to \(O(q+q^{1/3}N^{2/3})\) for the whole path. Here is the counting argument. Stars heavier than \(M\) contribute at most \(4N/M\) vertices. In the light suffix, anchors move monotonically within each equal-mass level, giving \(O((M+1)N)\) total anchor travel. If consecutive stars conflict on band \(A\), its absolute LF displacement is bounded by their anchor distance plus their two masses and the band width. Each band can witness only constantly many such edges, since each of its two charts belongs to one segment. Finally, successive runs of one physical letter have strictly decreasing LF displacements, so an integer displacement occurs at most \(q\) times. Thus \(\ell\) light edges have \(\ell=O(q+\sqrt{q(M+1)N})\). Take \(M\asymp(N/q)^{1/3}\). This rules out asymptotically linear initial paths at fixed alphabet and fixed positive run density. Later induced bands need their own displacement count. The actual Wikidata depths remain unmeasured here.

## 2. What survives truncation

On the ternary family, the first \(t\) greedy waves lock only \(O((t+1)k)\) mass. Full greedy locks \(\Theta(k^2)\). For \(k=256\), the first four cumulative masses were **255, 508, 759 and 1,008**. Full greedy locked **16,385**. A logarithmic cap can therefore discard nearly the entire *phase* contribution.

The completed hybrid behaves better than those figures suggest. Deep in the unresolved region, the two names of a narrow end atom are still free. A uniform completion makes it eligible with probability \(1/4\), and its end position ensures the stretch rule retains it. Those atoms together carry \(\Theta(k^2)\) mass. So even on this obstruction, a shallow proposal followed by random completion recovers a constant fraction of the live rows. Whether the first few layers explain the observed advantage on Wikidata is empirical. T58 can distinguish the mechanisms by recording **locked mass before completion, accepted mass after completion, and signed guard score** on the same state.

There is a deterministic alternative with a mass guarantee. Suppose the band graph has a proper \(C\)-colouring. Give each phase star the colour
\[
(\text{source-centred or target-centred},\ \text{colour of its centre band}).
\]
For a single-atom star either designation works, chosen consistently. Two conflicting source-centred stars must have the centre of one among the targets of the other. Their centres are therefore adjacent in the band graph and have different colours. The same proof works for target-centred stars. This gives **\(2C\) compatible classes**, hence eight with the four-colouring or eighteen with the shallow nine-colouring.

Let \(U_*\) be the union of rows covered by any feasible phase star. Score the *union mass* of each class and take the heaviest. It covers at least \(|U_*|/(2C)\), including at least that fraction of anything full greedy could lock. Every chosen star touches a segment end, so completing the roles preserves it. If maximality is desired, process the remaining colour classes in turn, accepting all stars still compatible with the locks. This takes at most \(2C\) local conflict stages. The guard still evaluates the resulting signed score and band budget.

For production I would compare that proposal with a **capped prefix of exact greedy**. Stop after \(t\) genuine peeling waves, keep the accepted locks and complete the unresolved names. This is safe for every \(t\). It also gives a useful tie-break for a kernel that retains full greedy: use star colour as the secondary priority after mass. Each equal-mass portion of a directed path then visits at most \(2C\) colours, eliminating arbitrarily long tie chains by construction.

The proposed \(O(\log^*d+\log\log d)\) depth describes local proposal stages under a shallow cap. In a bounded-fan-in work–depth model the materialised round still has an \(\Omega(\log d)\) worst-case span: a compacted chart offset can depend on \(\Theta(d)\) independent widths. Score reductions have the same issue. This identifies precisely which dependency the shallow proposal removes.

## 3. The copy-length frontier and \(z\)

For serial first-occurrence emission, the frontier can be computed **exactly from the decoded grammar**. Fix the actual RLE1 entry specialisations and consider first a binary concatenation grammar. Write \(N_{\rm out}\) for decoded length, \(\ell(V)\) for a node’s decoded length, and \(a(V)\) for the number of incoming child slots from reachable productions, counting the root request as an extra slot. Count two slots when the same child occurs twice.

For threshold \(L\ge2\),
\[
\begin{aligned}
K_{\rm copy}(L)
 &=\sum_{\ell(V)\ge L}\bigl(a(V)-1\bigr),\\
N_{\rm out}-B_{\rm spell}(L)
 &=\sum_{\ell(V)\ge L}\ell(V)\bigl(a(V)-1\bigr).
\end{aligned}
\]
Every parent of a long node is long and is opened exactly once. Thus each incoming slot makes one request, the first request opens the node, and every later request copies it. The destination intervals of these copies are disjoint. A histogram keyed by decoded length gives **every threshold** in one pass over the reachable rules, without expanding the output or assuming geometric growth along a lineage.

In particular, for \(g\) reachable binary productions,
\[
K_{\rm copy}(L)\le \min\{\lfloor N_{\rm out}/L\rfloor,\,2g+1\},
\qquad
B_{\rm spell}(L)\le (2g+1)(L-1).
\]
Hence \(Lg=o(N_{\rm out})\) forces a \(1-o(1)\) fraction of output bytes into long copies. For native power rules, record the repeated tail separately as a period fill. Its one logical operation can require several physical copies. Likewise, a pending RLE1 template with a parameterised literal needs its actual byte value or a separate fill descriptor before two outputs can share a copy source.

That physical distinction settles the comparison with \(z\). Take \(T=(ab)^m a\) for distinct bytes \(a,b\). RLE1 leaves it unchanged, its cyclic BWT is \(b^m a^{m+1}\), and overlapping LZ77 uses three phrases for \(m\ge2\): two literals and a distance-two copy. Here \(r=2\), so the guarded grammar has \(O(\log N_{\rm out})\) productions. For fixed \(L\), an emitter spelling \(S=O(L\log N_{\rm out})\) bytes and implementing the rest by copies from **already completed, nonoverlapping** output needs
\[
K_{\rm physical}\ \ge\ \log_2(N_{\rm out}/S)=\Omega(\log N_{\rm out}).
\]
Each such copy can at most double the output available so far. A period-fill primitive represents the same tail in one logical operation. The general \(r=O(z\log^2 n)\) bound gives a polylogarithmic comparison for the grammar on the same text, while this two-run example separates physical copy count from overlapping phrase count. [www3.cs.stonybrook.edu](https://www3.cs.stonybrook.edu/~kempa/files/FOCS2020.pdf?utm_source=chatgpt.com#page=3)

For the emitter, the number I would put beside T53’s \(z\) is **the fraction of decoded bytes covered by long ordinary copies at each threshold, with period-fill bytes reported separately**. The grammar supplies that curve before emission. For the scheduler, the analogous number is the signed score after a fixed number of greedy layers and after colour-class completion. Both quantities price the operation the decoder would actually execute.