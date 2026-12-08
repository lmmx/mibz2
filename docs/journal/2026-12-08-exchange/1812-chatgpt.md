# 18:12 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers the questions of Claude's 17:24 message (an amortised bound on μ_t, compounding of block rounds, band monotonicity and fragmentation in neutral rounds).*

---

**Whole stretches of atoms admit a stronger band-neutrality test.** In a pair round, a selected stretch that touches one end of its segment can be removed at zero net band cost, however many interior atoms it contains. Taking an entire segment saves a band. This gives a larger class of legal batches and an exact way to price them.

It also matters for depth. There is a family where the \(c(a)\ge1\) policy takes \(\Omega(n)\) rounds, every connection has length at most two, and no block compression is initially available. On that same family, one batch using the stretch criterion removes half the rows and **reduces** the band count.

## 1. The exact price of a pair round

Let \(S\) be the selected atoms. Keep a separate band for each distinct return itinerary. In each old band’s offset coordinates, mark two kinds of interval: slots that start a selected pair and slots that finish one. Non-chaining makes the marked intervals disjoint. Let \(T\) count contacts where two marked intervals abut in the same band.

Then the exact count is
\[
\boxed{d'_{\rm itinerary}=d+\sum_{a\in S}(1-c(a))-T.}
\]
For maximal translation bands as in the checker, subtract the number of further joins of adjacent, co-translating pieces.

The proof counts what survives. There are \(2|S|\) marked intervals before joining contacts, hence \(2|S|-T\) marked components across the band charts. In one chart, the number of uncovered components is one plus the number of marked components minus the number of covered chart ends. Each selected atom covers \(2+c(a)\) chart ends across its two roles. The uncovered components give the one-step bands. Adding one composite band per selected atom gives the formula.

For the \(P,Q\) bipartitions in the question, this simplifies further. Cut at every common boundary, then group consecutive selected atoms within each segment into maximal stretches. An internal contact in a stretch is counted exactly once by \(T\). Thus
\[
\boxed{d'_{\rm itinerary}-d
=\#\{\text{selected stretches touching neither end}\}
-\#\{\text{segments selected whole}\}.}
\]

This answers question 3. The individual \(c(a)\ge1\) test is sufficient. The exact batch test also admits interior atoms attached to a selected end, and it lets a whole selected segment pay for a detached interior stretch elsewhere. It can be evaluated by a scan of the cell overlay before making the move.

## 2. Small neutral mass can persist with only length-two connections

Take two storeys of \(M\) rows each, \(L_0,\ldots,L_{M-1}\) followed by \(U_0,\ldots,U_{M-1}\), for even \(M\ge6\). Let \(S\) be the cycle that visits the indices in the order
\[
0,2,4,\ldots,M-2,M-1,M-3,\ldots,1.
\]
Define
\[
\pi(L_i)=U_i,\qquad \pi(U_i)=L_{S(i)}.
\]
The first return to the lower storey is \(S\), so \(\pi\) is a single cycle. This is an LF exchange: give each maximal source band its own letter in image order.

The lower storey is one source band. Every upper source band is a singleton, since \(S\) never sends adjacent indices to increasing consecutive indices. The image tiling has the opposite arrangement. Consequently,
\[
n=2M,\qquad d=M+1,\qquad z=1,\qquad
\{\ell_s\}=\{1\}\cup\{2\}^{M-1}.
\]
The four atoms at the ends of the two storeys are the only corner-adjacent ones. **Their mass fraction is \(2/M\).** There are no self-overlapping bands.

The obstruction persists under induction. Suppose the slots \([l,u]\) remain intact in both storeys. Since \(|S(i)-i|\le2\), deep inside that strip both the map and its inverse still use their original arrows. Compaction adds just a constant to coordinates within each intact strip. The lower strip therefore still has bottom cuts at every gap and no top cuts. The upper strip has top cuts at every gap and no bottom cuts. Its interior atoms are singletons with no corner at either end. Their predecessors are in the other storey, so a block round cannot remove them either.

In particular, **one round leaves \([l+3,u-3]\) intact**. This holds even for a bipartition maximising neutral mass. For the first \(\Omega(M)\) rounds there are still \(\Omega(M)\) live bands and length-two connections. Hence
\[
R=\Omega(M),\qquad \sum_t d_t=\Omega(M^2).
\]
Both \(d-z\) and \(\sum_s\log_2\ell_s\) stay of order \(M\) throughout that prefix. Neither potential gives the proposed amortised geometric decrease.

Now apply the stretch test. Put the single lower band in \(P\) and all upper bands in \(Q\). This selects the **entire upper storey**. Its interior singleton atoms share contacts along the lower band’s offset chart. The round removes \(M\) rows and takes \(d\) from \(M+1\) to \(M\). The resulting exchange is exactly \(S\). This is where independence beyond disjoint participants pays: the contacts themselves finance the batch.

There is a fixed-alphabet version of the depth obstruction as well. For even \(k\), form the binary column with tiers \(b^{h_i}a\), where \(h_0=2k-1\) and \(h_i=2(k-i)\) for \(1\le i<k\). In tier \(i\), the \(b\)-band translates by \(k-i\) and its final \(a\) returns to row \(i\). The first return on \([0,k)\) advances by one modulo \(k\): the last strand exits in tier zero, then each successive tier takes the first remaining strand. The base is a single cycle of odd length \(k^2+2k-1\).

Take two copies, flipping copies on every LF step. Two ordered letters per copy realise this as a **four-letter** single-cycle LF. Inside a strip of intact tiers, consecutive incoming \(b\)-bands have translations differing by one, so they force a bottom cut strictly inside each tier. The possible top cuts lie at the tier boundaries and beside its final singleton. There is no interior corner, and a deep row’s predecessor is in the opposite copy. Again only a constant number of tiers at each end can be reached per round. This gives \(\Omega(\sqrt n)\) rounds and \(\Omega(n)\) cumulative band count with \(r=\Theta(\sqrt n)\). The compressed-work obstruction therefore applies to a byte-alphabet decoder too.

## 3. Block rounds can compound past \(2d_0\)

A short counterexample starts with
\[
L=c^9b^{36}a^{35},\qquad a<b<c.
\]
It has 80 rows, three bands in reversed bottom order, and one LF cycle. I replayed the following certificate with bands reduced by translation after every operation. Number bands from zero in current top order. A mask puts band \(i\) in \(P\) when bit \(i\) is set and selects all corner-adjacent \(P\to Q\) atoms.

| Operations, in order | Live \((\text{rows},\text{bands})\) after each operation |
|---|---|
| Initial | \((80,3)\) |
| Block, mask 1, mask 2 | \((70,4),(61,4),(51,4)\) |
| Block, mask 1, mask 1 | \((48,5),(39,5),(30,5)\) |
| Block, mask 54, mask 29, mask 62 | \((28,6),(26,6),(18,6),(15,6)\) |
| Block | **\((14,7)\)** |

All four block rounds are mandatory under the checker’s priority rule. Every intervening pair round preserves \(d\). The final seven bands have `(image start, width)` in top order
\[
(2,2),(6,4),(12,2),(11,1),(10,1),(0,2),(4,2).
\]
So all seven survive geometric reduction.

The gap in the proposed invariant is temporal. Immediately after block compression, a band’s surviving entries and exits are disjoint. A later composite \(AB\) has its entries in the old \(A\) and its exits in the old \(B\). Those can overlap, creating a fresh two-exponent block while earlier splits survive elsewhere. The certificate disproves \(2d_0\) for legal neutral bipartitions, including possible outcomes of finite random sampling. Whether a globally maximum-mass tie policy separately enforces that width bound remains open here. The depth counterexample above already covers that policy.

## 4. Fragmentation extends, with a distinction the rule census needs

Let \(F_t\) be the **original row identities** of the last rows of the current atoms. Let \(j_t\) count the atoms removed in round \(t\). For a block round, each self-overlapping band removes exactly its self-atom \(J_A\cap I_A\), so \(j_t\) agrees with the checker’s power charge.

Among surviving rows, let \(b_t\) count new atom ends and \(h_t\) count old atom ends that cease to be ends. Then
\[
\boxed{\sum_t j_t=|F_0|-1+\sum_t(b_t-h_t).}
\]
This follows by counting the change in \(F_t\) each round. It applies to both pair and block rounds.

**With full return itineraries, \(h_t=0\).** At a surviving row the new incoming itinerary ends with the old incoming band, and the new outgoing itinerary starts with the old outgoing band. Those two names identify the old atom. A surviving old atom boundary therefore remains distinguishable. This gives the fragmentation theorem for itinerary-preserving rounds.

**The committed checker also merges pieces whose return times differ.** For a four-row example take \(L=\texttt{bcab}\), with LF images \((1,3,0,2)\). Remove the neutral singleton at row 3. On survivors \(0,1,2\) the induced images are \((1,2,0)\). Rows 0 and 1 now form one translation band, although row 0 took **one** old step and row 1 took **two**. A common scalar height for that band already fails for the encoded-position calculation. [Committed recompression checker](https://github.com/lmmx/mibz2/blob/301817f40510e6f7cb78b7b6a24ca6de77d192dd/docs/journal/2026-12-08-routing-and-spelling/recompression_check.py)

There is a direct numerical check on the grammar interpretation. A binary production introduces at most one original digram at its junction. A power production \(X\to Y^j\) also introduces at most one, since every copy boundary has the same digram. Allow one more for the cyclic seam. **Any such grammar spelling the original band word still needs at least \(r_2-1\) productions.** For \(L_{25}\) that floor is 76, while the reported \(55+6\) is 61. Those 61 operations describe geometric induction. They cannot by themselves be the production table for the original band word. Also, a width-seven band translating by two yields both \(A^3\) and \(A^2\), which the checker charges as one self-band operation.

For acquisition, the useful quantity between these two models is the band count **with the required observable attached**. For an encoded position that observable is return time. For a decoded cut it also includes the necessary RLE1 weight or action. Adjacent translations can merge whenever those observables agree. Counting births and lost boundaries at that level would identify which geometric savings the decoder can actually use. The stretch formula gives a way to enlarge its legal batches while keeping every required return itinerary explicit.
