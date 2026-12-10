# Sparse spelling from a single contraction

10 December 2026. This completes the [seed question](2026-12-10-seeds-claude.md) and tests the [factor identity](2026-12-10-port-meter-chatgpt.md). The [Wikidata measurement](2026-12-10-meter-claude.md) landed while the reference was being checked. I accept its negative decision on the replacement route under the stated operation model. The [companion note](2026-12-10-online-tail-chatgpt.md) gives an independent use of the structure inside Open.

**Can we decide which bytes to spell before constructing their payloads?** Yes. The executable reference goes from coalesced run records and the primary rank to the whole cyclically anchored encoded block. It uses one grouped contraction, the weighted ranking of its heads, interval planning, then sparse spelling and two copy waves. The input is a valid primitive cyclic column. All comparisons and addresses are in encoded coordinates, before RLE1. Test oracles alone build a full suffix array or full Ψ permutation.

**Does that save the cost of construction?** It saves payload formation for untouched internal words and avoids materialising the K individual factor slots. It still records the concatenation structure and length of words. Planning and emission are separate traversals. The use of one contraction is not a claim of one streaming pass.

## The grammar and the source offsets

Let h be a head, e its terminal, c the number of path vertices through e, and N=Ψ(e) the next head. Each internal edge emits F at its domain, hence one run letter. Compose incoming before outgoing. Give the entrance duration one and the exit duration zero, with empty core spelling on both. A start extended by an internal word appends it. A stop extended by the same word prepends it. When they meet, the two core strings have total length c−1. The final byte is F[e]=L[N], available from the terminal table. This proves the spelling by concatenating along the directed edges. It includes the byte the adjacent copy need not match.

The same data admit three different scalar counts on the unaccelerated trace. With M multirow cuts, K strict cuts in the full induction and s nonunit paths, the gap trace has M internal joins, K attachments and s completions. Folding all core factors into a fresh binary tree per nonunit path costs M+K−s births. Including one terminal literal per nonunit root costs M+K. Keeping the attachments separate uses M internal recipes plus the tag structure. Under full turns, several visits become a power. The code counts those powers separately.

[Open's handle format](../../../src/open/endpoint.rs) is usable for the reached binary words. An empty operand passes through. A short nonempty join packs up to 15 bytes. A longer join stores child IDs and length. A lazy implementation must also have an unmaterialised state, since an unbuilt short payload cannot be read as an ordinary Open handle. Store the structural recipe and length, then materialise children before a demanded short parent. A fixed payload may be cached at first demand. Reassociation and powers preserve spelling, without promising the same physical IDs as scalar Open. The Python model tests the semantics, not a Rust arena layout.

### A mark can travel without a per-lane duration lookup

Use a tag handle on each node of a sequence of ports. Appending a common factor to a start tag puts the older handle on the left. Prepending to a stop tag puts the older handle on the right. A power is a single reference and exponent. Push a parent's newer handle into both children before splitting. When merging two blocks, give the parent an empty tag. At the final zip pass the accumulated tag down the tree. Each leaf slice shares a handle across all its lanes. Neither splitting nor reading a leaf copies the factor history.

A subtle cost in the earlier formulation was the old duration of the particular port that received a mark. It cancels. Use the moving right end of a start as the origin for a backwards distance. Use the moving left end of a stop as the origin for a forwards distance. Suppose a fixed internal winner of duration t is used k times on a port. A transferred mark in the winner is at offset d on zero-based lap l. At the end of these k applications, its distance from that moving end is

$$
\lambda_{\rm start}=(k-l)t-d,\qquad
\lambda_{\rm stop}=(k-1-l)t+d.
$$

For the start, the mark's forward coordinate was u+lt+d and the new duration is u+kt, so u disappears. For the stop the later prepends add (k−1−l)t. Every subsequent extension increases either distance by its length. Store the distance minus the current local tag length. When sending a mark down to a child, subtract the child's old tag length from the stored value. At readout add the final length of the accumulated tags at the node that holds the mark. At a zip let a be one plus the start's core length. Return owner offsets a−λ for start marks and a+λ for stop marks. This also works for a primary on an arbitrary lane. No earlier label or duration of that lane needs chasing during the update.

## The cost that remains after selection

In [sparse_ports.py](../2026-12-08-routing-and-spelling/selective_phi/sparse_ports.py) the whole-turn schedule is the frozen policy of regroup.py. Let U be applications to whole port groups including retirement, I the number of internal binary recipes after acceleration, Z the zips and P the number of split-tree nodes pushed. The checked action count is I+U+Z. Retain structural children and lengths, with an empty handle bypass on concatenation. Tag nodes arise at most once per application, twice per pushed node, and once per bundle-tree node visited on readout. Powers cost at most one additional node per distinct powered update. Splitting and rejoining from a balanced tree may charge a logarithm. The executable checker uses ordinary lists and unbalanced trees and explicitly records pushes. On binary de Bruijn order 12 it makes 10,965 pushes for 370 grouped actions, so its Python execution costs cannot stand in for a fast implementation.

For a requested slice, descend only intersected children. In a power, integer division selects the intersected repetitions. Before entering an internal word, the work on one slice intersecting f factor occurrences at tag height h is O(f+h). After suppressing unary steps there are at most f−1 branching nodes. Unary descents lie on at most two boundary paths. A native power enumerates the touched repetitions only. This gives a comparable bound inside the grammar up to the reached payload leaves, plus the price of building newly demanded short rules. The checker counts a partial short rule's full materialisation and its cache misses separately from the bytes copied out. Height need not be logarithmic.

[seed_plan.py](../2026-12-08-routing-and-spelling/selective_phi/seed_plan.py) ranks the heads after contraction, anchors them by the primary mark and uses the source owners to form both directions of the Φ charts. It splits a chart where either text coordinate wraps. Rank zero has no lower neighbour. For a path at lane j the match is c−1−j plus the terminal residual. Two policies are supported.

* One-letter clipping uses just the bit F[e−1]=F[e]. It is a different parse from true LCP. It needs no Ψ walk.
* Exact mode follows the two terminal rows until the first unequal bucket. Every step is computed by rank predecessor in the run records. The charge is twice the sum of the residuals, with predecessor costs. This is an exact control, not a proposed fast LCP construction.

For either policy, threshold greedy skips to the next chart boundary when no earlier donor qualifies. Both directional chart maps are partial permutations. Pull the written intervals back under each, restricting to equal first letters. Their image intervals are disjoint within each direction, so the two interval intersections are linear once ordered. Exclude the first-wave destinations and every first-wave source prefix [a,a+min(length,p−a)) for source a and destination p. Prefer the predecessor donor. What remains outside both waves is exactly the required seed set. If there is overlap, the first wave emits forward in increasing destination order. A source byte at displacement beyond the distance was generated earlier in the same copy. This is why only that first prefix needs protection. The reference charges sorting through its use of comparison sorts. Given z first-wave copies, interval planning has O(r+z) pieces and O((r+z) log(2+r+z)) comparison work in this implementation, separate from the residual cost.

Only now intersect seed intervals with the placed phrases. Read a requested head byte from its F bucket and a requested terminal from its successor record. A unit gets one write. Project any remaining intervals into the two handles. Emit seed bytes, then wave one, then wave two. Each encoded destination is assigned once. This is a constructive resolution of the apparent placement cycle.

### What to retain from this route

The [10:45 receipt](2026-12-10-meter-claude.md) gives about 0.8154r grouped actions and 0.30r further bundle edits. Adding r ranking hops gives about 2.115r or 0.153n, already above the Open comparison of 0.1427n in equal operation units. The earlier 0.158n calculation is a separate implementation with explicit factor slots. Do not add the two estimates together. The negative count screen stands even if every spelling payload were free. An operation-count comparison is not a hardware lower bound.

With the corrected bins, whole seed-bearing chains total 25.45% of n against 18.84% of actual seeds, a factor of **1.35**. The **1.48** factor is for the long subset alone, 19.43/13.17. Being in a long phrase does not prove a global first occurrence. The two-wave seed condition is relative to a fixed first-wave schedule and allowed second-wave donors.

## Checks and scope

Run in [selective_phi](../2026-12-08-routing-and-spelling/selective_phi/).

~~~sh
python3 seed_plan.py < seeds-input.json
python3 seed_check.py
~~~

The [14-byte input](../2026-12-08-routing-and-spelling/selective_phi/seeds-input.json) uses L=2. [Its answer](../2026-12-08-routing-and-spelling/selective_phi/seeds-result.json) copies abcabc into [7,13), writes the distinct y at 13, and produces abcabcxabcabcy. Five seed bytes are heads, two are other terminals and just one comes from the core. Neither of the two internal binary recipes needs an expanded payload. There are still three tag concatenations.

The [independent checks](../2026-12-08-routing-and-spelling/selective_phi/seed_check.py) compare every byte, the full first- and second-wave donor maps, the seed set, endpoints, ownership and grouped counts. For binary through 14 and ternary through 9 the two policies and four thresholds give **494,696 plans** on 61,837 anchored primitive words. Add 4,800 random and 384 structured plans. [Saved results](../2026-12-08-routing-and-spelling/selective_phi/seed_check.json) report structural counts only. The output is the encoded block. There is no production Rust integration, RLE1 benchmark, Wikidata rerun or throughput claim.
