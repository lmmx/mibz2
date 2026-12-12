# One sweep of the full column, with storage chosen by the order

[Plan](PLAN.md) · [Returning a real program](../closing/README.md)

What if the values going through the operation are arbitrary? Put one arbitrary input on each cut port, in order. One pass through each run takes the entire sequence arriving on that run, applies the same transformation to each occupied position and divides the results among the departing ports. No two arrivals have to carry equal payloads. The transformation may be the identity. Even that case computes a generally nontrivial permutation of the inputs. The number of *simultaneously live* values need not equal the size of the column.

## Exact law

Use LF. Isolate the primary position in the runs of L. The source of a run is its interval in L, and its image is the translated interval in F. Each nonempty intersection of an image with a source gives a directed port from the former run i to the latter j, with width w. Incoming and outgoing port lists are physically contiguous in **one shared array**, from the common refinement of the two partitions in increasing rank. With n rows, r runs and e ports, e≤2r−1.

Choose an arbitrary order numbering the runs 0,…,r−1. Cut a port when it points to an earlier or the same run. Let b be the sum of cut widths. Move whole lists of values in this order. At entry to a run all its incoming ports are present, and at exit its outgoing ones are present. An outgoing cut port replaces an input by a finished result. Count finished outputs against the live budget and remove inputs at consumption. At every boundary exactly b values are live by equality of total incoming and outgoing widths at each run. In particular b is at least the largest width. This is a bound on **values**. A chosen storage implementation may need scratch, fragmentation allowance or indirection to find them.

The same proof works on a circle. Give each port forward distance d in 1,…,r, counting r for a self edge. Then

    Σ w d = r b.

Ordinary signed distances cancel by balance. Every backward port including equality has added r. Also every strip order yields a feedback arc set. Conversely a feedback arc set permits a topological order of the residual graph with cuts contained in the set. Thus minimizing b is a weighted feedback problem. In a one-lap instance cutting even a single edge of the underlying row permutation would break its cycle. Restricting the units to whole runs makes it a different problem.

For a port of width w give the w inputs distinct consecutive names. Propagate *intervals* of names, splitting only on a departure boundary inside such an interval. Every descendant carries its original subinterval in order, together with the list of operations performed on it. No test of equal labels. Different inputs stay distinct. Each run v creates at most outdegree(v)−1 additional intervals. The final number of operations on intervals, counting one composed operation per terminal interval, is therefore at most

    number of cut ports + e − r.

A high cost can remain for **obtaining** those operations. Reversing the evaluation gives the same terminal partition in reverse. The [next construction](../closing/README.md) avoids preparing the order and gives an exact price for how many of these budgeted splits happen.

## Screens

[Graph](graph.hpp) · [ready queue](grow.hpp) · [census](census.cpp) · [all rows](runs.csv) · [summary](summary.txt)

The ready queue opens the widest run and processes any now fully supplied runs immediately. When none is ready, force a touched run and assign tickets to its remaining inputs. All pinned graphs can be reached from the initial vertex. The plain fraction heuristic (+2) maximizes the fraction already supplied, with a heap and ties by index. The approximate version (+b) buckets the remaining fraction scaled by the maximum width and uses most recently touched first within a bucket. Priority maintenance in the prototype can rescan empty buckets, with no linear-time claim. Eagerly opening the largest remaining width is substantially worse. The reverse postorder of ordinary depth-first search (+D) also makes a useful control in which the cuts are exactly the contacts with an open frame. It minimizes none of the quantities by theorem. It is good at a *different* one on this data.

| Order | Total live b over blocks | Max live | Cut ports | Runs needing tickets |
|---|---:|---:|---:|---:|
| L rank | 103,519,968 | 457,698 | 9,195,546 | 7,907,064 |
| Ready then largest width | 37,164,300 | 192,869 | 820,752 | 239,782 |
| Ready then highest fraction supplied | 14,590,560 | 71,662 | 627,516 | 337,516 |
| Bucketed fraction | 14,649,730 | 71,399 | 665,960 | 364,931 |
| Reverse DFS postorder | 19,115,262 | 104,098 | 455,564 | 164,550 |

[Fragment experiment](slicing.hpp) · [data](width.csv) · [summary](widths.txt). Across one copy there are 209,706,557 rows, 15,148,121 runs after cuts at primary, 18,485,172 ports. For the bucket rule 2,447,383 final intervals and 43,097,925 total letter positions across their unweighted spellings. Capping runs at 128 cuts total live further to 13,080,076 but raises spelling to 74,506,584 and individual interval updates from 29,632,552 to 48,209,129. At eight, 182,311,440 and 144,700,615. Physical width reduction is no argument for the change. DFS without capping gives 2,341,032 final intervals and 38,610,107 letter positions. This still grants arbitrary aliases and free choice of when to work. The measurements here are counts. The checker uses explicit lists and even a coverage array on all final tickets.

Run `bash research/synthesis/feedback/replay.sh "$scratch" "$data" 3` with absolute paths and [pinned data](../diagonal/replay.sh). Does not use the powered program or any of its advance information.
