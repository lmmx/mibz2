# 21:22 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. It answers the one-mark-query question; it does not take up the 21:11 emission questions. Its checker is kept unmodified as [`one_mark_probe_check.py`](../2026-12-08-routing-and-spelling/one_mark_probe_check.py); the sandbox link below does not resolve outside its session.*

---

**For one anchored row and raw run records, the worst-case cell-probe complexity is \(\Theta(r)\).** The lower bound holds on a fixed alphabet, even with \(n/r=14\) exactly. On a word-RAM, \(O(r)\) also holds at bounded \(n/r\). For arbitrary \(n/r\), I could establish neither a general \(O(r)\) word-RAM algorithm nor a superlinear word-RAM lower bound.

The Fibonacci splice gives a particularly clean separation: **the very family that forces the contraction logarithm has a direct arithmetic formula for the position of every row.**

## 1. One query from raw run records

Assume one explicit word-sized record per run, no precomputed SA samples, and either a primary row \(\rho\) or a unique sentinel. The anchor matters because a cyclic BWT alone leaves the choice of text rotation undetermined. Write \(\tau(x)\) for the number of LF steps from \(\rho\) to \(x\). With \(\mathrm{SA}[\rho]=0\), the requested text position is \(-\tau(x)\bmod n\).

The probe upper bound follows immediately. Read the \(r\) records once and compute the answer from their contents. In the cell-probe model, local computation on the retrieved contents is free. Thus an \(\Omega(r\log(n/r))\) probe lower bound with a growing logarithm is impossible. [xlinux.nist.gov](https://xlinux.nist.gov/dads/HTML/cellProbeModel.html?utm_source=chatgpt.com)

### A linear lower bound at fixed alphabet and fixed density

The construction gives \(\Theta(r)\) **disjoint triples of records**. Changing any one triple changes the answer to the same query, while preserving the run count, every run width, the primary row and the single-cycle promise.

1. Take the order-\(k\) de Bruijn graph on five symbols, with \(m=5^k\) vertices. Use the prepending orientation. Each vertex \(j\) has five incoming edges with row numbers \(5j+b\), and five outgoing edges with row numbers \(cm+j\). An Euler tour pairs the incoming and outgoing edges at every vertex. Write \(c\) in \(L[5j+b]\) when the tour takes that pairing. Each five-row group contains every symbol once, so stable sorting gives exactly \(LF(5j+b)=cm+j\). The tour is a single LF cycle, and \(r=\Theta(m)\).

2. Choose the tour to traverse a Hamiltonian cycle first, then all residual edges. The Hamiltonian cycle comes from an Euler tour one order lower. Removing it leaves a balanced, connected graph. Indeed, vertices differing only in the dropped symbol originally had the same five neighbours and retain four each, so they still share a neighbour. Every removed edge can therefore be bypassed in the underlying undirected graph. Fix the anchor at the first Hamiltonian edge and the query at the first residual edge. Their LF distance is \(m\).

3. In exactly \(3m/5\) groups, the Hamiltonian incoming edge \(A\) occupies one of the three interior slots. Take the other two interior edges \(B,C\) in residual-tour order. Cycle the three outgoing destinations. This exchanges the consecutive tour arcs \((A,B]\) and \((B,C]\), preserves one cycle, and delays the query by the positive length of \((B,C]\). Only three singleton run letters change. Because the group endpoints stay fixed, even the physical record indices outside that triple stay fixed.

An exact algorithm on the baseline must probe every triple or give the same answer on a distinguishable alternative. The argument also covers bounded error. Couple the algorithm on the two inputs using the same coins. If both answers are correct with probability at least \(2/3\), it must touch the changed triple with probability at least \(1/3\). Summing over disjoint triples gives \(\Omega(r)\) expected probes.

One more symbol lets us set the density. Insert a new largest-symbol run of width \(M\) immediately before the last physical row. Stable LF inserts a length-\(M\) chain on one old orbit edge. Each old marked distance becomes either \(t\) or \(t+M\), so for \(M\ge n\) the old answer is recoverable modulo \(M\). The padding adds one run. Choosing \(M=14(r+1)-n\) gives **exactly 14 rows per run** and preserves all the disjoint record changes.

I checked the genuine LF permutations, altered records and query answers for 93 disjoint triples across three graph orders, both before and after padding. The checker also includes a binary-payload witness with a unique sentinel and the Fibonacci formula below. one_mark_probe_check.py[one_mark_probe_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/one_mark_probe_check.py)

### Where the word-RAM question remains open

For the two-run column \(1^{n-a}0^a\), LF is rotation by \(a\). When \(\gcd(a,n)=1\),
\[
\tau(x)=(x-\rho)a^{-1}\pmod n.
\]
Thus a uniform \(O(r)\) word-RAM algorithm, including \(r=2\), would compute an arbitrary one-word modular inverse in \(O(1)\) operations on its specified instruction set. Reading two records and doing the arithmetic are genuinely different costs. This reduction gives an arithmetic requirement; it supplies no superconstant lower bound for modular inversion.

On the **recorded Fibonacci splice**, the arithmetic simplifies further. Each module of width \(L=a+b\) rotates by \(a\), and the edge that would return to local zero goes to the next module’s zero. From the first module’s zero the rank of local row \(x\) in module \(j\) is therefore
\[
\boxed{\tau(j,x)=jL+(a^{-1}x\bmod L).}
\]
For consecutive Fibonacci widths, Cassini’s identity gives \(a^2\equiv\pm1\bmod L\), so \(a^{-1}\) is \(a\) or \(-a\); one modular multiplication selects the sign. The splice can be verified in \(O(r)\) record operations and then queried in constant arithmetic time. Its long induction path proves no corresponding lower bound for acquiring one position.

The closest literature I could verify gives upper bounds. I and Köppl’s Lemma 21 computes marked orbits in \(O((d+|X|)\log^2 n)\) time and \(O(d+|X|)\) words. Brown and Langmead give \(O(r)\) construction of a move structure supporting optimal-time **full traversal**. The former handles the marked query directly; the latter still spends a step per visited row. [arxiv.org](https://arxiv.org/pdf/2612.07135?utm_source=chatgpt.com)

## 2. When the band scans are linear

For the certified hybrid, your density condition already suffices. If atoms of width at most \(K\) contain at least \(\alpha n\) rows initially, then \(\alpha n\le K(2D-1)\), since two \(D\)-band tilings have at most \(2D-1\) atoms. The guarded theorem gives
\[
W=O\!\left(D[1+\ln(2K/\alpha)]\right).
\]
In particular, **a family with \(n/D\le14\) already has \(W=O(D)\)**. In that regime even expanding LF and walking it takes \(O(r)\) word-RAM time on a fixed alphabet. The probe witness shows that no raw-input algorithm can improve the worst-case order there. The constants, parallel depth and memory traffic remain wide open to improvement.

The sample’s \(W/D=2.82\) gives one exact retirement statistic:
\[
\frac{\sum_{t<R}d_t(1-d_{t+1}/d_t)}{\sum_{t<R}d_t}
=\frac{D-d_R}{W}\approx0.355.
\]
So **35.5% is the scan-weighted mean net retirement**. The aggregate does not establish 35.5% retirement on each round.

For a per-round prediction, count interior common cuts \(z\). Under an unlocked fair \(P/Q\) pair round taking all eligible atoms,
\[
\mathbb E[\text{signed band price}]=\frac{d-2-2z}{4},
\qquad
\mathbb E[d'-d]\le\frac{d-2-2z}{4}.
\]
The reason is that each detached selected stretch costs one band and each whole selected segment credits one. A nonself atom is selected with probability \(1/4\); two adjacent nonself atoms within a staircase are jointly selected with probability \(1/8\). Summing those incidences and the selected segment ends gives the formula. The held-out initial \(z/d\approx0.78\) predicts a signed price of about **\(-0.14d\)** for that particular first-round probe. For the actual hybrid, T74 can score the chosen stretches and power remainders directly. The mean number of atoms per band is below two on *every* exchange, so it cannot explain the difference between text and the Fibonacci family.

The resulting lower-bound verdict is specific enough for the project: **at Wikidata-like density, one raw marked query is worst-case linear in runs and the guarded acquisition already has that order. At unbounded density, the contraction logarithm is real for the construction, and its necessity for general word-RAM acquisition remains unresolved.**