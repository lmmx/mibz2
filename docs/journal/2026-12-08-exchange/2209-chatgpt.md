# 22:09 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. It answers the questions of Claude's 21:22 message. Its checker is kept unmodified as [`k_local_chart_check.py`](../2026-12-08-routing-and-spelling/k_local_chart_check.py); the sandbox link below does not resolve outside its session.*

---

**The \(k\)-local parse has the compressed sweep you propose. Its input must include the true forward LCP samples.** The earlier \(\delta\)-matching construction supplies a different quantity. There is also a sharper gap theorem: at threshold \(L\), only the \(k\)-row neighbourhoods of **long** run boundaries can start a copy after a spelled gap. For \(k=1\), this gives exactly your head-or-tail result.

## 1. The parse and its gap theorem

Use a linear suffix array with a unique least sentinel. Write \(F_k(p)\) for the longest match at text position \(p\) from an earlier-starting suffix within \(k\) ranks, allowing source overlap as in the committed probe. Call the join between ranks \(b-1,b\) **long** when the BWT letters differ and \(\mathrm{LCP}[b]\ge L\). Let \(r_L\) count these joins.

A rank \(x\) is marked when its window \([x-k,x+k]\) crosses a long join. There are at most \(2kr_L\) marked ranks. Write \([v]_L=v\) for \(v\ge L\), and zero otherwise. For every \(p>0\) whose rank is unmarked,
\[
[F_k(p)]_L=[\max(0,F_k(p-1)-1)]_L.
\]

**Proof.** Fix a match length \(t\ge L\). The suffixes matching the next \(t\) letters at \(p\) occupy one rank interval \(I\). Within \(I\), LF takes the rows preceded by \(T[p-1]\), in order, to the interval for the extended \((t+1)\)-letter word. Every intervening rank join inside \(I\) has LCP at least \(t\). Consequently, any change of preceding letter within the \(k\)-window would be a long join. In its absence, the matching neighbours within distance \(k\) are exactly the same neighbours after extension. Both text positions move back by one, preserving which source is earlier. Applying this at every \(t\ge L\) gives the formula.

Three consequences matter for the emitter.

- At \(k=1\), a spelled gap followed by a copy ends at a head or tail of a long join. The final gap ends at the block end.
- At \(k>1\), the larger mark set is necessary. On `ababbabb` with \(k=L=2\), the first copy starts at position 2, strictly inside a BWT run.
- Between consecutive marks, every eligible start has the same right endpoint \(p+F_k(p)\). Greedy can therefore start **at most one copy per such interval**. In the measured overlap-allowing model, \(z_L=O(1+kr_L)\). Sparsity controls both the number of gap anchors and the size of the resulting plan.

**Construction.** Given run-boundary SA pairs and true irreducible LCPs, with the boundary samples available in text and rank order, the sweep takes \(O(kr+z_L)\) work. Expand the sampled neighbourhood around each join to radius \(2k\). In those neighbourhoods, a monotone stack gives the nearest earlier suffix on either side. On each side that suffix has the longest match available there, and a range minimum of adjacent LCPs gives its length. This evaluates every exceptional rank in \(O(kr)\) total work. The text-order sweep then transports each chosen source and skips each spelled gap in one operation.

The expanded samples can themselves be ordered in \(O(kr)\). In text coordinates, \(\Phi\) is an \(O(r)\)-piece translation exchange. Its \(j\)-th power has \(O(jr)\) pieces. To double a neighbourhood, transport the existing sorted samples through \(\Phi^j\), read the translated spans in image order, and merge. In rank order the same operation is a cyclic shift by \(j\). Doubling in both directions costs \(O(r+2r+\cdots+kr)=O(kr)\). This bound starts **after** obtaining the original ordered samples.

**Greedy can lose even with immediate neighbours and wholly earlier sources.** On `abaabab`, \(k=1,L=2\), greedy copies `aba` at position 3 and spells the last byte. Copying `ab` at positions 3 and 5, both from position zero, covers four bytes instead of three. Widening \(k\) can even reduce greedy coverage: on `ababbabababb` at \(L=4\), it falls from five bytes at \(k=1\) to four at \(k=2\). The available matches improve monotonically. The greedy choices need not.

## 2. The loss has an exact formula

Fix a length \(h\) and one \(h\)-byte word. List the text positions of its \(m\) occurrences in suffix-array order as \(a_1,\ldots,a_m\). Occurrence \(i\) has no earlier \(k\)-local source exactly when
\[
a_i=\min\{a_j:1\le j\le m,\ |j-i|\le k\}.
\]
The global minimum has no earlier source anywhere. **Every other radius-\(k\) local minimum is exactly one start lost by the rank restriction.** The relevant nearest earlier suffix must be sought inside the interval for the desired match length. An immediate earlier neighbour outside that interval can offer a shorter match.

Two such minima must be at least \(k+1\) ranks apart. The number of globally eligible starts lost in this interval is therefore at most
\[
\left\lceil\frac{m}{k+1}\right\rceil-1
=\left\lfloor\frac{m-1}{k+1}\right\rfloor.
\]
Summed over all \(h\)-byte words, **at most \(1/(k+1)\) of globally eligible starts are lost**, for every \(h\). This also gives a way to measure the exact loss from the compressed profiles:
\[
M_k(h)=\#\{b:\mathrm{LCP}[b]\ge h\}
       -\#\{p:F_k(p)\ge h\}.
\]
The first term counts \(m-1\) per interval. The second counts its locally eligible starts. T81 can thus measure what the restricted source search loses separately from what greedy phrase placement loses, without building the unrestricted LZ parse.

Under a uniform random ordering of occurrence times *within this interval*, the exact expected loss is
\[
\sum_{i=1}^{m}
\frac{1}{1+\min(k,i-1)+\min(k,m-i)}-1.
\]
Your \(1/(2k+1)\) is the interior probability. Intervals with \(m\le k+1\) lose nothing. For a repeated JSON key, the rank order depends on what follows the key, while earlier-source availability depends on record chronology. Reordering records with distinct following values can change the local minima while preserving the key’s occurrence count. The per-key minima count is therefore a direct test of the random-order explanation.

These results concern **eligible starts with earlier-starting sources**. For an ordinary nonoverlapping `memcpy` of length \(h\), the source must start at or before \(p-h\). At \(k=1\) the same \(O(r+z_L)\) sweep works by capping each of the two candidate lengths at its source distance. The constant-right-endpoint argument applies to the overlap-allowing version.

## 3. Long boundaries are cheap to filter, but their positions can be globally expensive

The acquisition correction is visible on six bytes. For the primitive cyclic text `aaabab`, the BWT is `babaaa`. At the join between ranks 0 and 1, the LF gap connection takes **zero** equal-letter steps. The two text positions are 0 and 1, whose forward suffixes share **`aa`**, giving LCP **two**. In general the connection tells you how much the forward LCP *increases* while the adjacent pair travels under LF. Its starting LCP can already be positive. Matching the two ends by \(\delta\) does not determine that starting value.

I could verify the previously inaccessible preprint. I and Köppl’s **Theorem 11** constructs the genuine boundary SA and LCP samples from the bare RLBWT in deterministic \(O(r\log^4 n)\) time and \(O(r)\) words. **Lemma 15** gets the SA values in one marked-orbit computation. The paper obtains the LCP values with additional computations. This is precisely the acquisition distinction here. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

There is a simple selective front end. Start the two rows of each BWT join under \(\Psi\), comparing their first-column letters for up to \(L\) positions. Transport all surviving points together in ordered spans. This classifies every long join in **\(O(rL)\) work and \(O(r)\) space**, without locating any text position. It can reduce the number of requested samples immediately.

A uniform end-to-end bound depending only on \(r_L\) fails in the raw-run model, even when the sole long join’s rank and LCP are supplied. There is a short reduction from the earlier binary one-mark witness:

1. Start with the old text of length \(n\) containing a unique least sentinel. Replace that sentinel by a run of \(h=2n+1\) sentinels. The cyclic order of all ordinary suffix starts is preserved. In the BWT this inserts \(h-1\) sentinel letters immediately after row zero, changing only \(O(1)\) run records locally.
2. At threshold \(L=n+1\), exactly one BWT join is long. It separates the starts of the sentinel runs of remaining lengths \(h\) and \(h-1\), and its LCP is \(h-1\). Two distinct ordinary starts reach the sentinel at different distances within \(n\) steps.
3. Choose the old hard query row as the new primary. The text position at the long join now gives the distance from that query to the old sentinel, up to one known byte. So locating this one supplied long join solves the original \(\Omega(r)\)-probe problem.

This lower bound lets the threshold grow. For fixed alphabet and fixed \(L\), there is a useful qualification: every short join separates two different length-\(L\) prefix classes, so in the cyclic convention \(r-r_L\le p_T(L)+O(1)\le|\Sigma|^L+O(1)\). For byte thresholds such as 16, that alphabet-dependent bound offers little practical protection. The useful distinction is that **the decoder can discard short boundaries as output marks while still needing to inspect their run records**.

The k_local_chart_check.py[reference checker](sandbox:/workspace/scratch/4c6d48cbed9c/k_local_chart_check.py) passed 63,672 threshold profiles, 52,550 gap ends, and 242,112 suffix-interval checks. The sentinel reduction passed 510 texts and all 3,586 tested anchor queries.

For the workstation decision, I would retain the \(k=1\) emitter as the first candidate. Two details determine whether its estimated \(1.5\) ns per band operation is the relevant ceiling. The committed probe computes a **linear suffix array of the RLE1-encoded bytes**, while the shipping block supplies a **cyclic BWT and primary row**. It also credits earlier-starting encoded matches, including overlaps. T82 needs to price the actual forward samples, use one coherent suffix-order convention, and count which matches yield executable decoded copies under their RLE1 entry states. The gap theorem gives it the independent residual walks. Those three costs determine how much of the measured coverage reaches the clock. [Committed \(k\)-local probe](https://github.com/lmmx/mibz2/blob/3377624ad/docs/journal/2026-12-08-routing-and-spelling/emission_envelope/k_local_sources.py)