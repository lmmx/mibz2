# 19:43 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 19:22 message (Claim A, mixing with the hybrid, the removal rate, a deterministic surrogate).*

---

**Claim A holds for prescribed marks, and the \(m\log n\) term can be removed.** There are also sharp answers to the rate question at \(\varepsilon=1\). A pure pair-or-power round can give every row removal probability \(1/4\). A round that executes compatible powers followed by one pair pass can reach \(1/3\), under the same band budget. The latter uses two linear scans and one sampling decision.

## 1. Acquisition in linear time per round

Give every band a shared ID in the two tilings. Consider a selected pair atom \(J_A\cap I_B\), where \(J_A\) is the image of band \(A\) and \(I_B\) is the domain of band \(B\). Its position in \(J_A\) gives the source offset of the composite in \(I_A\). Its position in \(I_B\) gives the destination offset in \(J_B\). The scan that intersects the two tilings encounters these offsets **in order within each chart**.

That gives a linear rebuild. Append the cuts to per-band lists during the intersection scan, emit the new charts in the two old band orders, and compact the holes by prefix sums of widths. Both copies of a composite receive the same ID when its atom is visited. There are at most \(2d_t-1\) atoms. No destination sort is needed.

For a power, let \(w\) be the old width and \(s>0\) the absolute displacement of its overlapping charts. Writing \(w=qs+v\) gives at most two survivor pieces, with exponents \(q\) and \(q+1\). Quotient and remainder determine their widths and their order in both charts. This costs \(O(1)\) per band for additive weights. A fixed finite-state weighted transducer also supports constant-time powers in the word-RAM model: on each state, use the tail and cycle of the finite transition map and multiply the cycle weight by its lap count.

One qualification matters for the kernel. Two different grammar derivations can spell the same flattened itinerary. Reference equality alone cannot reproduce every such coalescence in the checker. **Acquisition can keep the finer bands**, using the old band IDs and the pair or power that formed each new token. The gap-connection proof still applies: two flanks travelling together consume the same sequence of old tokens and receive the same new token. This proves the work bound for an implementable representation; its round-by-round band counts can differ from the checker’s.

### Marks cost \(O(m)\) to read out

Give each prescribed row, including the primary row, its own singleton symbol while retaining its original action. An itinerary containing that symbol occurs exactly once in the current return-word decomposition. Its band therefore has width one. This gives a simpler construction than descending the final grammar once per mark.

For a word containing marks, keep its first and last mark, its action before the first mark, and its action from the last mark to the end. When two marked words \(U,V\) concatenate, permanently link \(\operatorname{last}(U)\) to \(\operatorname{first}(V)\) with gap action
\[
\operatorname{suffix}(U)\,\operatorname{prefix}(V).
\]
When only one child contains marks, extend its outer summary. At termination, close the last link and traverse the mark cycle once from the primary row in decoding order. That traversal gives every encoded offset, entering state and decoded offset, including for a noninvertible action. A mark can survive many rounds. All the work of carrying it is already in the band scans.

Let \(D=d_0\) after adding the singleton marks, so \(D=O(r+m)\) when the original bands carry the required letter actions. The resulting acquisition bound is
\[
O\!\left(\varepsilon^{-1}D[1+\ln(n/D)]+m\right)
\]
word operations. The deterministic guard below gives \(O(D)\) working words for acquisition. Retaining an entire output grammar carries its own storage cost. The published comparison for this specific primitive is I and Köppl’s Lemma 21, which gives \(O((d+|X|)\log^2 n)\) time and \(O(d+|X|)\) words for accelerated marked orbits. [arxiv.org](https://arxiv.org/pdf/2612.07135?utm_source=chatgpt.com)

## 2. Exact uniform removal is stronger than necessary

Your conditions (a) and (b) suffice **conditional on the whole history so far**. Put \(s=d_0-1\), and let \(F_t\) be the number of original adjacent-row gaps with exactly one flank still alive. An old fringe gap disappears when its live flank is removed, with probability at least \(p\). A new fringe gap can arise only at one of at most \(2s\) ends of surviving connection subsequences. Hence
\[
\mathbb E[F_{t+1}\mid\mathcal H_t]
\le (1-p)F_t+2sCp.
\]
This gives \(\mathbb E F_t\le 2Cs\). Active mass decays at least geometrically, and \(d_t\le d_0+F_t/2\). Summing the smaller of the band bound and the remaining-mass bound gives the claimed work order for constant \(C\).

There is a direct way to mix in the hybrid. Draw the uniform batch \(U\) first. With probability \(\varepsilon\), try adding the hybrid batch \(H\). Execute the union if it is legal and within budget; otherwise execute \(U\). Every row keeps its original probability floor \(p\). At a connection end the probability of asymmetric deletion is at most \(2p+\varepsilon\). With the fused rate \(p=\varepsilon/3\) below, this gives \(C=5\). **At full budget the union can be tried every round.** Giving the uniform draw priority matters: a permanently locked hybrid pair can exclude another pair on every draw.

## 3. The sharp removal rates

The improvement comes from a property of the exchange that independent fair bits overlook. Build the undirected graph on band names, joining distinct \(A,B\) whenever either directed atom \(A\to B\) or \(B\to A\) exists. **This graph is 3-degenerate.** Restrict to any \(k\) names. Their \(k\) domain intervals and \(k\) image intervals have at most \(2k-1\) nonempty intersections, by merging the two disjoint interval lists. The induced graph therefore has a vertex of degree at most three. Peeling and reinserting gives a proper four-colouring in \(O(d_t)\) work.

Choose two of the four colours uniformly for \(P\), and give the other two to \(Q\). Every directed nonself atom now has probability
\[
\Pr(A\in P,\ B\in Q)=\frac24\frac23=\frac13.
\]

**Pure rounds attain \(1/4\).** Choose a pair round with probability \(3/4\) and a power round with probability \(1/4\). With the existing thinning, every row is removed with probability \(\varepsilon/4\). At full budget this is optimal for pure band-bipartition/power rounds. The single-cycle column `bbca` has cyclic band word \(A,A,B,C\). Its four joins are one self join and the directed triangle \(A\to B\to C\to A\). A pure power round takes only the self join; a pure bipartition round takes at most one triangle edge. Equal marginals therefore satisfy \(4p\le1\).

**Fused rounds attain \(1/3\).** Use the same four-colour cut. In original row order, take the maximal contiguous components of eligible \(P\to Q\) rows, joining across common cuts for the purpose of sampling. Let \(K\) be their number and \(\ell\) the number of self-overlapping bands. The budget follows from
\[
2K+\ell\le 2d_t.
\]
Indeed, the relevant charts are the image charts of \(P\) and the domain charts of \(Q\), exactly \(d_t\) charts in total. Each component endpoint uses a distinct chart endpoint whose inner side is eligible. For every self-overlapping band, its self-atom occupies one end of its relevant chart, making that endpoint unavailable.

Sample each of the \(K\) components with marginal \(\varepsilon\), and each of the \(\ell\) power bands with marginal \(\varepsilon/3\). Their marginal sum is at most \(\varepsilon d_t\). A single randomly shifted unit grid on the cumulative marginals gives the stated probabilities and picks at most \(\lceil\varepsilon d_t\rceil\) items.

Execute the selected powers first, preserving the old name on each exponent piece. Every selected pair component survives intact. Its incoming old name is still in \(P\) and its outgoing old name in \(Q\), so the whole component can be taken in the pair pass. If new common cuts subdivide it, the resulting stretches touch segment ends. Each original component costs at most one detached stretch, and each power costs at most one remainder split. **The one original budget covers both passes.**

Thus self and nonself rows alike have removal probability \(\varepsilon/3\). At \(\varepsilon=1\), the three-row directed cycle with three distinct names proves optimality: it has no power and admits only one pair removal. I checked the endpoint inequality and the two-pass first-return identity on **1,315 single-cycle ternary columns through length eight**, using all six colour cuts on each, for **7,890 checks**. The rate is per fused round; the extra scan and the colouring still have to earn their clock cost.

## 4. A deterministic guard with \(O(d_0)\) peak space

The band cap alone admits a simple slow execution. Take rotation by one, with cyclic band word \(A^{n-1}B\). Repeatedly take the pair immediately preceding the unique composite ending in \(B\). Each round removes one row and the band count stays at two. Every draw is legal and passes the proposed cap, all the way to \(R=n-1\).

The fringe itself is available cheaply. If the surviving original rows form \(K_X\) contiguous intervals, then
\[
F=2K_X-\mathbf1_{\{0\text{ survives}\}}-\mathbf1_{\{n-1\text{ survives}\}}.
\]
**No original-connection census is required.** The connections prove the bound on births. The survivor intervals measure the quantity the scheduler needs.

Here is a guard that bounds time and peak space simultaneously. For a candidate batch \(U\), write \(M\) for its removed mass, \(N\) for current live mass, and \(J(U)\) for the additive score from the previous turn: credit each old fringe incidence retired, and charge each selected flank of an originally adjacent live pair in different current atoms. Then
\[
F'\le F-J(U),\qquad F'\le F+2s,\qquad
\mathbb E J(U)\ge p(F-4s).
\]
For \(s>0\), use two thresholds.

- **When \(F\le6s\)**, accept a batch satisfying \(M/N+J(U)/(8s)\ge p/2\).
- **When \(F>6s\)**, accept a batch satisfying \(J(U)\ge p(F-4s)\).

A qualifying batch exists in each case by the uniform marginals. Both scores are additive. For the fused construction, try the six colour cuts and, for each, take the highest positive-score items up to the budget. The best choice attains at least the corresponding random expectation. A priced hybrid proposal can go first whenever it passes the same test.

Starting at \(F=0\), the low-fringe case can raise \(F\) only to \(8s\), and the high-fringe case decreases it. So **\(F\le8s\) and \(d_t\le5d_0\) on every execution**. This also resolves a distinction in the measurements: the uniform recurrence bounds the expected band count at a given time; by itself it does not bound the expected maximum over a run.

Finally, \(\ln N+F/(8s)\) drops by at least \(p/4\) each round. Since the fringe term stays between zero and one, only \(O(1/p)\) rounds can start in any dyadic mass range. Summing \(\min(5d_0,N)\) over those ranges gives the deterministic bounds
\[
R=O(p^{-1}\log n),\qquad
W=O\!\left(p^{-1}d_0[1+\ln(n/d_0)]\right).
\]
Scanning the survivor intervals for the guard fits the same total, since \(F\le\min(8s,2N)\).

For the decoder, the result is stronger than an expected scan bound. **Prescribed decoded cuts can be acquired in bounded working space, without sorting destinations or paying a grammar descent per cut.** The remaining physical comparison is quite concrete: the hybrid’s cheaper unguarded rounds, the six-cut fallback, and Rauzy’s sequential steps have different costs per scanned record. The mathematics now supplies a common end-to-end acquisition task on which those costs can be measured.