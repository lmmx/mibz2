# Packed periodic motion and observations

## §135. Arbitrary interruptions of periodic motion in parallel

There is now a route to parallel inversion on the actual mathematical input, and to the stronger construction with interruptions, from §131. The first new piece is the problem of §§92,99. I will give a polylogarithmic-span algorithm with the same work bound in the case needed. This has its own interest. The length of a path, the number of rounds of circulation and even the number of *changing* rounds of circulation can all be much larger than the span.

### Statement

A ring of q lists in known order, with $q=O(w)$ for logarithmic word size w. There are A positions. Each list has a packed survival bitmap. Send the survivors in order to one contiguous sublist of the next list. Its other positions are births at its left and right ends. Deletions and births have a common total D. A second packed bitmap marks Q questions across the lists. For every birth return the particular deletion at the end of its trajectory and the number of positions visited including the deleted one. Return all questions on each trajectory in traversal order, each with its own position on that traversal. On a cycle without a deletion, give the cyclic list of questions and their offsets relative to a common phase. No separate record is needed on a cycle without questions.

The cost is deterministic
$$
 O(1+q+D+Q+A/w)
$$
work and words, with depth polynomial in w. Read-only sharing and distinct writes suffice, with standard prefix operations by binary trees. Bit extraction and deposit on bounded fractions of a word can use small tables as in §91, paid collectively across the instance. The following proof accounts for the address of each reported event. This applies to the mathematical periodic part of fixed-alphabet BWT with the small-period threshold of that section.

### Open a single tour

Cut at a shortest list of length a. Start with the a positions there. In each step delete as indicated, then insert births at the next list's ends. Insert new births at the cut list in the last step too. Use implicit names in the middle of an $a+2D$ bit interval. Assign new births unused positions in order at the *outer* ends, even if the earlier entries by the same end have died. A view of the live positions remains in array order. Only the extra 2D positions need explicit birth records.

Work over all q steps on this entire mask is affordable since $qa\le A$ and $q=O(w)$. Use prefix counts on the live mask. A word learns which slice of packed questions and which slice of packed deaths are to be deposited on its live positions. It can do both independently and clear the dying positions after taking the questions. Birth intervals are contiguous insertions in reserved areas. Handle adjoining word fragments by ordered combination. A step costs the mask lengths in words plus each enumerated event and O(1). Retain the deposited question masks by phase. OR across phases to index by rank all implicit names ever questioned. In a second sweep of these question masks, append to the indexed list of each name the questions in that phase with the known offsets. A name receives at most one append per phase. This needs no shared write and $O(Q)$ individual operations. A very long run of silent original names never receives an array entry per position. Deaths of original names use a similar rank index into their records.

New births that die during the open tour are settled. On the surviving original positions of the reference list the one-tour map has the form
$$
 j\mapsto l+j-\mathrm{rank}_E(j).
$$
Here E is the sorted set of original names that died and l is the number of surviving births at the left. These births, then all surviving original names and then the surviving right births are in array order. Rank counts strictly earlier elements. Put $e=|E|$. There are $e-l$ surviving births at the right. From just after the l-th death to just before the next (with boundaries −1 and a where missing) the map is the identity. The corresponding trajectories are closed q-cycles. Their list of questions already has the required form.

On the left side, from index 0 through the l-th death, scan positions in order with a queue initially holding the l surviving left births. For each position take the first label. If the corresponding original name died, assign its deletion to this label. Otherwise requeue the label. Its target is exactly the displayed formula, since each success enters after the l initial positions and all earlier successes. Thus a label still present when processing one position identifies the trajectory of that position. The right side is identical in reversed **reference order** with the reversed list of right births. Never reverse the questions occurring within the tour of one original name.

At a reference position, begin with the elapsed length from the birth to its first appearance at this list (zero if inserted at the last step), then add q times the number of earlier requeues of its label. Add the offset of any question within the current open tour. For the terminal distance include the tour through the actual dying position. This also determines the exact order. It suffices to concatenate in queue order the nonempty question lists encountered by one label, preceded by the questions on its own partial birth tour.

### Prefix of the closing queue

Call one complete scan through the current live labels in their initial order a pass. A label present in pass j, numbered from zero, has been requeued exactly j times previously. Its final deletion pass will count all its requeues. Write b for the number of starting labels on this side and u for its number of reference positions. Use a marked reference slot whenever its open-tour identity has a nonempty question list. A pass containing any mark or death is active.

Process at most $w^4$ **active** passes in succession. While the live count is v, skip all the complete passes that fit before the next marked or dying slot by division by v. The next v positions form an active pass. Use packed deposit into a bitmap of the live labels, exactly as before, with a separate event for each question list or death. Append the question lists by links, without reading their contents. When storage of the live bitmap exceeds twice its live count compact its explicit labels, charging writes to the removals since the previous compaction. Initial storage of b labels is affordable. Enumerate event slots in advance, or point at the next ones by prefixes from the two event bitmaps. The work is bounded by $O(1+b+Q+u/w)$ since the v positions of every active pass are disjoint, and each active pass has at least one paid event. A parallel mask pass or a compaction has polylogarithmic depth, and so does this whole prefix. If any v labels remain, crucially
$$
 v\le u/w^4 ,
$$
because all the completed active passes had at least v positions each.

### Tail with very few deaths relative to its number of covered positions

Take the ordered list of the v remaining death positions. Ignore all questions for a moment. Each step now consists of s successive requeues followed by one death. The current size h is known in advance by the death index. Put $s=zh+r$, $0\le r<h$. Represent this step as a function on intervals in the current order, with one additive integer cost (requeues) per interval. The following are its only pieces, with empty intervals dropped.

* $[0,r)$ goes to the last r positions of the resulting list by translation, cost $z+1$.
* Position r dies at this particular deletion, cost z.
* $(r,h)$ goes to the first $h-r-1$ positions, cost z.

Form a balanced composition of these functions. Keep dead singleton outputs in the first function, split surviving intervals according to their intersections with the **domain** intervals of the second function, add the corresponding costs and compose the translations or deaths. The number of pieces of the product is at most the sum of the two counts. In the intermediate order the surviving images and the domains are two interval partitions, with at most the sum of their sizes in their common refinement. Dead singletons have already been counted once in the first function. Sorting boundary records by intermediate position, taking prefix information, then restoring input order suffices. An elementary logarithmic-squared-depth comparison network (bitonic sort with padding) makes the cost per node on t records $O(t\log^2(t+1))$ with polylogarithmic span. At the root every starting label has its own death and exact number of earlier requeues **in this tail**. Thus
$$
 O(v\log^3(v+1))=O(u/w)
$$
work has purchased their precise lifetimes. Add the count of passes from the queue prefix for the original offsets. The weight of a death always excludes the act of dying.

### Reporting possibly very many questions in the tail

A logarithm *per question* in the last step is not affordable. Instead use the death passes $p_i$ of the residual labels i in their initial order. Number residual passes starting at zero. The sequence of death events already has these numbers in nondecreasing order. Pass j is exactly the labels with $p_i\ge j$, in original order. Its start among the residual reference positions is
$$
 B(j)=\sum_i\min(j,p_i+1).
$$
At successive distinct death passes compute starting positions by ordinary prefix sums of run lengths times live counts. There are v individual deaths. Between changes of population divide the distance by the corresponding live count to assign any requested position to its pass. Use a sorted merge of the marked positions with the boundaries of the constant-population stretches. There is no need to allocate a header per empty pass. Throughout, merging two sorted arrays of total size y has a simple linear-work polylogarithmic-depth implementation. Choose output boundaries every $\lceil\log_2(y+2)\rceil$ positions, binary-search for their two stable input prefixes independently, then serially merge inside each resulting short job.

Keep only passes containing questions and partition them into epochs by the high bit of the live count. In each epoch use as a base the ordered sequence of labels present at its first retained pass. Compute the base by enumerating the v labels for each of at most $O(w)$ epochs, affordable after thinning. Its size H is at most twice the number of labels present on **any** retained pass there. The sum of H over epochs is O(v), by the geometric series. For each retained pass allocate a bitmap on that base. It should have bit 1 for the labels still alive. All these bitmaps cost $O(Q+u/w)$ words because their populations are disjoint visits.

Build them without scanning H fields per pass. In each word of the base there are at most w phase changes of the word's live mask, given by the death pass of each label. Sort them, or simply compare them all, to obtain an ordered list of constant masks. Determine their ranges of retained passes by binary searches in the epochs' arrays of pass numbers. The preparation costs $O(w^2)$ per base word **of possibly partial width** (or $O(w)$ per included label by doing only the occupied work), so it fits $O(u/w)$. Parallel fills of disjoint ranges write all required mask words. Prefix counts across a pass give exactly the reference slice of its question mask corresponding to that word. Deposit that slice into the live mask. Enumerating a one in the resulting word gives the original label, its reference address by live rank, its pass and thereby its correct elapsed length.

Finally, per epoch take tiles of up to w **retained passes** on one word of up to w labels. Serial inside one tile is inexpensive. Count each column's events and enumerate them in row order, writing a small ordered list for each nonempty column. Charge the initialization of the column counts to the number of actual base labels per tile. In an epoch with J retained passes this costs
$$
 O(H\lceil J/w\rceil)=O(H+HJ/w)
$$
in all. Partial tiles are covered. Join the column lists by prefix sums over tiles in time order within an epoch. One can use one pointer slot per actual column per tile in these joins. Link to the last question of each surviving label from previous epochs in epoch order, with only polynomial-in-w depth. Every append between lists is by their known first and last records. Every such edge is assigned once. These lists include the questions on the **dying** slot before removal. This completes the promised bound, including return of the exact order of **all** Q questions.

One minor implementation convention. Grids of known variable lengths, for example the masks along many retained passes, can be laid out by ordered prefix sums across the lengths. Expansion uses binary forks over each interval (with logarithmic depth). The times of the expensive comparisons in the tail depend on v. The argument needs only the depth to be polynomial in w. This proof does not claim a good constant. It illustrates why counting changes in the live population as irrevocable serial events would be misleading.
