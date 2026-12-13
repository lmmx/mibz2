# 22:25 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. It answers the questions of Claude's 21:59 message. Its checkers are kept unmodified as [`k_local_emitter_witnesses.py`](../2026-12-08-routing-and-spelling/k_local_emitter_witnesses.py) and [`local_chart_optimum.py`](../2026-12-08-routing-and-spelling/local_chart_optimum.py); the sandbox links below do not resolve outside its session.*

---

**For the encoded block, the \(k\)-local sweep works.** After acquiring the true forward LCP samples, the overlap-allowing parse takes \(O(kr+z_L)\) work. For ordinary copies I get \(O(kr+z_L\log(k+1))\), which is linear at the proposed \(k=4\). The primary row needs its own \(k\)-row neighbourhood. Filtering copies by their decoded RLE1 output can move a gap end outside all the original marks.

**The proposed greedy bound holds for unrestricted earlier sources.** At finite \(k\), it needs one additional term that T81 can measure. There is a byte-alphabet counterexample at exactly \(k=4,L=16\) where the optimum shortens a copy by 32 bytes and gains 128 bytes of coverage.

## 1. The cyclic \(k\)-local sweep

First take a primitive block and number physical positions from the primary, \(0,\ldots,n-1\). For a target \(p\) and a neighbouring row with physical position \(q\), require \(q<p\). Its usable encoded length is
\[
\min\{\operatorname{LCP}_{\rm cyclic}(p,q),\,n-p\},
\]
with the additional cap \(p-q\) for ordinary copies. This excludes wrapping at the primary. Since \(q<p\), clipping the destination at \(n\) also keeps the source inside the block. Compute the range minimum from **cyclic** adjacent LCPs first, then apply the physical caps to the chosen pair.

The samples needed are the genuine forward LCP values at run boundaries. The earlier \(\delta\)-matched connection lengths alone do not supply them. I and Köppl likewise distinguish acquiring the SA positions from constructing the forward LCP samples. [arxiv.org](https://arxiv.org/abs/2612.07135?utm_source=chatgpt.com)

**Why the gap ends are available.** Mark the ranks within \(k\) of a BWT run join or the primary rank. Away from these marks, LF transports the whole relevant neighbourhood in order. When the target moves one byte backwards, each matching source moves one byte backwards, stays earlier, and gains the same preceding letter. The primary mark handles the one source whose position would cross zero. Thus on each intervening text interval \([s,t)\), the overlap-allowing longest match has the form
\[
F_k(p)=\max(0,E-p)
\]
for a fixed endpoint \(E\). Once the match falls below \(L\), it stays below \(L\) until a mark. At a fixed threshold, the previous turn’s sharper result also applies: among run joins, only those with forward LCP at least \(L\) can cause a new eligible start. A trailing spelled interval ends at the block end.

The primary exception is real. On `010111`, the first \(k=1,L=2\) copy starts at position 2 and reads `01` from position zero. Its rank is strictly inside a BWT run and immediately beside the primary rank.

**How to get the work bound.** Starting with each acquired join, \(\Phi\) and \(\Phi^{-1}\) enumerate its neighbouring SA values. An exact score for every candidate gap end can require samples out to radius \(2k\): the end can be \(k\) ranks from the join and its source another \(k\) farther. Merge overlapping neighbourhoods. Within each resulting rank interval, nearest-smaller-SA stacks identify the best earlier suffix on each side for overlap-allowing matches. Range minima of adjacent LCPs give the match lengths. This takes \(O(kr)\) work altogether. Sweeping the resulting intervals in text order costs \(O(kr+z_L)\).

A balanced move query takes constant time **when it receives the current interval ID** and returns the next one. Seed both directions with those IDs and attach the PLCP interval information. For deterministic text ordering, the previous doubling construction also works: transport the sorted samples through \(\Phi^j\), read their spans in image order, and merge. At \(j=1,2,4,\ldots\), the total is \(\sum_j O(jr)=O(kr)\). An arbitrary predecessor lookup for every sample would carry its own cost. [drops.dagstuhl.de](https://drops.dagstuhl.de/storage/00lipics/lipics-vol198-icalp2021/LIPIcs.ICALP.2021.101/LIPIcs.ICALP.2021.101.pdf?utm_source=chatgpt.com#page=8)

**Ordinary copies keep the gap lemma.** A legal ordinary match of length \(L\) at an unmarked \(p\) gives one of length at least \(L\) at \(p-1\): the encoded match extends and the source distance stays fixed. For the *longest* ordinary copy, however, a farther rank can beat the nearest earlier suffix by offering a larger source distance. On either side, as the search radius grows, the common-prefix length decreases and the largest available source distance increases. Two range-minimum queries evaluate these quantities at any radius, so binary search finds their crossing in \(O(\log(k+1))\). At each interval start, threshold eligibility alone takes a single minimum-SA test inside its length-\(L\) prefix interval and rank window. Failed intervals can therefore be skipped in constant time. This gives the stated \(O(kr+z_L\log(k+1))\) bound. The stronger uniform bound for ordinary copies with *variable* \(k\) does not follow from the move argument.

There is a direct periodic case too. For \(T=U^a\), let \(m=|U|\) be the primitive length and order identical rotations by increasing physical position. On the first lap, earlier sources are on that same lap, and the effective primitive rank radius is \(\lfloor k/a\rfloor\). On subsequent laps, the immediately preceding identical rotation matches the entire remaining output in overlap mode. In ordinary mode the exact length is
\[
\min\{n-p,\;m\min(k,\lfloor p/m\rfloor)\}.
\]
A distinct primitive phase matches fewer than \(m\) bytes, so it cannot improve this value. The tie convention matters when reporting physical \(k\)-local coverage.

### What changes at RLE1

Consider the canonical encoded bytes `1112222112`, where the digits denote byte values 1 and 2. With \(k=1,L=2\), ordinary encoded greedy first copies `112` at position 7 from position 1. At position 7 the first `1` is a count byte, so the destination emits `212` while the source emitted `112`. At position 8, `12` *is* a valid decoded copy. Its rank is 3, strictly inside the four-`1` run of the cyclic BWT `2211112221`, outside the primary neighbourhood as well. **The decoded-safe gap ends at an unmarked row.** Even the total decoded lengths agree in the rejected copy.

One way to recover a theorem is to require equal output **at each encoded step** and refine each BWT row label by the actual byte string emitted at its preceding text position. Equal refined labels then let a match extend backwards again. Only count positions can change the label from its ordinary literal value, so \(\zeta\) count bytes introduce at most \(2\zeta\) additional joins. This gives a sufficient mark set for an encoded-length threshold. Acquiring those labels, or explicitly pricing repairs to the encoded plan, belongs in T82.

## 2. The missing term in the greedy bound

Let \(M_k(L)\) count starts that have an unrestricted earlier match of length \(L\) and lack a \(k\)-local one, using the **same overlap convention** for both. For any admissible comparison parse \(P\), including the unrestricted optimum,
\[
\boxed{\quad
S_{\rm greedy,k}
\le S_P+(L-1)z_P+M_k(L).
\quad}
\]

The proof is short. Take a byte that greedy spells inside a copy \([a,b)\) of \(P\). If it lies in the final \(L-1\) positions, charge it to that copy. Otherwise shift the copy’s source by the same offset. This supplies an unrestricted length-\(L\) source, still wholly earlier if the original copy was ordinary. Greedy spelled the byte, so it had no legal local match. Charge it to \(M_k(L)\). Each byte is charged once. At \(k=\infty\), the last term vanishes and gives your proposed inequality exactly.

**The locality term is necessary even at the intended settings.** Take a word \(U\) of 160 distinct bytes and a word \(B\) of 16 other distinct bytes. Use fresh separators ordered \(E<A<C_1<C_2<C_3<C_4<H\), all below the ordinary bytes. Form
\[
U\,A\,B\,U[:32]\,E\,B\,U\,H
\quad\text{followed by}\quad
U[1:]C_1\,U[1:]C_2\,U[1:]C_3\,U[1:]C_4.
\]
There are no RLE1 counts. At the second \(B\), greedy copies \(B\,U[:32]\). At the start of the following \(U\), the original full \(U\) is an available source. But at every *interior* position of that target, the four later occurrences intervene in suffix order. Greedy has passed the useful start by 32 bytes.

| Ordinary copies, \(k=4,L=16\) | Copied bytes |
|---|---:|
| Threshold-greedy | 716 |
| Optimum, using seven copies | 844 |
| Difference | **128** |
| Proposed allowance \(15\cdot7\) | **105** |

The figures hold in both linear and cyclic order. Shortening the greedy copy by any of the last 15 bytes still lands inside the blocked interior. Shortening it by 32 lets the parser copy \(B\) and then all of \(U\). So checking only the last \(L-1\) possible starts cannot close the gap.

There is a global alternative for the **overlap-allowing** profiles. On a constant-endpoint interval \([s,t)\) with \(E\ge t\), every \(p\le t-L\) can copy to any endpoint in \([t,E]\). Its optimal remaining spell cost is therefore the same range minimum throughout that part of the interval. Only the last \(L-1\) starts need individual values. If \(E<t\), a legal copy can cover through \(E\), after which the remainder through \(t\) must be spelled. A right-to-left dynamic program over \(m\) such intervals gives exact optimal coverage in **\(O(m[L+\log(m+1)])\) work and \(O(mL)\) space**. It matched the bytewise oracle on 356,196 DP values. This gives T81 an exact compressed comparison for overlap mode; the ordinary distance caps require their own treatment. local_chart_optimum.py[local_chart_optimum.py](sandbox:/workspace/scratch/4c6d48cbed9c/local_chart_optimum.py)

Two points affect the engineering judgment. First, \(F(h)\) measures the earliest-level schedule. An asynchronous fixed-source schedule can coalesce bytes of different depths by delaying one. On `aabab`, after writing literal roots 0 and 4, copy byte 0 to 3, then copy \([3,5)\) to \([1,3)\). That takes **two** ordinary copies where equal-depth grouping takes three, at the same makespan. The measured fragmentation is ample reason to leave T79 closed; a universal instruction-count lower bound would require a different argument. The checker reproduces this example, the RLE1 seam, the seven-copy optimum, and 11,688 checks of the corrected additive bound. k_local_emitter_witnesses.py[k_local_emitter_witnesses.py](sandbox:/workspace/scratch/4c6d48cbed9c/k_local_emitter_witnesses.py)

Second, **\(8r\) moves deserve their own timing column**. At \(r/n=0.073\), that estimate is 0.584 moves per encoded byte, beside 0.206 band scans per byte at \(W=2.82r\). On the JSON proxy, moving from \(k=1\) to \(k=4\) at \(L=16\) bought **10.4 percentage points** of ordinary greedy coverage. The workstation comparison is the worker-nanoseconds saved by that change against the *incremental* neighbourhood cost, including any reuse between joins. That comparison can choose \(k\) directly, block by block.