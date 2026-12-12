# One successor, many requests

Independent inquiry, 12 December. [Initial question](STATE.md). The [general simultaneous minimum](../bank/README.md) assumes every word given explicitly. The geometry in [two stacks](https://github.com/lmmx/mibz2/tree/326bdb126/research/foundations/two-stacks) suggests a different calculation. Let **the letters be distinct states of a partial function**. Every demand is a path supplied by its starting state and length. Only valid paths are requested. Either keep or reverse every word in one experiment. Then the optimum for all letters is attainable by a plan in **O(states + requests)** time and space, ignoring integer overflow but including cycles and arbitrary durations on them. No iteration over request interiors. No strings in the input.

For either orientation use the state order first and reverse the resulting tapes and slices if necessary. Retain only the longest demand D at each start. Any shorter request is a prefix. Return a set of tapes, a tape and offset for each active start, and an assembly plan for the tapes. In the implementation only a tape for a whole cycle has to be read cyclically.

## Trees feeding a sink or cycle

At a fixed state v, all futures agree automatically. The histories reaching v are ordered by the suffix relation. The indispensable occurrences are the **maximal** histories. Distinct histories maximal under extension to the left cannot be shared at any tape slot, even on a periodic tape. In a tree these are the deepest starts in each branch whose path reaches v. At a merge, each child subtree's contribution to the minimum adds independently at v and at each subsequent position it reaches. The empty history from v itself adds one occurrence only where no previous path in this subtree already reaches.

Process trees from the leaves. After the contributions of all descendants, maintain one active record at v, from a segment that reaches as far as any demand below v. Give each losing branch one copy from that record for its entire outstanding suffix. Extend the winner to cover D[v] if necessary. If there is no active arrival and D[v] is positive, start a new tape. Record the position for v before advancing by one. The extension adds exactly the previously uncovered positions on the forward path, which are exactly the extra occurrences forced by the new start. This condition is local to this subtree. A separate branch will still pay independently for such a position. At a cycle entrance treat each further turn as a fresh coordinate on the path. The same argument applies to the unrolled path from this tree.

The donor may itself lose at a later merge or to another child at this merge. Seal each losing segment immediately and the donor later. In reverse sealing order all donors precede their copies. Private prefixes can be filled by at most one visit per tree state. One bulk operation suffices for every copied suffix in the trees.

## The periodic calculation

Number a k-cycle by the integers modulo k. At start s let B be the longest suffix from an incoming tree entering here, P the longest request starting on-cycle here. Extend both functions periodically to integer arguments. A fixed position x now has a forced cost from the trees. Two different tree entrances covering x give incomparable histories, including entrances through the same edge separated by one or more turns. Their last non-cycle letters occur at different distances or are different states. For entrances at the identical time the tree argument applies.

All pure demands covering x are comparable. They require exactly one additional position if the **earliest pure start** covering x precedes **every tree start on the cycle** covering x. Indeed an arrival no later than that earliest pure start provides a longer agreeing past. The converse follows by comparing histories. If there is no pure demand the extra is zero.

At s let R be the maximum of j+max(B[j],P[j]) over the preceding k indices j. Older copies cannot attain a higher maximum. Accept a tree if its end s+B[s] reaches R, otherwise keep the current best. If P needs an extension, add only the interval

    [max(s, R, s+B[s]), s+P[s])

when nonempty. Those x are precisely the positions charged to s by the earliest-pure rule. Future starts cannot change that charge. If a reset s+B[s] ≥ R exists, begin there with that entrance or with no live record. Run this rule for one lap. The next copy of the reset dominates any remnant, so the assignments close. Each extension is assigned to a physical tape containing the request, with its possibly long cyclic suffix provided by a single periodic reference.

If there is no reset, every x requires an extra. For each tree arrival j its end is strictly beaten by an earlier demand. Also the earlier maximum at x strictly exceeds x. Following earlier beating demands must terminate at a pure start because durations are bounded. This gives a pure start covering x earlier than all covering arrivals. One full periodic tape supplies all pure demands. This completes the simultaneous lower and upper bounds, including repeated visits around short cycles. For nonnegative weights per state the same choices minimize total weight.

## Executable checks

[Implementation](functional.hpp) and [test](test.cpp). The implicit plan stores durations as 64-bit integers. The explicit expansion and comparison use small durations only. The test enumerates all functions with possible stops on up to four states, all legal demand profiles through length four and 12,000 further random examples. It checks the actual words and the count of each state against the general greedy algorithm from explicit requests. A separate trillion-step example checks only the plan. [Results](test.log). Run `bash research/synthesis/tracks/replay.sh DIR` for an existing scratch directory.

This result concerns full state identities, even if distinct states eventually spell the same byte. The plan omits the copying traffic, which could still be large. It suggests a more useful transformation. The largest request at a merge brings a writable interval with it. Could the entire computation take place in **the final destinations**? [Next formulation](OUTPUT.md) and [experiment](../destinations/README.md).
