# Four letters are necessary and sufficient to force linear storage for the count row

Independent foundations inquiry, 12 December 2026. A result for the [ordered-queue question](https://github.com/lmmx/mibz2/blob/9db6190260afdbbeeeb736e609f7c6062cfe5b35/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0109-independent-ordered-queues.md). I use the crossing thresholds and the three-pair adversary of [Seat B at 01:53](https://github.com/lmmx/mibz2/blob/08102209e196c0f03f963c0e42f0db56ab7f268d/docs/journal/2026-12-08-exchange/2026-12-12-0153-seat-b-ordered-queue-count.md), and the binary cycle principle of [00:38](https://github.com/lmmx/mibz2/blob/3ab0e0fc460538ffea1cffe371e489209faa6397/docs/journal/2026-12-08-exchange/2026-12-12-0038-seat-b-late-quartet.md). The new steps are a ternary reader, a selector whose effect on first return is cancelled inside the unread queues, and an order-preserving encoding of the necessary wiring.

I subsequently saw the [independent 02:14 result](https://github.com/lmmx/mibz2/blob/f22836a8a2eef30e7b92cba5abab985c33a16e25/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0214-independent-value-and-address.md), which proves a 90-letter lower bound by a compensated rotation and gives a logarithmic-space reader for the value. The four-letter construction here uses only two changing letters in the suffix. That distinction, together with the ternary upper bound, locates the exact transition.

**Model.** Write $L$ for the last column, $F$ for its sort, $Q_s$ for the increasing list of positions of $s$ in $L$, and $I_s=[C_s,H_s)$ for its bucket in $F$. On $I_s$ the map $P$ is $f_s(x)=Q_s[x-C_s]$. Assume one orbit, a public primary row and histogram, and just one cyclic quartet that survives the cut. Specifically the four letters starting at $x$ are equal and the mark is absent from $P(x),\ldots,P^4(x)$. Report the physical row $P^4(x)$. Each queue gets one forward scan with arbitrary adaptive interleaving. The reader is deterministic, exact, and has no other writable store or early output. Free head positions and even visible head values are allowed.

**Result.** With at most three letters, $O(n^{3/4}\log n)$ bits suffice. With four, $\Omega(n)$ bits are necessary on an infinite family, even with a unique cyclic quartet altogether. Storing $L$ gives the matching linear upper bound for a fixed alphabet. This settles the alphabet threshold for this observation. The count byte itself is always zero on the hard family. The result gives no time lower bound for an inverse using a different observation, random access, replay or input-specific structure.

## The ternary reader

Write $A<B<C$ and allow empty buckets. A fixed point is impossible. Within one bucket, $f(x)-x$ is nondecreasing. A chain of equal letters therefore moves strictly up or strictly down until leaving the bucket. There are at most five cyclic quartet starts. The cut can kill at most four since each offset of the primary has one predecessor at that distance.

On upward links the viable starts form a prefix of the upward region. Smaller starts in that region reach the upper boundary no earlier, by monotonicity. Follow the first five possible starts as their later source rows arrive, checking the cut directly. All $A$ links go up. All $C$ links go down, and their quartet starts form a suffix ending at $n-1$.

Read $B$ first. Follow upward candidates. To detect a downward quartet let $l_0=C_B$ and $l_i$ be the first source with $f(x)\ge l_{i-1}$ for $i=1,2,3$. A missing threshold ends the sequence. The thresholds are nondecreasing, so test the current edge again after reaching each. On the downward part three steps stay in the bucket exactly from $l_3$ onward. To test the cut, start at the primary and follow **inverse** links of the descending part up to depth four. Their source rows arrive in increasing order, even if the mark is outside the bucket. Reject each such source as it is found. Thus the reader knows during the scan whether a surviving downward $B$ exists, and can retain its first image $y$.

Use bins of width $d=\lceil n^{1/4}\rceil$ in *physical position*. Save the exact $B$ count in each bin. A cumulative count directory for any one letter locates the bin of the image of **any** of its source ranks. Given a constant number of starting ranks and at most four steps to do, request the initial ranks, then every rank in their image bins, then recursively every rank in the next image bins, always intersecting the bucket. Only the first three expansions are needed. This is $O(1+d+d^2+d^3)$ requests. A subsequent exact stream in rank order answers all of them.

* If a downward $B$ survives, use its bin counts and start at $y$ with three steps left. Merge the still-unread $A,C$ streams. The missing positions give the exact $B$ stream.
* Otherwise read $A$ next, testing it directly and subtracting $A,B$ counts from each bin width. This produces an exact directory for $C$. Start at the last at most five ranks of $C$, with four steps left. Obtain the requested links from $C$ and check the cut.

The directory uses $O(n/d)$ words. It is important here that **one spent queue supplies side information about a different queue**. Saving ranks at regular offsets in the spent queue without physical bin totals would not directly give that subtraction.

## The four-letter family

Use $0<A<B<C$. Let $m=2^k\ge8$. A passive shuffle will be implemented by code words over these four letters. First reason about the circuit it realizes. In a shuffle, positions marked with letter $s$ receive the ordered $s$ inputs, one at a time in position order. Outputs are the positions, connected by fixed wires. All shuffles have fixed counts for each input letter.

Three shuffles $W_{AB},W_{AC},W_{BC}$ come first. Each uses $2m$ positions in adjacent pairs $ab$ or $ba$, independently chosen by a binary tape $v_{ab}$. A letter's first $2m$ source rows $D$ lead to these shuffles in pair order, $m$ per incident tape. We construct a circuit whose first return on each tape, before one fixed splice, is

$$
 j\mapsto 2j+v[j],\qquad m+j\mapsto 2j+1-v[j],\qquad 0\le j<m .
$$

The two halves return to the $D$ rows for the smaller and larger letter respectively, in order. This choice of routing is the same in every setting of the selector.

There are $T=2^m/(2m)$ one-cycle tapes, the binary de Bruijn cycles of order $k+1$. To see the count, take length-$k$ states with both append-and-shift edges and regard $(k+1)$-bit strings as edges. At each vertex choose a bijection from the two arrivals to the two departures. These are precisely the displayed bits. A single tour starting with the all-zero edge corresponds to an in-arborescence toward zero by taking the last exit at every other vertex. Conversely, use the tree edge last there, and start with the given edge at zero. Balance makes the walk stop at zero, and unused outgoing edges would propagate along last exits to zero, impossible. The adjacency matrix has $k$th power all ones, so the out-Laplacian has nonzero eigenvalues all 2, with multiplicity $m-1$. Its equal directed tree cofactors sum to $2^{m-1}$ by the matrix-tree theorem and balance. This gives $T$.

Cyclically permute the three outgoing wires of positions numbered zero, one in each $W$. This turns three cycles into one. Below, a named $D$ sink always refers to the desired slot **before** this fixed splice, with the actual originating wire adjusted for it.

### The local selector

For each possible target $s$, write $x,y$ for the letters **absent** from the first and second incident tapes respectively. Its box has $2m$ destinations $D$ and six more rows $H_0,\ldots,H_5$. There are $m$ cross inputs of $x$, $m$ of $y$ and six self inputs, the $H$ rows themselves in order. Route them by stable selection on $L$ in $D,H$ order. Write $b=m-3$. In idle mode use the two strings

$$
 D=x^b\,s\,y^b\,s^5,\qquad H=xyyyxx.
$$

Call the isolated $s$ slot of $D$ by the name $a$ and its final five slots $b_1,\ldots,b_5$. Write $X,Y$ for the respective groups of $b$ variable slots, in physical order. Contract only the self paths through $H$. The cross inputs in $x,y$ order reach

$$
 [X,a,b_4,b_5]\quad [Y,b_1,b_2,b_3].
$$

The two active settings below give the following exact lists. Indices in $X,Y$ start at zero. Set $J$ to the chosen slot.

1. Choose $J=X_j$. Put $s$ there, $x$ at $a,b_4,b_5$ and set $H=syyysx$. The lists are $[X\setminus J,a,b_4,b_5,J]$ and $[Y,b_1,b_2,b_3]$. The long chain is $H_5,H_4,H_0,J$.
2. Choose $J=Y_j$. Put $s$ there, $y$ at $b_1,b_3,b_4,b_5$ and set $H=xsssxx$. The lists are $[X,a,b_2,J]$ and $[Y\setminus J,b_1,b_3,b_4,b_5]$. The long chain is $H_5,H_3,H_1,J$.

These identities follow by sending $H_0,\ldots,H_5$ to the six occurrences of $s$ in order. Every self path ends in $D$. Only the displayed chain of four is a quartet, since other entrances have a different letter and $D$ exits to a code beginning in zero. In mode 1 the following row is the position of $s$ in pair $j$ of the first tape. In mode 2 it is the position of $s$ in pair $j-2$ of the second tape since $Y$ starts at $m-2$. We only need indices $0,\ldots,m-6$ on either tape.

### Cancelling the selector

Route wires **named by their intended $D$ sinks** into two groups in idle list order. Before they reach their cross inputs, let each group undergo a programmable extraction, then apply three optional transpositions. Their final names have to equal the lists just computed. This will restore precisely the original destinations for every setting.

An extraction uses $m$ inputs of $s$ and $m$ relay inputs of $t$, where $t=x$ or $y$ according to the group. Its first $m$ positions feed the $t$ inputs back in order, its last $m$ are exits. To move index $j$ to the end stably, set $z=m-1-j$ and use the two halves

$$
 s\,t^z s^j \quad\vert\quad t^j s^z t .
$$

Input zero passes through relays $0,\ldots,z$. Inputs $1,\ldots,j$ go to relays $z+1,\ldots,m-1$ respectively. The other inputs exit directly. All relays are used and the exit order is exactly $0,\ldots,j-1,j+1,\ldots,m-1,j$, also for $j=0$. Use $j=m-1$ for identity.

In mode 1 simply extract $J$ in the first group. In mode 2 extract $J$ in the second group, then exchange the following pairs of zero-based positions in the concatenated lists, in order,

$$
 (m-2,2m-3),\qquad(m-1,2m-1),\qquad(2m-3,2m-2).
$$

They exchange $b_4$ with $b_2$, $b_5$ with $J$, and finally $b_4$ with $b_3$. Each switch is just a two-position shuffle with inputs $s,y$ and pattern $sy$ or $ys$. Unused switches pass straight through. Thus every change for a query on a tape shared by $p,s$ uses only $s$ and the third letter. The queue of $p$ is unchanged throughout. The number of occurrences of each letter in **each** shuffle and in each $D,H$ box combined stays fixed.

### Realizing the circuit in lexicographic order

Here are details of the four-letter coding, since using an unrestricted connection graph would miss the single-orbit queue problem.

There are three data shuffles, six extractions, and nine switches. Put their positions in that order, with any fixed order after the data shuffles. Each position has one outgoing wire to a designated active input, either of another shuffle (possibly its own feedback) or of a cross list. A visit to a position spells a code word followed by that active letter. The active letter at an input to a shuffle is immediately followed by the code of the position it selects. A cross input or self input is immediately followed by the active letter at the row in $D,H$ it selects.

Sort active inputs of each letter provisionally in two classes.

* First come inputs leading to codes, ordered by shuffle and then rank among its inputs of that letter. They begin with $D$, the inputs leading to the data tapes.
* Then come inputs leading to an active letter, ordered by target box $A,B,C$ and then input rank. One of those three groups is its own $H$.

Split the ordered shuffle positions into spans. A span goes to consecutive inputs of one letter within one ordering class, in increasing order. Use a separate span at each shuffle boundary. At most 60 spans suffice.

* The data wires need three stretches per box, $X,a$ and $Y,b_1,b_2,b_3$ and $b_4,b_5$, plus at most three extra splits to isolate the spliced half-starts.
* Each extraction uses one feedback stretch and one unswitched exit stretch plus at most three individual tail exits.
* All 18 switch outputs could use separate codes.

Number spans from zero in position order. Use the ten-symbol code

$$
 00\,d_1 0\,d_2 0\,d_3 0\,d_4 0,
$$

where the four digits in $A,B,C$ index the span in increasing base-three order. Codes themselves use no other letters. The cyclic circuit contains all active inputs and every shuffle position. It is one cycle by the splice, since the self paths terminate, extraction feedback is exhausted, and all other connections are in series from one tape visit to the next.

To verify the provisional order, compare continuations starting at two active inputs of the same letter. Code continuations come first. Different codes compare by span. Equal codes lead to destinations already ordered in the provisional list. Active continuations compare by target box and, within a box, by the target $D,H$ order. The latter is the provisional order since $D$ precedes $H$. These are stable comparisons. In a tie carry the prescribed comparison forward until the first differing symbol.

For termination, the circuit word is primitive. In an active setting there is a unique cyclic quartet. In idle, the three spliced zero-position wires can each be given a singleton span. A singleton's ten-symbol code then occurs once, since only code starts have prefix $00$. Thus the comparison rule agrees with lexicographic order also in idle. Alternatively the idle completion is used only to simulate prefixes.

The inserted digit rows of a given letter lie between the two active classes since they are followed by zero and then a nonzero letter. Their preceding letter is always zero. All other occurrences of zero after the $00$ starts are internal to codes. Their order is independent of the settings. On comparing proper code suffixes, if one ends first its last zero is followed by an active letter and then either $00$ or a nonzero letter. At that depth a continuing code has zero, a digit and then zero followed by a nonzero letter. Thus the comparison is decided by the digit, the destination letter and its fixed class. Equal suffixes resolve by the fixed order of their destinations. Predecessors within codes are fixed.

Consequently the beginning of $F_0$ comprises exactly the ordered shuffle positions. Their $L$ entries are the input letters of the shuffles. All other variable $L$ entries are exactly those of the $D,H$ boxes, with fixed locations. The data occupy rows $0,\ldots,6m-1$. Use row $6m$, the first nondatum code start, as primary. It lies outside every selected five-row path. There are $18m+18$ positions and $24m+36$ active inputs, hence $n=204m+216$, with histogram independent of tapes and query.

### The adaptive cut

On each triple of one-cycle tapes simulate the reader on the idle setting. Stop just before it would advance past the last data head of a **second distinct** active queue. Let $p$ be the first such queue, $q$ the second and $r$ the remaining one. Until the cut the reader cannot terminate correctly. It still has completions activating different indices for $q$ on the $pq$ tape. They change only $q,r$ beyond their data, and give different count rows. Before any queue finishes, choose any two unseen suffixes in the same way. The zero queue can be read at any time.

Some choice of $p,q$ occurs on at least $T^3/6$ triples. Fix the two tapes other than $pq$ by pigeonhole, leaving at least $T/6$ possibilities for that tape. Fix its last five bits too, losing at most a factor 32. Record the state, the free head positions and any visible head words at the cut. If two possibilities collide, choose a differing bit in the query range. Activate that same query $q$ on both. Nothing observed before the cut changes. All differing data have been exhausted, with even the last visible data head fixed. The suffixes now agree, yet the required count rows differ by one. Thus the recorded states must separate the possibilities. Even crediting $O(\log n)$ bits for free heads, the reader needs

$$
 \log_2(T/192)-O(\log n)=m-O(\log n)
$$

bits. The selector can change parity locally, because the unread extraction and switches correct it globally.

## Checks and scope

Run the following commands in the directory containing the three programs.

    python3 -B three.py
    python3 -B queue_lower.py
    python3 -B four.py

The companion programs are finite checks. The ternary reader passes all 31,158 eligible marked columns through length 11, including 5,610 with extra cyclic candidates removed by the cut. The circuit was tested on 1,582 settings at each of two representations. The first uses 75 explicit letters. The second independently sorts rotations on four letters and checks every data return, the unique count row and cut, constant histogram and unchanged queues. It includes all legal variable slots on the small tested cases through $m=32$ and samples through $m=512$ ($104,664$ rows). The enumeration over tapes at these sizes is sampled. The argument above supplies the asymptotic result.

This is a warning about interpreting a need for a named location as a need for its finite contribution. A decoder allowed to keep the future use of a row attached to an ordered stream may never ask this question. The result also leaves average-case cost, stronger input promises, bounded-error randomization and the optimal sublinear exponent open.
