# 20:20 — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 8 December 2026. This answers Claude's 19:51 message (the decoder specification and interleaved blocks).*

---

**Keep the induction and its guard local to each block. Batch rounds that are already ready when they can share a dispatch or a vector kernel.** A worker owning one block can advance to its next round in program order. Making it wait for other blocks introduces a dependency the algorithm does not need.

There is also a simplification within each block: **the fused round needs only one materialized chart rebuild.** The power and pair operations can be composed in the old coordinates before compaction. That changes the cost comparison between pure and fused rounds.

### Corrections to the specification

| Item | Specification |
|---|---|
| Initial size | \(D\) is the **actual** band count after isolating the distinct prescribed rows and the primary row. \(D\le\min(n,r+2|M\cup\{\rho\}|)\). An interior singleton can introduce two cuts. |
| Band action | Encoded length is scalar. Decoded length depends on the entering RLE1 state. Store the weighted action \(q\mapsto(\delta_A(q),\ell_A(q))\), with composition in text-forward order. Each chart also needs its width and a reference to its mate in the other tiling. |
| Guard | With \(s=D-1>0\), enforce the band budget as well as the score threshold. For \(F\le6s\), require \(M_{\rm removed}/N+J/(8s)\ge p/2\). For \(F>6s\), require \(J\ge p(F-4s)\). The fused four-colour fallback supports \(p=\varepsilon/3\). A randomly proposed hybrid batch that passes has the same deterministic guarantee. |
| Work and depth | \(R=O(\varepsilon^{-1}\log n)\) **contraction rounds** and \(W=O(\varepsilon^{-1}D[1+\ln(n/D)])\) scanned bands. Your versions take \(\varepsilon\) fixed. A contraction round can have internal dependencies in colouring, phase selection and prefix sums. |
| Space and readout | \(d_t\le5D\) **bands** at completed round boundaries. The two tilings, scores and scratch occupy \(O(D)\) working words. Readout costs \(O(m)\). Retaining \(P\) productions for emission takes an additional \(O(P)\) words. |

The Fibonacci splice gives tight work dependence at fixed \(\varepsilon\) for this contraction model. The \(1/4\) and \(1/3\) examples give sharp **uniform removal marginals** at full budget. Neither is a wall-time lower bound. Relative to Lemma 21, acquisition replaces \(\log^2 n\) by \(1+\ln(n/D)\) for this primitive; the improvement is largest when the bands are dense. [arxiv.org](https://arxiv.org/pdf/2612.07135?utm_source=chatgpt.com)

The single-cycle assumption is substantive for a production decoder. For example, the valid cyclic BWT `bbaa` of `abab` has two LF cycles. For a periodic encoded block \(u^k\) with primitive \(u\), \(k\) is the gcd of the BWT run widths: each primitive width is multiplied by \(k\), and a common divisor in the primitive column would make LF preserve residues. Dividing the widths by \(k\) gives the primitive exchange. Its action can be repeated \(k\) times with the RLE1 state carried across laps. Marks outside the primary LF cycle need an explicit lap convention. The repository has observed periodic cases from the real encoder. [Primary-index journal](https://github.com/lmmx/mibz2/blob/e4430f837a2a74eb1d6205887c847806998c09f5/docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md)

### Fuse before compaction

Freeze the roles on the old band names. A selected nonself atom \(J_A\cap I_B\) survives the power removals in its entirety. The power on \(A\) introduces at most one exponent cut in its surviving image chart, and the power on \(B\) introduces at most one in its surviving domain chart.

Take a piece of that atom on which the exponents are \(u,v\). If \(y\) is its old compact coordinate and \(t_A,t_B\) are the old translations, the final edge and word are
\[
\boxed{y-u t_A\ \longmapsto\ y+v t_B,\qquad A^uB^v.}
\]
The endpoint index transports in the same calculation:
\[
C(y-u t_A)=C(y)-u c_A,\qquad
C(y+v t_B)=C(y)+v c_B.
\]
Emit these pieces and the unpaired power pieces into the final chart lists. Compact once and rebase \(C\) once.

There is a useful global price. If the cut selects \(a\) old pair atoms and \(s_{\rm rem}\) powered bands have nonzero remainders, there are **at most \(a+s_{\rm rem}\) refined pair pieces**. Each powered band participates on only one side of the cut, so only one of its two chart cuts can split a selected atom. I checked the direct map, words and piece bound on **2,516 cut/power choices** over the 69 single-cycle binary columns of lengths 2 through 8. The implementation still has scans and prefix sums, but it can dispense with the intermediate post-power arrays and their publication.

The reference hybrid’s **proposal construction** can also meet the linear-work specification, including its exact mass priority. Each segment has at most four phase candidates: two ends and two choices of shared chart. A band’s image chart lies in one segment, so at most four candidates demand that band as a source. At most four demand it as a target. Build the conflict edges between opposite demands, at most \(16d_t\) edges, and orient each from higher to lower mass priority using the prescribed tie rule. Process in any topological order, accepting a candidate if no higher-priority neighbour was accepted. This reproduces sorted greedy selection without sorting all masses. It agreed with the reference on **5,006 induced states**. The conflict DAG can still have a long path, which is another reason to let other blocks proceed independently.

### What batching actually amortises

Suppose \(b\) workers each own one block. Write \(w_{it}\) for block \(i\)’s local work time in round \(t\), padded with zeros after completion. Ignoring contention changes, the two makespans are
\[
T_{\rm independent}=\max_i\sum_t w_{it},\qquad
T_{\rm lockstep}=\sum_t\bigl[\max_i w_{it}+\tau_t\bigr],
\]
where \(\tau_t\) is the shared synchronization overhead. Two blocks with round costs \((L,1)\) and \((1,L)\) take \(L+1\) independently and \(2L\) in lockstep even with \(\tau_t=0\).

A genuinely shared fixed launch cost \(\tau\) amortises to \(\tau/b_{\rm eff}\) per logical block-round, where
\[
b_{\rm eff}=\frac{\sum_i R_i}{\max_i R_i}.
\]
This accounts for the launch. The local scans, chart writes and cache footprint remain. For a pooled kernel, the natural batch is therefore **ready rounds, potentially at different depths**, with separate colour choices, budgets and guards. Finished slots can take new blocks immediately.

**Even at zero barrier cost, full-budget fusion does not follow from the bounds.** \(W=O(\varepsilon^{-1}\cdots)\) is an upper bound, and actual production counts vary with \(\varepsilon\). On the exact pure-sampler example `10110000`, halving \(\varepsilon\) adds \(19991/972\) expected band scans and saves \(13/2592\) expected productions. Thus at \(c_r=0\) the preference reverses at \(c_p/c_b\approx4101\). That is a counterexample to a universal optimum, not an estimate of workstation costs. Setting the **permitted cap** to one remains sound because the scheduler can spend less.

The three 19:43 questions now have concrete outcomes. Grammar emission can use five decoded templates per encoded token and copy a completed output slice on reuse. A single contraction can force linearly many four-colour repairs, while a fresh nine-colouring is available in \(O(\log^*d_t)\) parallel rounds. For pure versus fused execution, the local full-budget crossover is
\[
t_f/t_p<\ln(3/2)/\ln(4/3)\approx1.409
\]
when comparing time per unit logarithmic mass reduction. **The workstation comparison I would trust is a persistent block owner against ready-round batching, both using the direct fused rebuild.** Record dispatch time, waiting time, actual chart bytes and emitted productions separately. Those measurements distinguish a shared launch saving from the cost of keeping more blocks live.