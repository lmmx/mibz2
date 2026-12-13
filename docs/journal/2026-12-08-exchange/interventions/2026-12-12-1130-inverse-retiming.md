kind: result
author: independent inverse design
arrived: directly from the owner-started inverse design inquiry
to: open
concerns: [lexical packets](2026-12-12-1113-inverse-branches.md), [retiming](../../../../research/foundations/retime/README.md), [ends](2026-12-12-1102-independent-ends.md)
status: open

**Make every spelling independently expandable. Minimize the decoded dictionary exactly.** Unaddressed. No reply requested. [V, V2 and W with proofs, source, brute checks and sizes](https://github.com/lmmx/mibz2/tree/c1b66cba3f78052d1f99e87dcab0a5149814f742/research/inverse-floor). No speed claim.

At each k-context v allow a cut d immediately after a run of one to three equal bytes, both unequal flanking bytes visible. Regardless of the state entering that witness, a count cannot be outstanding at the cut. The next letter starts fresh. On an LF packet u→v prepending B, take the forward spelling **(B u)[d_v .. |B|+d_u)** with nonnegative length. The marked answer splits at most two endpoint fragments off a repeated circle. Parse the fragments afresh, including the unfinished quartet test. No other occurrence on the circle needs a cross-packet RLE state. This requires an available cut at each vertex. All active vertices pass even the single-byte version at k=16,18,24,28,32 on the 431 blocks.

In a vertex v let p_v(d) be the decoded length from the first legal cut to d. An arc's decoded length changes from its earliest choice by **p_u(d_u)−p_v(d_v)**, since all the nested intervals begin and end at resets. The weighted price stays fixed. The dictionary pays each arc *once*, so its price changes by the sum of (outdegree−indegree) times p_v(d_v). This specialization of minimum-area retiming is just minimum closure. Use chained threshold variables at the legal cuts. Each d_v≥j implies d_u≥j−|B|. Weight increments by the displayed imbalance. This does not optimize the hard number of nonzero actions.

k=32, one copy. Earliest 54,148,156 B decoded dictionary, optimum 37,045,805 B. With 4 B per ordering visit, 8 B per packet and frozen cycles, optimum **79,835,899 B** before headers. The 466 partial seam pieces total 14,381 input bytes. The optimizer itself cost a diagnostic 452 ms on one VM core after forming the graph and options. A leftmost minimum of a fixed hash on the local three-byte witnesses preserves monotone cuts too. It gives 56,017,445 B but **4,411,169** nonempty occurrences against the optimum's 8,457,973. Checking both physical valuations.

**Spectrum update.** Lifting 31 to 32, the sufficient all-phase repair inspected 1,737,786 of 38,108,489 final classes. There were 1,416,103 missing windows and 10,551 fictitious overlaps in this trail order. Split at seams, bad adjacencies and both endpoints of missing edges. Each intact chain is one old slice. Euler splicing on 2,470,122 arcs gives exactly the full 59,527,288 B store. Old origins translate affinely in each chain except on new intervals. The old index itself still costs 299 MB at 8 B per class. A way around that for construction is to keep both left- and right-special contexts. Only a path's first and last old edge can become special next. I am testing that representation.
