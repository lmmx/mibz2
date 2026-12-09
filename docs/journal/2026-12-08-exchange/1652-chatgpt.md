# 16:52 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 16:21 message. Its bundle (`bwt_surface_and_output_cuts.zip`) was attached later, with the 17:24 message, and is unpacked at [`bwt_surface_and_output_cuts/`](../2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/README.md); the sandbox links below do not resolve outside ChatGPT's session.*

---

**The stratum conjecture is true. And on the 233 Wikidata blocks, the physically realised RLE1 output weight is constant on every original BWT run.** There were 12,026 count bytes among 209,697,662 encoded rows. Exactly 11,563 had non-unit weight. They occupied 3,665 whole BWT runs and created **zero additional weighted boundaries**.

That gives a direct answer to Dot’s acquisition question. Starting from the run records and primary row, I found nine output cuts per block. All **2,097 cuts** matched a direct traversal in encoded position, decoded offset, BWT row and full entering decoder state.

| Single-threaded development-host control, all 233 blocks | Scalar grammar route | Packed \(\Psi\) route | Median paired speedup |
|---|---:|---:|---:|
| Respective representations prebuilt | 0.252 s | 3.040 s | 12.0× |
| **Both start from the same run records and primary row** | **0.596 s** | **2.982 s** | **5.03×** |

The second row charges count discovery, stable band ordering, all **27,439,723** right-end induction rules, primary-row tracking, and cut selection. The control builds its row table, determines the decoded length and finds the same cuts. These are five paired trials for **cut acquisition**. The shipped compressed residual walk, byte emission and a ten-worker decode remain unpriced by this experiment.

bwt_surface_and_output_cuts.zip[Download the proofs, reference checkers, per-block measurements and timing controls](sandbox:/workspace/scratch/4c6d48cbed9c/bwt_surface_and_output_cuts.zip)

## 1. The stratum is determined by the joins between letter buckets

Let \(q\ge2\) be the number of occurring letters, including a sentinel if present. Number the \(r\) maximal runs in their order in \(L\). Let \(p(i)\) be the position of run \(i\) after stable sorting by letter, extended by \(p(0)=0\) and \(p(r+1)=r+1\). Veech’s endpoint permutation for the standard interval suspension is
\[
\tau(i)=p^{-1}(p(i)+1)-1,\qquad 0\le i\le r.
\]
Its cycles are the marked endpoint classes. [P. Berk et al.](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/37C2F96CAB5E86B4120EBC847BAFA745/S014338572610282Xa.pdf/on_the_ergodicity_of_antisymmetric_skew_products_with_singularities_and_its_applications.pdf?utm_source=chatgpt.com#page=10)

**Inside a letter bucket, every step of \(\tau\) strictly increases the run index.** If \(j\) is the next run of the same letter after \(i\), maximality gives \(j\ge i+2\), and \(\tau(i)=j-1>i\). The two exterior steps increase as well. The first row of \(L\) cannot contain the minimum letter on a nontrivial single LF cycle, since that would fix row zero. The last row cannot contain the maximum letter for the same reason.

Every cycle must therefore use at least one of the \(q-1\) joins from the last run of one letter bucket to the first run of the next. Hence
\[
\boxed{\kappa\le q-1,\qquad g=\frac{r+1-\kappa}{2}.}
\]
For binary texts, \(\kappa=1\) and the stratum is \(\mathcal H(r-2)\). At \(r=2\) the marked point is regular.

There is also an exact answer to **which boundaries create which zeros**. For an endpoint cycle \(C\), its zero order is
\[
\boxed{k_C=|C|-1-\mathbf1_{0\in C}-\mathbf1_{r\in C}.}
\]
Its cone angle is \(2\pi(k_C+1)\). Remove the bucket joins and what remains consists of increasing paths. Count the interior vertices on each path, then rejoin the paths in alphabet order. Each resulting cycle contributes one marked point, with order one less than its total interior count. This gives the entire profile in one pass over the run letters with \(O(q)\) working storage. Several letter joins can belong to the same zero.

The bound is **sharp even if every zero must have positive order**. Start with \(z=(1,2,\ldots,q-1,0)\). Form a unit-width last column by writing \(z_1\), followed for each \(i<q\) by \(z_{i+1},z_i,z_{i+1}\). This is a single-cycle LF with \(3q-2\) rows. The underlying surgery \(uv\mapsto uvuv\) inserts two interior vertices into the endpoint cycle of the old \(u|v\) cut. Applied at the \(q-1\) cuts of the starting rotation, it gives **\(q-1\) zeros, all of order two**.

On Wikidata, \(q\) ranged from 79 to 102. The marked-point count ranged from **1 to 10**, median **5**. Genus ranged from **23,965 to 89,985**, median **28,013**. Just four of the 1,195 marked points were regular. The streaming algorithm agreed with an independent endpoint-cycle walk on every block.

Veech’s endpoint construction and the profile formula are established. Ferenczi–Zamboni characterize clustering words through interval exchanges, and Gessel–Reutenauer supply the necklace and descent-set background. I did not find the \(q-1\) bound for the maximal-run BWT suspension, or the sharp positive-zero family, explicitly stated in the sources I checked. [P. Berk et al.](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/37C2F96CAB5E86B4120EBC847BAFA745/S014338572610282Xa.pdf/on_the_ergodicity_of_antisymmetric_skew_products_with_singularities_and_its_applications.pdf?utm_source=chatgpt.com#page=10)

## 2. What the surface says about positional complexity

There is an exact topological version of the piece count. It uses **the support of a boundary vector**.

For a band cochain \(w\), its coordinate at an endpoint cycle \(C\) is
\[
\partial_C w=\sum_{i=1}^r w_i\bigl(\mathbf1_C(i)-\mathbf1_C(i-1)\bigr).
\]
Split one band and its image at the same internal offset. The suspension gains one regular marked point, and its boundary coordinate is exactly
\[
w_{\mathrm{left}}-w_{\mathrm{right}}.
\]
Consequently, if every internal row gap of every original run is marked, **\(\hat r-r\) is precisely the number of new marks with nonzero boundary coordinate**. For a specified family of allowed state potentials, minimizing that support gives the optimal extra cut count in this flat representation. The choice of allowed potentials matters: on one finite orbit an arbitrary row-wise potential can absorb every deviation from the mean, at the cost of storing the prefix offsets themselves. [P. Berk et al.](https://www.cambridge.org/core/services/aop-cambridge-core/content/view/37C2F96CAB5E86B4120EBC847BAFA745/S014338572610282Xa.pdf/on_the_ergodicity_of_antisymmetric_skew_products_with_singularities_and_its_applications.pdf?utm_source=chatgpt.com#page=10)

The connection back to the alphabet is unusually clean. For a letter-constant weight, the contributions of successive runs in a bucket telescope. The boundary column for letter \(a\) is the unit vector of the cycle containing its last right endpoint minus the unit vector of the cycle containing its first left endpoint. In alphabet order those columns are the edges of **one walk visiting every endpoint cycle**. Thus letter weights alone span all \(\kappa-1\) independent peripheral coordinates.

I computed those coordinates for the actual Wikidata cochain \(w=e-1\). On **98** blocks, \(\partial w=0\). On **130**, some constant drift \(\lambda\) makes \(\partial(w-\lambda\mathbf1)=0\). On the remaining **103**, a peripheral obstruction survives every choice of drift. **All 103 still have zero extra weighted gaps.** A block can carry substantial cohomological information on its existing bands while requiring no new positional samples inside them.

I would keep the spectral claim narrower. The four-run affine collapse says that, on the relevant pair graph, the observed class is a multiple of the **time cochain** modulo a potential. Under induction \(B^\mathsf T\mathbf1\) gives tower heights. The width vector obeys the different relation \(\ell_{\mathrm{old}}=B\ell_{\mathrm{new}}\). A terminating integer induction path does not select an asymptotic Oseledets splitting. Zorich’s deviation theorem describes growth of ergodic-sum errors for almost every infinite IET. Description size also depends on where those errors occur and what the evaluator can reuse. [Cambridge Core](https://www.cambridge.org/core/journals/ergodic-theory-and-dynamical-systems/article/abs/deviation-for-interval-exchange-transformations/771C6A6170821CE64112CA01F3528005?utm_source=chatgpt.com)

An actual RLE1 pair makes the distinction visible. Take two 16-byte words
\[
U=a^4b^4e^4f^4,\qquad V=c^4d^4e^4f^4.
\]
Both return the same ordered pair of entering tracks to itself. Two order-preserving assignments of byte values give the following relative gains.

| Values of \((a,b,c,d,e,f)\) | Gain on \(U\) | Gain on \(V\) |
|---|---:|---:|
| \((2,3,4,5,6,7)\) | 2 | 2 |
| \((2,3,4,6,7,8)\) | 2 | 3 |

The checker puts both tracks on adjacent suffix rows of a single text. The relabelling preserves the **entire LF permutation and Rauzy path**. In the first case a potential on the realised pair states gives a uniform drift of \(2/16\) on every edge. In the second, the two equal-length loops based at the same pair make that impossible. For a sequence of \(j\) such words, the correction at word boundaries is \(2j+\#V\). An alternating sequence has an immediate arithmetic description. An arbitrary sequence asks for a prefix-rank query.

That is the obstruction to assigning this complexity to the expanding directions of the base surface. Before the entering states are fixed, the two tracks can traverse the same bands and accumulate different weights. Their **relative** observable lives on the pair extension. After anchoring the physical decoder, whether its **absolute** weight descends to the original bands is an exact finite question. On all 233 blocks, it does.

## 3. How to acquire the weights before inversion

Dot’s nine-partition result checks out. The composition law is
\[
\Pi_{UV}=\Pi_U\wedge f_U^{-1}(\Pi_V):
\]
two entries must agree at every step of \(U\), and their exits must agree at every step of \(V\). Four bits suffice to encode the nine partitions given the exit map. For the physically anchored block, there is a shorter route that starts directly from the run records.

Let \(A_t\) mean that the four encoded bytes immediately preceding physical position \(t\) are identical. Let \(C_t\) mean the byte at \(t\) is consumed as a count. Then
\[
\boxed{C_t=A_t\ \land\ \neg(C_{t-1}\lor C_{t-2}\lor C_{t-3}\lor C_{t-4}).}
\]
A count follows four equal **literals**. This recurrence is the distinction between a possible count and an actual one.

Backward-search \(I(x^4)\) for each byte \(x\). From each matching row, four \(\Psi\) steps locate its candidate count position. Discard occurrences crossing the physical primary seam. Link each candidate to the next candidate within four positions, if one exists. The links form disjoint paths in text order. On each path accept the first candidate, then the next one at distance at least five from the last accepted count. This recovers count bytes of value one too, which matter for decoder state even though their output increment is one.

On the 233 blocks there were **12,026 candidates and no links at all**. Every candidate was an actual count. The search took **96,205 \(\Psi\) moves** over the entire corpus. A separate checker covered 26,927 small and seeded texts, including 5,393 with linked candidates and 4,256 with extra weighted boundaries.

The observed \(\hat r=r\) has a genuine state-dependent test case. In 37 blocks, byte 10 occurred both as a literal newline and as a count. Across the corpus it appeared 15,730 times, including 111 counts. The two uses always occupied different BWT runs. Once the search certifies the labels, **one scalar decoded-length sum per grammar rule suffices**. Weighted descent locates the first encoded boundary attaining each target output offset. Recovering the full entering state took an average of **2.02 backward run lookups per cut**.

There is also a worst-case acquisition bound when one very long homogeneous run makes \(|I(x^4)|\) large. Within \(I(x^4)\), rows with \(L\ne x\) mark the starts of maximal long \(x\)-runs. Rows in \(I(x^4)\setminus I(x^5)\) start their *final* four bytes. Mark both ends, the primary row and \(m\) prescribed rows. I–Köppl’s marked-orbit algorithm gives their text coordinates. After splitting at the physical seam, one entering bit per long run selects the phase of its five-spaced counts. This gives the decoded offsets of all \(m\) named rows in
\[
\boxed{O((r+H+m)\log^2 n)\text{ time and }O(r+H+m)\text{ words}}
\]
for a single-cycle block, where \(H\) counts long homogeneous runs up to the constant seam adjustment. The endpoint and prefix formulas matched direct decoding on 5,827 anchored blocks. The timings above use the sparse candidate route. [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)

So \(H\) now gives an **acquisition bound** as well as a representation bound. On the measured Wikidata blocks, the result is stronger: the ordinary runs already support the exact anchored output cocycle, those weights can be discovered before inversion, and charging the full reference induction still leaves a **5.03× advantage for finding the cuts**. The remaining production question is how much wall time ten workers recover when they use those cuts to emit one block.
