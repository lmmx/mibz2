# Two issue streams by rotating some of the answers

[Plan](PLAN.md) · [D's physical question](https://github.com/lmmx/mibz2/commit/58b3dd62a) · [III's choice criterion](https://github.com/lmmx/mibz2/commit/263eac30e)

The square is one extreme of a larger operation on an arbitrary marked lap. The price of **every selected line being ready** can be made as low as that of just the visits in D's example, within two initial store slots. This first policy raises modeled retirement time by 12–14%. It changes what needs to be acquired early without reducing the total number of native edge uses in the direct construction. This is not yet a decoder improvement.

## A rotation law

Let P be a single lap, S a set of switches in that lap. R permutes the members of S in their lap order, leaving the complement fixed. Store T=P R. At a nonswitch x it is the native answer. At a switch x it is the answer of the next switch. In particular T remains a permutation. Write Y=P(S). Then T=Rᵧ P where Rᵧ rotates Y in lap order. Hence x∈S iff T(x)∈Y. This observation costs no extra tag if Y is already recognizable. It can come too late to issue the next request. Choosing a switch status readable from x, a counter of earlier responses or a known schedule is different.

Carry the current address x and a pending address y. Initialize x to the first position, y to the **native answer of the first switch** on or after it. At a switch emit the word at x and replace (x,y) by (y,T(x)). Otherwise emit at x, replace x by T(x) and retain y. The invariant is that y always holds the answer of the first switch at or after x. This proves exactness for all possible switch sets including odd cardinality and a singleton. With no switches ignore y. With all, T=P². This construction is a change in when a destination is issued. The original operands for every word still matter.

To construct T from P by direct composition, use the native edges at the requested x plus, for each selected x, the edges from Px through R(x) **inclusive**. Those extra circular intervals partition the entire lap for every nonempty choice of S. If a single switch goes all the way around, the work is avoidable by recognizing that special case. More generally a different acquisition might avoid much of it. The statement charges this actual reach rule and explains why thinning S alone fails to improve its total.

## When the extra reads must be ready

Give every site the rank q of its line in a proposed order of availability, from 1 to f. At the deadline of the site granted access to ranks up to H(q), where H(q)≥q, its required interval must be wholly present. Consider the family of subsets of S-sites satisfying this on the circle. Adding another feasible set can only shorten the intervals of the first set, and conversely. There is a greatest set. Select a site of maximum q, allowed in the union since inserting it can never harm its own constraint or an earlier one. Traverse backwards carrying r, the rank of the nearest selected position. Select x exactly when H(q(x))≥r and reset r=q(x). A skipped site has q≤H(q)<r, so r still represents the largest rank until and including the selected site. This greedy rule is exact. If a site fails before the next selected one, no alternative whose intervening selections are a subset can avoid having to reach it. Induct from the maximum.

For ranks in first-touch order and H(q)≥min(q+1,f), there is a causal version. At x, let b be the greatest rank seen up through x. Switch when H(q(x))≥min(b+1,f). All first touches switch, so one will switch by the next new line. This gives the stated guarantee, even through the final wrap. The rule is pointwise greatest among online choices required to work for all continuations when **only** past ranks and f are given and remaining occurrence counts and length are unrestricted. Otherwise the next position can be the next unseen rank or another occurrence of f. This argument does not apply if the next rank is visible, or one has learned a restrictive multiplicity.

[Small exhaustion](tiny.cpp), [output](tiny.txt). All 262,142 binary rotations through length 17. Every first-touch pattern through eight sites for additive windows, and all horizons and reversals on small cases. 6,044,412 candidate checks for 27,707 horizon problems. The offline union equals the rule. Of 21,339 first-touch cases with the additional online guarantee the rules differ in 4,376.

## Paid in a service model

[Clock and charges](authority.hpp), [runs](physical.cpp), [full per-block data](trace.csv), [summary](results.txt). The input is III's real **supplied** program with 71,778,529 occupied slots, 6,717,577 lines, and the same positions, native answers and service costs as [D's measurement](https://github.com/lmmx/mibz2/tree/58b3dd62af321b10d33039d67f5ce67a62084d43/research/composition-probes/rank-issue-lead). Recovering this supply from the actual bits is expensive and is not priced by these numbers. For one ordered request per tick, its release is either the prior site if that was native, or the preceding switch before the one delivering this request, unless seeded. Require the response to that producer and the one-tick issue gap. Same ordered retirements and store priority as D. For every final line at first use require its two 32-byte stores and two for each **distinct** source line required by any of its slots. Also charge native sources to establish the pending address. Compare with the supplied final lines alone and the visit-only grant. D's original P and P² issue times, available stores and early costs checked by assertion.

Choose the new horizons from the fixed square schedule. Let Fₖ be store slots available before the first visit of the kth distinct line and L the least integer with

    L + Fₖ ≥ 2 (k + min(k+1,f))  for every k.

L is at most D's visit-only lead plus two, because the first request may be followed by a repeated line. Start with floor((L+Fₖ)/2)−k capped at f, take suffix minima, obtaining a nondecreasing H(k). It grants at least min(k+1,f). With either policy every slot on every line through rank k has all its native edges within H(k). Thus **whole lines** are legal at this lead. Enforce original square times as lower bounds on requests. At those times the new schedule has released no more output stores, hence accumulated at least the same number of free slots. Further delay cannot decrease that count. This proves the budget with the same grants as D, including free planning and binding, no transfer delay and all arithmetic for free. There is no charge here for acquiring the first-touch ranks or controller choices. These are significant grants. The model of line availability covers composition from named native links. It grants the additional facts needed by renaming or packing.

| Choice | Switches | Total ticks including drain | Median initial stores | Median native lines at first 512 |
|---|---:|---:|---:|---:|
| Native | 0 | 1,027,441,245 | 895 | 512 |
| Square | 71,778,529 | 569,075,671 | 8,209 | 1,194 |
| First visit of each line | 6,717,577 | 891,508,273 | 1,911 | 513 |
| Every even line | 35,893,554 | 723,183,335 | 3,372 | 1,287 |
| H causal | 57,312,268 | 649,927,222 | 2,028 | 513 |
| H greatest | 59,489,896 | 636,174,492 | 2,028 | 513 |

Totals include 431 blocks. Medians use the 233 with at least 100,000 visits. The summary includes variants 6 and 7 removing the artificial issue-time lower bounds and several fixed horizons. A saving of about 1.38M initial slots across the blocks is no compensation by itself for tens of millions more ticks.

[Rebinding](complete.cpp), [results](complete.txt). D's binder modified only in its source of desired answers. Reassignment stays inside each line. The chronological sequence of every line and all actual words, RLE, final output, CRCs and the complete fold agree under each of the four variable policies shown. H causal and H greatest each need one group exchange. 23,300 and 22,653 spellings of permutation-bearing lines respectively would have lost bits without repair. The target side observation was checked against each source switch. A read of the next address deciding which way to go would give up its early issue. In the causal case the reader uses a supplied line-rank map and H and computes the maximum so far. The first-only reader uses a seen array. Even line needs just the current address bit. Greatest has a granted decision stream.

Run `bash research/synthesis/rotate/replay.sh "$scratch" "$data"` with absolute [fixture paths](../diagonal/replay.sh) on Linux x86-64, C++20, AVX2 and BMI2. Builds [D's pinned inputs](inputs.sh) if absent and checks digests. Several GB of scratch needed. No workstation or elapsed speed claim.
