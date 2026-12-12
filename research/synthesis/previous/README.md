# Compute the displacement and the previous slice together

[Initial question](PLAN.md) · [Interpreter](query.hpp) · [Independent gap calculation](count.hpp) · [Counts](totals.txt)

The [first-use calculation](../next_request/README.md) was sending the same answers to many different destinations. Keep the answer at its own entrance, and learn it from actually **writing output**. Here an entire priority family can be priced by two comparisons on the chains of adjacent rows. Making far fewer new letters can cause many more calls. There is still a serious physical failure. The first version **installs 192 million individual addresses** even in its best request order.

## What is an answer?

Treat every run as the translation Ψ from its interval in F back to its source in L, labelled by its byte. Compute the histogram and distribute. Isolate the primary row p as a singleton in F, retaining its translation, and give that strip highest priority. Other priorities may tie. For a row x in strip v take the path from x **up to** the next strip of priority at least v. Exclude the landing. On a new request write the first byte and execute the lower requests in order until this condition holds.

Carry an interval of displacements about x valid through the path. Start with the slack to both edges of v. At each child take the minimum left and minimum right of the slacks returned from there. This is exact since composition of translations adds their shifts. In the first policy also include the landing **strip**. Using the landing's cached answer boundaries there would oversplit the classes. For example L = ff ×4 followed by 00 ×5, cut the first run 1+3 and take p=5. The new answer contains the entrance interval, final displacement, output start and byte length. Save it only for width greater than one. It can be used at any row in that interval simply by copying a completed, disjoint prior output slice and adding the displacement. The original strip can be retrieved for a landing. A live ancestor is of strictly higher priority, so two unfinished occurrences of the same strip are impossible. The p call terminates exactly at the end of its marked orbit. In a shorter orbit other components need never be opened.

One can also **omit the landing test from the interval**. When an old answer lands too early the caller continues testing. Every strict interior is still lower than the answer's initial priority, hence lower than the caller. No stop required by the caller can be missed. Where two intervals overlap, their lists of visited strips coincide up to the shorter length by determinism. Therefore the longer one's interval is included in the shorter one's. On a fresh visit we may only be overwriting with a shorter word on a larger interval. The lazy policy does so. This makes tests very different in some orders. U starts unseen strips tied above all seen non-primary strips. Assign their priorities by increasing first visit on entry. This gives exactly the final static comparisons within every request since any unseen strip has higher priority than all earlier non-primary starts.

Both interpreters operate directly from runs, length and primary. Dense positions and an explicit stack were used to isolate the mathematical question. This is **raw inversion**. The synthetic testing contract on a short orbit is the first marked lap. There is no RLE1, CRC, front end or paid decoder claim. A related implementation in the repository, [v9](../../decoder-composition/demand-driven/src/v9_demand_fl.rs), caches short literal paths. Here the choice of length comes from a nesting order, the response is a reference into the output, and the stack learns answers while executing other answers.

## Price all requests without executing them

For a full marked orbit and the first policy, grow the unshared call tree in thought. Every position except p is the child of the nearest earlier position of strictly greater priority, as is seen by popping lesser or equal entries in a monotone stack. A type is the sequence of strips starting at a position through and **including** the landing strip. The occurrences of one type occupy an interval of starting ranks by translation. Their arities and ordered children agree. Its first occurrence must issue a new call. If hidden inside a copy there would be a still earlier corresponding occurrence. A singleton type is never needed again. Each other evaluated occurrence copies. Hence

* fresh letters equal the number of distinct types,
* calls equal one plus the sum of arities over the distinct types,
* the number of filled positions is n − fresh + stored.

Now take every gap between adjacent rows internal to an F strip. Link to its translated gap if that gap is internal too. These are disjoint chains, since a cycle could never reach isolated p. On each chain read the priorities in forward order. Start both counts at r, the number of marked F strips.

1. Add one fresh letter for every **strict maximum from the right**. Two adjacent starting ranks have identical types exactly when they can stay together until some later priority at least as high. That requires one such priority within this chain.
2. Add one call for every **weak maximum from the left**, and also for each position whose nearest earlier strictly greater value is a strict maximum from the right. To see this, label a child with its parent's type and child ordinal. The rows with one label form an interval, a translate of the parent interval. Adjacent child rows coincide in label exactly if they can go back together to a common parent gap and that gap does not split types. The parent must be the nearest earlier strictly greater priority. If no such priority exists back to the head of the chain, the equal displacement from a single parent type is impossible. Distinct labels plus the root are exactly the calls above.

For h chains, s of them singletons, this gives **fresh ≥ r+h** and **calls ≥ r+2h−s**. The first position always counts as a call and the last always does, either directly or through its nearest greater predecessor. For length at least three, exactly two calls requires the first priority to exceed every interior one and the last to be at least the first. Otherwise an interior is a weak record or the first is a strict suffix record and charges the second. These conditions also suffice. They are local. A single priority per strip need not satisfy them simultaneously on all chains.

The [audit](count.cpp) uses dense rows, separate from evaluation. The chain law is a way of comparing mathematical choices, **not** free information for the constructor. It matches calls and fresh letters on all 431 blocks for seven orders and on 94,801 full-orbit synthetic order tests. The [two policies](probe.cpp) match the dense period and every byte for 673,540 synthetic cases, including other cycles, and 6,034 pinned tests.

## Why spelling by itself fails as a price

One copy, 209,706,557 raw bytes, 15,148,567 marked F strips, 3,337,036 chains, 1,039,057 singleton chains. The call floor here is 20,783,582. Millions of operations, exact landing on the left.

| Higher priority | Fresh | Calls | Lazy fresh | Lazy calls |
|---|---:|---:|---:|---:|
| Narrow W | 20.13 | 54.52 | 15.31 | 46.01 |
| Wide H | 25.39 | 43.35 | 25.15 | 43.50 |
| Later first U | 19.60 | 75.32 | 15.31 | 67.19 |
| Larger F start L | 27.59 | 48.10 | 25.06 | 47.03 |
| Smaller F start R | 24.87 | 39.15 | 22.66 | 38.04 |
| Multiplicative hash D | 24.52 | 41.15 | 18.43 | 47.74 |
| Narrow with tied widths up to 16 B | 19.73 | 55.31 | 15.21 | 49.74 |

Changing the order from U to R spends 5.27M extra new letters and removes 36.17M requests. Even R lazy has 15,384,261 copies including only 2,513,332 of at least 16 bytes, which supply 138,856,616 bytes. It stores 5,348,794 answers of which 2,271,583 are single letters and fills 192,429,270 positions. So abandoning all incidence lists still left a dense address problem. Can priorities observe where adjacent rows come together or separate without even forming chains? Can we remove the need to install every answer at every compatible position, even if that requires paying for more literals?

Reproduce both receipts, ASan and UBSan on synthetic inputs and five pinned blocks with `bash research/synthesis/previous/replay.sh "$scratch" "$data" 3` after [fixture recovery](../diagonal/replay.sh).
