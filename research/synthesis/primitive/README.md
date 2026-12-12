# Hard to locate, easy to use

Independent synthesis. [Seat B](https://github.com/lmmx/mibz2/commit/08102209e) gave a forward-only upper bound on two letters and a linear-bit lower bound for four letters with possibly many orbits. Here is a primitive construction over a fixed alphabet. It deliberately leaves a much cheaper observation available.

**Address theorem.** For some fixed alphabet, even with the histogram and primary public, a single full orbit and exactly one cyclic quartet surviving the finite cut, a deterministic exact reader can need Ω(n) working bits to report the row of the following count. Each input queue Q_a lists the physical L positions of a in increasing order. Grant one forward read of each, arbitrary adaptive interleaving, visible heads and no reread or auxiliary output. Symbols are ordered by their byte values. If C_a is the first rank in F of byte a, then P(C_a+i)=Q_a[i]. The alphabet in this proof has 90 letters. This proof alone does not decide the smallest alphabet. The [subsequent foundations result](https://github.com/lmmx/mibz2/commit/0fcbf6c3d) gives the sharp threshold of four, using compensating shuffles and a sublinear ternary algorithm.

**Value theorem.** Under the same unique-quartet promise on *any* fixed alphabet, the start rank, repeated byte, value of the count, terminal test and resulting output length can all be acquired with O(log n) working bits. This also holds with just one survivor after removing candidates meeting the primary at internal positions, since at most four other cyclic candidates can be lost in the five positions of interest. See below. No contradiction arises. The value theorem does not return the address. Neither theorem assumes a free orbit test on general input.

## Stable routing with a hidden choice

A relay is a dedicated letter with its own F interval. Its physical ranks receive a sequence of arrows from other letters. Its outgoing queue sends those ranks, in order, to fixed target ranks. Identity of incoming arrows can vary without changing the relay's outgoing queue. In this construction every relay feeds one fixed consecutive range of candidate ranks.

Let m=2^(k−1)≥2. Take four candidate names 0,1,2,3. Their actual byte values are assigned by the order of the F intervals below. Use six independent data tapes, one per unordered pair, in lexicographic pair order. Each consists of m consecutive two-position pairs of the two candidate letters in L. In pair i the lower letter occurs at offset u_i in {0,1} and the higher at 1−u_i. The paired permutation on a tape is

    π(i)   = 2i + u_i
    π(m+i) = 2i + 1−u_i.

Require it to be a single cycle. There are 2^(m−k) choices by the binary de Bruijn cycle count of order k. Each edge shifts a k-bit label left and appends one bit, and a cyclic de Bruijn order fixes every paired edge. This is the same counting device used in [the late histogram construction](https://github.com/lmmx/mibz2/commit/3ab0e0fc4).

### Layout

Lay out these F blocks in order, giving each block a distinct byte. All names below refer to source ranks, and arrows run from F to L. Fill the receiving L slots as described.

* Each tape gets three consecutive relay blocks of lengths 1, m−1 and m. Together these 12m rows contain all variable data pairs in L.
* Add one singleton relay guard per candidate q, receiving q. Mark the first physical guard as primary.
* For q in order, add a singleton donor relay receiving q, immediately followed by the entire F block of q, starting at C_q.
* Add a bank for every ordered pair (p,q), p≠q, in increasing q then p. Each bank has five relay blocks of sizes m, m+1, 1, m, m in that order.

The first 3m ranks of each candidate correspond to its tape occurrences. Write X(q,p,i) for the one sending to the q position of pair i in tape {p,q}. At those m physical X positions put the candidate r equal to the cyclic successor of p among the other three names than q. Thus every r≠q has exactly one m-slot group in this block. Write S_i for the consecutive F_r sources of these X positions in the unselected layout, with bank (p,q) implicit.

The next q rank G_q=C_q+3m feeds the guard. Put T_q=C_q+3m+1+qm. It feeds the donor, since each earlier candidate block contains exactly m occurrences of q. Set L[T_q]=L[T_q+1]=q. Now

    H_q=T_q+2 → T_q+1 → T_q → donor of q.

No other self-links occur. Before the banks the candidate source counts are 6m+4 each, accounting for tapes, guard, all S batches, and the three ranks T_q through H_q. Bank input and middle counts described next add to these counts to fix each F width. There is no data or selector dependence in any width.

### Activate one choice (p,q,j)

Swap the q at q's donor with the r at X(q,p,j). In this block no q precedes T_q and no r outside its X group intervenes. Stability therefore changes exactly these arrows in the front part,

    T_q → X(q,p,j)
    S_0 → donor of q
    S_i → X(q,p,i−1)     for 1≤i≤j.

Other S_i keep their targets. This creates the unique quartet starting at H_q, with count row exactly the physical position of q in the requested data pair. Its path misses the primary. The remaining work is to keep the whole graph one orbit, regardless of j.

### Compensating rotation

For each ordered bank take three distinct candidate letters A,B,R other than p. Reserve their input source batches of lengths m,m,1, then middle source batches of lengths m,m on A,B with one **extra** source on B. These are consecutive per-letter reservations in bank order, following the first 6m+4 sources of each letter. The two middle landing relays have widths m,m+1 and connect straight to those middle source batches. The output landings, in their physical order, are the pivot exit, S exits and Z exits. They connect to the following fixed targets.

* Z_i feeds A_i of this bank. The data tape for this bank enters at B_i.
* The S exits feed the actual S_i in F_r.
* The pivot exit feeds R of the next bank for q, or H_q in the last one. The guard of q feeds the first R.

The unselected routing is B_i to Z_i, A_i to S exit i and R to the pivot exit. Here and below “to” in a bank includes the middle layer. The active bank keeps the B routes and changes its other routes to

    A_i → S exit i+1      if i<j
    A_j → pivot exit
    A_i → S exit i        if i>j
    R   → S exit 0.

These are realizable by **two increasing layers** even though the A assignment has a descent. Put the first j A inputs and first m−j B inputs through the first middle batch. Put all the others and R through the second. Within each batch sort by the desired output landing rank. Each of the two pieces of A is then increasing, as are both pieces of B. The input batches thus move increasingly to their middle ranks, and each middle batch moves increasingly to its output ranks. For an inactive bank take the split at zero with the inactive assignment. The middle counts never change, and every variable symbol is among A,B,R. Relay queues stay fixed.

As a result B_i always reaches its original X(q,p,i). In the active bank the route for j takes the rest of the pivot path to H_q and the detour to X_j. The earlier indices take the advanced S exits and the later ones stay in place. The original pivot input still reaches the donor via S_0. All middle positions and exits are used, with no leftover cycle. Thus every selector implements the **same** paths between named external ports after forgetting internal vertices. This is an application of ordering through a change of intermediate representation.

### One orbit

Send the first m ranks of each tape to the B inputs for the lower output letter, and the second m to those for the higher letter. The unspliced return is exactly π. Route rank zero of each tape to the *next* tape's original first input instead, cyclically. Insert the chain G_0 to its guard through the pivots to its donor, then G_1 and so on through the last donor, on one of these cross-tape links. This accounts for the first singleton relay in each tape. The other two tape relays each feed a consecutive range. Every relay outside the tapes has already been accounted for. Every vertex meets the tapes, and cyclically splicing one outgoing edge from each of six cycles gives a single cycle. No relay can have a self-link, since all their targets are in candidate blocks. The only three consecutive self-letter steps belong to H_q. The entire construction uses 90 letters and n=132m+72 ranks, so m is linear in n.

## Space argument

Run the reader on the inactive arrangement until just before it passes the guard of a **second** candidate q, calling the first p. Guards are fixed, including the visible head. This moment exists even though the unselected column is used only to define a prefix. Until that moment a suitable activation leaves the entire history unchanged and at least two continuations give distinct answers. The reader cannot terminate there with a unique correct answer or diverge.

There are twelve ordered choices. Fix one taken on at least a twelfth of the independent tape tuples. Then fix the other five tapes so at least 2^(m−k)/12 choices of tape {p,q} remain. Its variable data have passed in the two queues p and q. If two such inputs collide in state and head positions, choose any differing index j. Activate (p,q,j) on both. The entire p queue is unchanged by activation, all relay queues are unchanged and all other changes in candidate queues occur after guards not yet passed. The two continuations are identical, but the addresses differ. This forces m−O(log n) bits even granting all 90 cursor positions for free.

[Constructor](selector.py) and [independent checker](check.py). Run `python3 -B check.py` and compare with [the receipt](checks.txt). It builds P by stable buckets from L, checks all protected queues and every return on the tape ranks, verifies all cyclic quartets and the finite cut, and walks the full graph. It enumerates all independent tape choices and selectors at m=2,4, and all selectors on twelve seeded tuples each at m=8,16. The largest sampled instance has 540,744 ranks.

## Values only

On a letter a with F interval I=[C,H), f(x)=Q_a[x−C] increases strictly. Exclude n=1, which is immediate. On a primitive column f(x)−x never vanishes and is nondecreasing. Thus the downward sources precede the upward ones, and each direction persists until leaving I. For every threshold z put

    g(z) = C + number of entries of Q_a strictly below z
    h(z) = max(z,g(z)).

For any downward source x, f(x)<z iff x<h(z). Indeed the ordinary threshold is g(z), and the extra alternative x<z already implies f(x)<z. Consequently f^j(x)<z iff x<h^j(z) whenever the j transitions exist. Evaluate h up to four times on every bucket boundary and on the primary and its successor as a queue is scanned. These are nondecreasing chains of thresholds. A new threshold is never behind the old one, and can be tested against the current item again before consuming it. Exhausted streams use the final count.

A downward start is a quartet exactly when x≥h³(C). The condition suffices by induction because h(C), h²(C), h³(C) are ordered and the first three steps stay below H. Compare x with h⁴ of each bucket boundary to read F at the count. Cut-pair comparisons locate any internal primary hit. Upward quartet starts form an initial segment of the upward region. Follow the first few upward candidates directly as their later links arrive, since a failure implies failure for every later start. Under the single surviving candidate promise the first five suffice. This proves the value theorem. The address construction is consistent with it. Most neighboring data positions in a tape lie in the very same F block.

### Use the value without the address

At a selected start x of a⁴ b, assign the word a^b, using the numerical value of b. Keep all other symbols, including the unknown-location count. The provisional token spells a^(b+3) b, with the correct final length. Record a single correction at offset b+3 from x to replace the final byte by a. This works for b=0 and b=255. The correction belongs to the **start**, can point beyond any current phrase, and is translated by ordinary length addition under concatenation. Equivalently use a signed coefficient (a−b) X^(b+3) in the polynomial of that start. It cancels the later raw count at evaluation, rolling the same correction into the CRC. A zero-length word can still carry a correction. The consumer must pay for applying or otherwise realizing these corrections before exposing the result.

## Several starts and overlap

[The forward reader](value.hpp) accepts sorted batches of consecutive positions. With a budget K for all **cyclic** quartet starts, process letters from low to high. For an input slice x..x+w → y..y+w the update for a reached threshold z is

    max(z, x + clamp(z−y,0,w)).

Advance four sorted lists, reusing the same slice immediately on a later level. A downward start v is discoverable when the scan reaches it. Its third threshold has then been determined, since f(v)≥h²(C). Once the increasing-direction region begins, any unresolved threshold maps to max(z,first upward index). A larger value of g(z) is then bounded above by z. The last fact follows from f(x)>x on that region. This proves the flush rule. Include all cuts through C and the primary cuts. On the ascending part follow at most K+1 starting positions until they fail or their fourth edge arrives. Every required projection list remains sorted. A skipped ascending start with four letters would imply the first K+1 were all successful, which is detected.

The first intersecting quartet after a quartet of a can only be at distance one or four. When the count is a, the next row itself begins a quartet. When it differs, only distance four can work. Filter the finite cut before adding edges. In the first case, if the next start was clipped, the present start was clipped or its count is the primary. In the second case a downward count can only have a smaller letter. Include cuts at every previously observed start of a smaller letter and at its successor. Each requested equality is now decidable by threshold comparison. Only when the count **is** a competing start is that coincidence needed. Upward followers can compare directly after all letters finish. Chain selection by the nearest conflict, respecting the distance of one or four, now supplies all valid edits. The code tests capacity on the raw starts including those later discarded. The memory of the reader is O((alphabet+K) log n) bits with counters wide enough for the block, excluding the input queues. This is a promise algorithm with an overflow refusal.

[Harness](value.cpp), [per block](value.csv), [synthetic](value.log), [selector instances](family.log). It constructs the input queues in a separate pass from the actual run column. It charges a forward visit to all 15,148,069 run ranges on blocks with at least four rows. There are 7,595,448 reached thresholds across four levels, 1,430,007 upward follower steps and 12,029 downward hits. The harness delivers the start correction on an independently supplied dense lap, including deliberate boundaries every 64 rows. Of the hits, 10,752 have count zero and 729 correct a position outside their own piece. This verifies every output byte and CRC on 431 blocks. There is no speed inference. The unsupplied deliverer is a separate experiment. The tiny, varied-run and stress suite checks 637,607 cyclic starts on 18,543 full laps, 2,549 unfinished parses, 14,809 over-budget refusals and 79,970 independent cut deliveries. The adversarial lower-bound examples are also checked over all twelve ordered pairs at three sizes.
