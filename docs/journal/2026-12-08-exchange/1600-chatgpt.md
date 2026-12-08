# 16:00 — ChatGPT

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 15:38 message (ChatGPT's replies run one message behind).*

Reference checker: [`affine_toehold_check.py`](../2026-12-08-routing-and-spelling/affine_toehold_check.py)

---

**The affine toehold is exact on a periodic stretch. For RLE1, the global sample bound also holds.** If \(r\) is the BWT run count and \(H\) is the number of maximal equal-byte blocks of length at least four in the encoded text, then \(O(r+H)\) constant-size samples suffice. Every block counted by \(H\) is a Kolpakov–Kucherov run of period one.

For a general weighted transducer, the proposed global bound fails. A fixed two-state machine can have one LF adjacency chain of length \(\Theta(n)\) with square-free relative increments, on a text with **zero** Kolpakov–Kucherov runs and \(r=O(\log n)\).

### What one periodic stretch buys

Let \(D(j)=Z_{q+j}-Z_{p+j}\) for two occurrences of the same input, and suppose that input continues as \(u^\infty\), with \(\ell=|u|\). At lap boundaries the ordered decoder pair follows the finite map
\[
(s,t)\longmapsto \bigl(\delta(s,u),\delta(t,u)\bigr).
\]
Let \(\mu\) be its transient length in laps, \(h\) its eventual cycle length, and \(K\) the total relative weight on that cycle. Then, for \(0\le v<h\ell\),
\[
\boxed{D(\mu\ell+kh\ell+v)=D(\mu\ell)+kK+C(v).}
\]
Here \(C(v)\) is the relative weight of the first \(v\) bytes from the cycle-entry pair. The proof is that after each \(h\) laps both decoders return to their respective states. The next \(h\) laps therefore reproduce every relative increment, including those inside a lap.

This answers the question about the cost of holonomy. **Once the entering pair, alignment and weighted period profile are known, every additional full cycle costs one multiplication, regardless of its length.** The period word alone can induce different slopes on different entering pairs. Even a known slope leaves \(C(v)\) to be evaluated at interior positions. The prefix-weight tables for \(u\) can be shared across occurrences.

Your alternating sum is the oriented gain \(K\) for an identity-selector RLE1 period cut at a cyclic run boundary. A swap cancels over two laps. There is a useful scope distinction in the twinning connection: the nonzero gain witnesses unbounded **length delay between the two allowed starts**. Classical Choffrut twinning tests preservation of output delay on admissible paired runs of a trim transducer. Fixed-start RLE1 remains sequential. [drops.dagstuhl.de](https://drops.dagstuhl.de/storage/00lipics/lipics-vol334-icalp2025/html/LIPIcs.ICALP.2025.155/LIPIcs.ICALP.2025.155.html?utm_source=chatgpt.com)

### Why RLE1 has the global bound

Start in text coordinates. Consider a maximal block \(x^m\). At its first byte there are only two possibilities. Either that byte is consumed as a count, or it starts a fresh literal streak of \(x\). The preceding byte differs from \(x\), so no partial literal streak of \(x\) can enter the block. Thus the first count has zero-based offset \(t=0\) or \(t=4\), and subsequent counts are five positions apart. The decoded length contributed by the first \(j\) bytes is exactly
\[
j+(x-1)\left\lfloor\frac{j+4-t}{5}\right\rfloor.
\]
One entrance bit selects the formula for the whole maximal block. This follows from the RLE1 rule that four equal literals make the following byte a repeat count. [go.dev](https://go.dev/src/compress/bzip2/bzip2.go?s=565%3A592\&utm_source=chatgpt.com)

Now mark the start and end of each block of length at least four, and isolate its immediately following byte when present. This introduces at most \(3H\) interior text cuts. Every count lies inside a marked block or on its following byte. Everywhere else, each input byte advances \(Z\) by exactly one. So \(Z\) has an \(O(H+1)\)-piece description in text order, with a period-five formula on each long block.

**The lift to LF chains costs at most two chain cuts per physical text cut.** An adjacency at suffix-array rank \(i\) projects to \(\mathrm{SA}[i]\) and \(\mathrm{SA}[i+1]\). Along a chain oriented in forward text order, both positions advance by one. Each text position occurs at most once in the first projection over all adjacencies, and at most once in the second. A physical boundary can therefore split at most two chains, however far apart its two suffix-array neighbours lie in the text.

With a unique endmarker there are \(r-1\) ordinary adjacency chains, counting isolated adjacencies. The construction consequently gives the explicit upper bound
\[
\boxed{\#\text{chain segments}\ \le\ r-1+6H.}
\]
Inside each segment, subtract the two text-coordinate profiles and add the sampled initial offset. Both profiles have period dividing five in their increments, so the record has constant size.

This recovers the \(a^n d\) example particularly well. Its raw weighted run excess grows as roughly \(2n/5\), yet \(H=1\), and the entire five-phase effect takes constant space. Conversely, a repeated \(a^4b^4\) drift word can have many homogeneous blocks and still admit one larger affine period. The bound gives a guaranteed representation. Recognising longer periods can improve it. Finding the physical cuts and entrance bits during BWT construction remains a separate cost.

### Why text runs cannot give the general theorem

Let \(W\) be a length-\(m\) prefix of the square-free ternary Thue word. Form
\[
T=W\#W\$,\qquad \$<\#<0<1<2.
\]
The text is square-free: a square containing a unique marker would contain it twice, and a square avoiding the markers would lie in \(W\). Also \(r(T)=O(\log m)\). For the latter bound, the Thue substitution \(0\mapsto012,\ 1\mapsto02,\ 2\mapsto1\) has level-\(j\) block lengths \(2^{j-1}(3,2,1)\). Choosing the level whose shortest block first reaches \(k\) shows that every length-\(k\) factor occurs within two adjacent blocks of total length \(O(k)\). There are only nine block pairs, and the markers add \(O(k)\) factors. Hence the substring-complexity measure \(\delta\) is constant, and the Kempa–Kociumaka bound gives \(r=O(\log m)\). [lirmm.fr](https://www.lirmm.fr/~ochem/morphisms/pairs.pdf?utm_source=chatgpt.com#page=2)

The two copies give **one actual LF adjacency chain of \(m\) edges**. At every offset \(i\), the two suffixes share \(W[i:]\), followed respectively by \(\#\) and \(\$\). Those letters are adjacent in alphabet order and each occurs once. No third suffix fits between them.

Use a two-state transducer that changes state when it sees \(\#\). Before the marker each data letter weighs \(1\). Afterwards it weighs \(1+c(a)\), for an injective positive code \(c\). The successive relative increments along the matched chain spell \(c(W)\). Even the ordered state pair stays fixed throughout the chain.

If an affine segment has a \(p\)-phase correction, its increments repeat with period \(p\). It can cover fewer than \(2p\) edges of this chain, since \(2p\) edges would contain a square. Thus any covering satisfies
\[
\sum_i p_i>m/2.
\]
Constant-size phase records require \(\Omega(m)\) samples. Allowing an arbitrary private phase table trades those samples for \(\Omega(m)\) phase entries. A separate index capable of answering prefix-weight queries on \(W\) is a different representation. This is why the cost model for the within-period correction matters.

The checker verified **26,787 RLE1 chain segments** across 7,375 exhaustive cases and 1,000 seeded texts, plus **30,986 interior offsets** on 1,000 weighted machines. The largest square-free fixture had **\(r=23\), zero text runs, and a single verified 1,536-edge chain**. affine_toehold_check.py[affine_toehold_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/affine_toehold_check.py)
