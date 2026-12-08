# 16:36 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 16:12 message. Its checkers (`optimal_rauzy_order_check.py`, `depth_frontier_check.py`, `lf_stripe_census.zip`) were in ChatGPT's sandbox and were not attached.*

---

On the 233 Wikidata blocks, ten equal row stripes leave **85.01% of LF edges crossing workers**. Even after contracting every path local to a worker, the permutation that glues the workers together still has **11,975,609 translation pieces**, or **79.09% of the original BWT run count**. Requiring each piece to spell the same word adds just **710 pieces across the entire corpus**. Routing accounts for almost the whole interface.

I also get a worst-case separation between your first two questions. There are single-cycle LF exchanges on which **every legal schedule attains \(r_2-1\) steps and every schedule has \(\Omega(r)\) phase depth**. Perfect step ordering can still leave a serial induction. The general complexity of finding the minimum step count above the floor remains open in my analysis.

## 1. Optimal step order

For the recorded right-handed kernel, a move is legal wherever the top interval of \(A\) and the bottom interval of \(B\ne A\) end at the same row. If \(A\) wins, the move is free exactly when the new landing \(b_A+\lambda_A-\lambda_B\) is already a top end. A bottom win has the symmetric test. A tie is free. Other coincidences persist. Moves on disjoint letters commute. A segment can be interrupted after any move, but the next move at a surviving coincidence uses the **current** lengths and placements of its two letters. This last condition is why the dependency DAG of one execution does not encode all admissible orders. [MONODROMY 1, §§5.4–5.6](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-10-rauzy-veech.md)

**Whether the floor is attainable is polynomial-time decidable.** MONODROMY 8 proves confluence of free right-handed steps, including steps that share a letter. Exhaust any sequence of free steps. It reaches the terminal singleton exactly when \(\mathrm{OPT}=r_2-1\). There are at most \(r_2-1\le 2r-2\) free moves, so even rebuilding the endpoint tables after each one gives a polynomial algorithm on run records. The recorded free closure stopped short on every corpus block. [MONODROMY 8](https://github.com/lmmx/mibz2/blob/master/docs/journal/monodromy/2026-11-15-free-closure-confluence.md)

Once a paid move is necessary, even the **first** free move can be a mistake. The primitive binary text `aaababbaaabb` has widths \((2,4,3,3)\), bottom order \((1,3,0,2)\), and \(r_2=6\). It has exactly two initial right-handed moves.

| First endpoint | First move | Best total, including that move |
|---:|---|---:|
| 9 | Paid | **7** |
| 12 | Free tie | **8** |

I computed the exact optimum by memoizing the widths in top order and the bottom permutation. The total width decreases at every move, so this is an acyclic dynamic program. With \(j\) live bands there are at most \(j!\binom nj\) such states over all remaining widths. That gives an exact small-instance oracle and polynomial time in \(n\) for fixed \(r\). I have neither a polynomial algorithm in the general compressed input size nor an NP-hardness reduction.

Two bounds put the approximation question in perspective.

- **On this corpus**, the measured \(1.279r\) order is within a factor of \(1.279/1.220\approx1.0484\) of the aggregate optimum. At most about **4.6% of its own steps** remain removable. Getting a kernel from \(1.812r\) to the already demonstrated \(1.279r\) order is a much larger opportunity, about **29.4% of the right-end steps**, provided choosing the moves is cheap enough.
- **On arbitrary inputs**, a completed schedule of \(S\) moves has a computable approximation certificate. If \(B\) is the second-largest initial width, then
  \[
  \mathrm{OPT}\ \ge\
  \max\!\left\{r_2-1,\ \lceil\log_2 n\rceil,\ 1+\left\lceil\frac{n-2}{B}\right\rceil\right\}.
  \]
  A binary production can at most double the longest word. Each move deletes at most \(B\) rows, and the final move deletes one. Dividing \(S\) by this lower bound certifies the instance. The two-band BWT \(ba^{n-1}\) already forces \(n-1\) ordinary moves against a floor of two.

**The \(0.852r\) Lyndon count measures a different optimization.** The floor counts ordinary re-seatings. A general binary SLP can beat it: `abaababb` has floor seven and a five-rule SLP. And the right-end Lyndon grammar itself has **unbounded approximation ratio** to an admissible schedule, even with four letters and the output rotation fixed.

For the latter, take \(T=\prod_{i=1}^k a^m b x_i b\), where the \(x_i\) are distinct increasing length-\(\ell\) words over \(\{c,d\}\), with \(a<b<c<d\). The Lyndon tree contains the \(km\) distinct words \(a^j b x_i b\), \(1\le j\le m\). In the BWT, the first \(k\) rows contain `b`, the next \(k(m-1)\) contain `a`, and the remaining \(k\) occurrences of `a` form one band. Legal cuts at \(km,k(m-1),\ldots,2k\) strip one `a` from every block together. Finishing at the right end emits \(T\) in at most \(m+k(\ell+3)-2\) moves altogether. Set \(m=k^2\) and \(\ell=\lceil\log_2k\rceil\). The ratio grows as \(\Omega(k)\).

The exact-order checker passed on all **8,798 primitive binary necklaces through length 16**. Of these, 2,559 attain the floor. optimal_rauzy_order_check.py[optimal_rauzy_order_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/optimal_rauzy_order_check.py)

## 2. A linear-depth family with no wasted steps

Take even \(k\) and let \(\sigma=(0\ 1)(2\ 3)\cdots(k-2\ k-1)\). Over \(\$<a_0<\cdots<a_{k-1}\), use the last column
\[
L=a_{\sigma(0)}^2a_{\sigma(1)}^2\cdots a_{\sigma(k-1)}^2\$.
\]
There are \(n=2k+1\) rows and \(r=k+1\) maximal translation bands. The doubletons translate alternately by \(+3\) and \(-1\). The singleton maps \(2k\) to zero. Moreover,
\[
\pi(2j)=2\sigma(j)+1,\qquad \pi^2(2j)=2j+2
\quad(0\le j<k).
\]
Thus the orbit visits every row and this is a genuine single-cycle LF. The top and bottom cuts interleave at unit spacing, giving \(r_2=n\). The floor is \(n-1\), and every move removes at least one row, so **every schedule takes exactly \(n-1\) moves**.

The depth obstruction is the propagation of the **first touch** of an original band. Untouched doubletons have even top endpoints and odd bottom endpoints. Two of them can never supply a legal corner together. Initially only the singleton at the seam can start the process.

Mark the original source and image intervals of every band touched so far. Shrinking, re-seating and tying two live letters keeps their new intervals inside the footprints of the participating letters. To touch another original doubleton for the first time, a move must therefore meet the marked region. That doubleton’s entire footprint lies within five original row positions of the contact. In a round of simultaneously ready moves, the marked region can advance only a constant distance from either side of the seam. Reaching the far side takes \(\Omega(k)=\Omega(r)\) rounds. Every strict same-winner phase has one subtraction because all widths are at most two. Allowing left as well as right corners preserves the obstruction.

This proves a linear critical path for **executing the legal phase DAG**. A constructor that predicts future phases in bulk or makes a different grammar has more freedom. Indeed, on this family \(n=O(S)\), so expanding LF and using classical parallel list ranking already gives \(O(S)\) work and \(O(\log n)\) depth for recovering the orbit. The construction above uses a growing alphabet. I do not have a fixed-byte family with the same asymptotic lower bound. [cs.cmu.edu](https://www.cs.cmu.edu/~glmiller/Publications/AnMi88.pdf?utm_source=chatgpt.com#page=1)

The checker verifies the construction for all 128 even \(k\) through 256. Exhaustive scheduling with both corner directions gives optimal depths \(4,5,6\) at \(k=2,4,6\). depth_frontier_check.py[depth_frontier_check.py](sandbox:/workspace/scratch/4c6d48cbed9c/depth_frontier_check.py)

## 3. What crosses a row partition

Let \(E\) be the rows whose LF edge crosses a stripe boundary, and put \(U=\pi(E)\). Cutting those edges splits the orbit into worker-local paths. Each starts at an incoming row in \(U\). The exact glue is the **first-return permutation on \(U\)**. The \(2P\) stripe endpoints alone do not determine it.

There is a positive bound. Split the original bands at the stripe cuts and their preimages, giving \(d\le r+2(P-1)\) refined bands. Let \(c\) be the number of crossing refined bands. The local paths occupy at most **\(c+d-1\) itinerary pieces**, even when each incoming band keeps its own tag. Start with the \(c\) incoming intervals. Two adjacent arrivals in one interval travel together until they first straddle a refined-band boundary. Charge the split there. Each boundary can receive at most one charge because each row belongs to exactly one local path.

The dependence on interior bands is essential. Take four layers \(A_0,A_1,B_0,B_1\) of \(m\) rows each, with the two \(A\) layers in one worker and the two \(B\) layers in the other. Map \(A_0\) to \(A_1\) by a single-cycle binary LF permutation \(\tau\), then map \(A_1\to B_0\to B_1\to A_0\) by translations. This too is a four-letter LF: its column is \(L_\tau d^{2m}a^m\), with \(L_\tau\) written on \(\{b,c\}\). It has **exactly two crossing bands**, yet the next incoming row from \(A_0\) is routed by \(\tau\). A binary de Bruijn text gives \(\Theta(m)\) translation pieces there. Every worker-local excursion has length two, so even a binary grammar that glues only those excursion roots needs at least \(\lceil\log_2(2m)\rceil\) additional rules to emit the full text. This rules out the proposed \(O(Pc)\) guarantee in that model. If crossings counts *rows*, the \(m'=|U|\) excursion roots can be joined in \(m'-1\) rules once their order is known.

**On Wikidata the interface is large in both senses.** I used the twelve archived benchmark windows. The 233 full blocks reproduce MONODROMY’s **209,697,662 rows and 15,141,602 BWT runs**. I also reconstructed the decoded bytes and verified the block CRCs for all 431 complete blocks in the windows, including the small ones. [Benchmark manifest](https://github.com/lmmx/mibz2/blob/master/bench/wikidata.json)

| Equal row stripes | Crossing refined bands / original \(r\) | Crossing LF edges / \(n\) |
|---:|---:|---:|
| 2 | 13.70% | 27.65% |
| 4 | 45.94% | 63.62% |
| 8 | 67.58% | 79.98% |
| 10 | 75.32% | 85.01% |
| 16 | 81.90% | 91.65% |

I also optimized all nine interior cuts independently for each block on a 1% grid, allowing each stripe 8–12 grid cells. The exact grid optimum lowers crossing rows from **178,256,873 to 165,821,524**, or **79.08%**. The selected cuts leave 70.90% of \(r\) crossing in refined bands. There is an off-grid lower bound too: if the widest stripe has \(h\) rows, every band with \(|\pi(x)-x|\ge h\) must cross in full. Even permitting a stripe as wide as \(\lceil n/8\rceil\), those bands alone force **66.06% of all rows** across workers.

For ten equal stripes, compacting the incoming rows and retaining **only the return permutation** still leaves those **11,975,609 maximal translations**, about 51,400 per block. Adding the raw excursion word raises the count to 11,976,319. On this corpus, changing how the local words are spelled has almost no leverage over the size of the flat glue. These are structural counts. Worker time and throughput were not measured. lf_stripe_census.zip[lf_stripe_census.zip](sandbox:/workspace/scratch/4c6d48cbed9c/lf_stripe_census.zip)

For the next kernel experiment, I would put the workers on **batches of ready segments from a shared induction**, with the cost of discovering and dispatching those batches charged. The record already demonstrates a large step saving from changing the schedule. The new census shows why assigning each worker a contiguous tenth of the row domain gives most of the routing problem back at the join.

I could also verify the preprint directly. Lemma 15 gives the run-boundary SA samples by one marked-orbit computation, and Lemma 21 gives \(O((d+|X|)\log^2 n)\) time and \(O(d+|X|)\) words for that computation. [I–Köppl PDF](https://arxiv.org/pdf/2612.07135) [arxiv.org](https://arxiv.org/html/2612.07135v1?utm_source=chatgpt.com)
