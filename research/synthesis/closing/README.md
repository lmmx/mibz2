# Obtain an output recipe as the calls close

[Motivation](PLAN.md) · [Why these orders](../feedback/README.md) · [Constructor](close.hpp) · [Exact check](audit.cpp) · [Totals](totals.txt)

The raw material is just maximal runs and the mark. This is a direct return construction with no selected-row mask, no supplied choice of which returns to use, no native row table and no request to identify repeated spellings. A name is created by visiting an unfinished call. That same event allocates a range of the final route. One closure can supply the next address and label of many unrelated visits. Unlike the [supplied-program schedule](../provisional/README.md), the order, contacts, tickets, word intervals and route are all actually built here. This first proof implementation uses wide vectors, a complete refinement graph and a separate verification walk. Its data volume precludes a speed claim.

## Construction

Use the common refinement of ranked images with sources from [the feedback law](../feedback/README.md). Its e intervals serve twice. The incoming and outgoing ports of each vertex are contiguous ranges of the very same array. Isolate the primary, and keep its strip open as a bottom frame so that the edge entering it receives a ticket. For the reverse search keep the other end of that edge open instead. Start a search at the widest strip above this frame. Finish the bottom one, then process all other components. No connectedness or primitivity requirement. The artificial start may change the cuts slightly from the simple DFS price.

In the search following LF, each strip returns to its callers the complete answers for walking LF **from** each of its inputs up to the next cut. A call on a white strip opens it, a call on a closed one already has its subanswer waiting. A call to an open frame cuts that port. Allocate a contiguous interval of tickets and return just their names with empty words. No need to choose new addresses later.

When a frame closes, concatenate the replies of its outgoing ports. The LF image is in source-offset order. Append this frame's L letter to every fragment, giving a word in *forward output order*. Divide the result among the frame's incoming ports using their widths. Copy a prefix of a word into a new fragment only on an interior split, keeping the old word on the other side. The two logical strings and all their current bytes survive the split. Already cut ports take their final answers immediately. Every other port gets exactly one subanswer for its future or waiting caller. The cyclic dependency has disappeared. In particular a self edge first supplies an empty identity and then receives a result. The executable uses an explicit stack and reusable list nodes.

Consider the reply on a cut port starting at ticket d. A fragment maps d+i to e+i for 0≤i<w along LF, with a common reversed word W. For forward reading, put **(d+i,W) at e+i**. Every e+i is the end of exactly one such path by bijectivity of LF. Therefore all stores are final and unique, and the Ψ reader can start at the ticket of primary. The reverse search instead propagates in the other direction, reverses the accumulated strings, and exchanges the sides used for final addressing. These are independent implementations of the two directions within the same closure law. To handle a short marked cycle, stop at the specified raw length even inside a record.

The sum of materialized spelling lengths is exactly the number of fragment appends plus the bytes copied on interior splits. Each such byte remains present in a final word. This equality does not pay allocator growth, pointer movement or the operations on lists, all of which are real. An interval can carry arbitrary input identities. The values need never be compared. For BWT the path label is constant because membership in the same run at each step forces it. A variant with an arbitrary function at each strip yields the same composed function for a whole interval of inputs.

## Exact number of splits

Look at adjacent rows **internal to a strip**. Their LF images stay adjacent. Keep a directed gap edge if the image is again internal to one strip. Of n−r gaps, n−e continue, one for each internal gap in the common refinement. In/out degrees are at most one. This leaves e−r chains plus possible rings.

The interior of a cut port marks the corresponding passing gaps. On one chain every marked gap except the last stays together until the next mark. The last encounters a genuine strip separation before returning to another marked gap. It therefore causes exactly one extra fragment. An unmarked chain contributes none. A ring has a cut since we have broken all directed cycles of strips, and all its fragments stay together to the next mark. There is no extra split. Hence for this unmerged representation

    words = cut ports + number of distinct gap chains hit by the interior of a cut.

The proof is unchanged on reversing traversal. This is a connection with [difference propagation](../differences/README.md). The fixed charge per chain means that cutting through many gaps can be cheaper than cutting many thin pieces. The mark set is made by the construction. It is unrelated to equality testing of the output strings.

## Exact observations

[Data](proof.csv), [independent gap walk](gaps.hpp). On all 48,110 tiny cases including arbitrary columns, periodic cases, every mark in the exhaustion and deliberately long repeated byte strings, both directions recover each marked letter and its period. The checker also verifies the gap rule, including rings. On the pinned copy the same checks and a scalar RLE1 comparison against every fixture pass. The CRC column belongs to the checked decoded reference. The measured construction produces encoded words. Integrating expansion, CRC and transport into a priced reader is a separate responsibility.

| Direction of calls | LF | Reverse |
|---|---:|---:|
| Cut ports | 454,789 | 1,318,946 |
| Visit slots | 19,051,907 | 21,062,627 |
| Distinct chains hit | 1,885,107 | 1,624,024 |
| Of these hit more than once | 1,227,443 | 1,248,272 |
| Final word records | 2,339,896 | 2,942,970 |
| Fragment appends | 28,426,820 | 30,547,666 |
| Logical copied bytes | 10,215,886 | 9,325,588 |
| Max active fragments on a block | 13,690 | 15,902 |
| Max stack depth | 14,038 | 14,963 |
| Max visits, words on a block | 104,099 and 22,034 | 109,366 and 28,142 |
| Longest word | 154 | 186 |

The LF result could use a 17-bit ticket and a 15-bit spelling number in one 32-bit load on every block. With a four-byte offset and length per word and exact literal bytes that gives a logical 124,209,918 B plus framing. No transfer price inferred. The per-run graph, construction of the words, visits, missing cache lines and actual validation charges remain substantial. A tighter number of visits than Open's 26.57M need not reduce any material cost in the reader. Next test the direction in which the event of naming a ticket can place its unfinished computation in the eventual output slot itself.

Run `bash research/synthesis/closing/replay.sh "$scratch" "$data" 3` with absolute paths and the [pinned data](../diagonal/replay.sh).
