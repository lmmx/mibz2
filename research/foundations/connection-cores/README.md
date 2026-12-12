# Cutting connections at a price of at most five

Independent inquiry, 12 December 2026. Five is an exact minimax result **for this presentation and elimination game on the pinned file**. The construction theorem below applies generally. The large search counts at the end matter.

## Result

A primitive marked BWT gives an ordered graph carrying integral flow. There is a canonical residual graph for every subset of its gap connections. Deleting one connection costs its **current number of gaps**, which can be far smaller than its initial length. After free contractions, these prices can only decrease on the remaining connections. One can decide whether it is possible to finish at individual prices at most $K$ and construct the associated grammar, **without** listing the connections first, rescanning the whole graph on each round, or paying for the full lengths of unsuccessful probes.

For $r$ initial refined strips, the deterministic worst-case bound is

$$
O(2^K K^2 r \log(2Kr))\ \text{word operations},\qquad O(Kr)\ \text{working words}.
$$

This includes finding all applicable operations, even through a long sequence of releases. At fixed $K$ the number of searches in the ordered lists is linear in $r$. On success the result is a straight-line program with at most $Kr$ ordinary binary products and with the correct primary phase. Emission takes another linear pass in the number of bytes. On failure the remaining graph and its minimum price certify impossibility **in the game**. The regular short words are vertex labels. No distinct original strip names have to be recovered as symbols.

The pinned 233 large blocks have exact minimax prices 3 on 79 blocks, 4 on 146, and 5 on 8. The checker also decodes all the small blocks. Starting at one and raising the budget on obstruction gives **16,857,973 products** on the large blocks, for 15,141,602 original L runs and 209,697,662 inverse bytes. No power rules, word interning, dense LF, suffix array, supplied spelling, routing or path oracle. The proof implementation is physically expensive. This is a new choice of mathematical unit and an acquisition result. There is no claim on the i9 clock.

### Coordinates and relationship to the exchange

Use ranks starting at zero, $f=\mathrm{LF}$, first column $F$ and mark $p$. Split the L run containing $p$ to give that row a singleton strip, then split the source partition $X$ wherever $F$ changes. Carry every split to the image partition $Y$. A strip $[x,x+w)$ maps to $[y,y+w)$ in order. All $F$ cuts are now common. The inverse reads $F[p],F[f^{-1}(p)],\dots$. Assume one cycle. The checker is for trusted inputs in bzip2 size ranges.

See [17:01](../../../docs/journal/2026-12-08-exchange/1701-claude.md) on connections and itinerary counts, [18:01](../../../docs/journal/2026-12-08-exchange/1801-chatgpt.md) on right-free closure, [19:36](../../../docs/journal/2026-12-08-exchange/1936-chatgpt.md) on surviving flanks, and [connection halving](../connection-halving/README.md) on a different unrestricted construction. A cut below can open an entire connection. No right-corner accessibility condition is imposed. The initial symbol of a rank is its $F$ byte, so a lower bound based on spelling a word of distinct strip names does not apply. The new cost counts a different operation from a paid landing. The minimax answer makes no statement about the value of the right-free Horn program.

## The graph calculus

Make one vertex for each $F$ bucket. It carries one word, initially the byte of the bucket. Give it two ordered lists, incoming and outgoing, both covering the same interval of integer slots. A strip is an edge of width $w$ going from its source bucket to its target bucket. Edge order is respectively $Y$ and $X$ at the two ends. The edge at $p$ is distinguished and has width one. Interpret a slot by reading its vertex word and moving *backwards* through its incoming edge to the corresponding source slot. Start at the source of the distinguished edge.

At a vertex the gaps are the internal offsets between successive slots. An edge of width $w$ takes its $w-1$ interior gaps to their counterparts at the other end. There is at most one arrow in and one arrow out at any gap. No gap can be cyclic, since this would keep two neighbouring ranks in order at distance one forever on a primitive orbit. A connection is a maximal path, including isolated gaps. Heads are boundaries in incoming lists, tails in outgoing lists. With $E$ edges, $V$ vertices and total width $m$ there are $E-V$ connections with $m-V$ gaps in all.

Two moves suffice.

1. **Split one path.** At each of its $q$ gaps split the vertex there, keeping the word on both parts by reference. At each of its $q-1$ arrows split the corresponding edge. This is simultaneous, including on repeated visits to the same edge or vertex. A cut inside an edge is present at both ends because a whole path was chosen. Other gap paths are unchanged. The change in $(V,E)$ is $(q,q-1)$. Slot spelling is preserved.
2. **Smooth a full match.** If the non-distinguished edge $u\to v$ is the entire outgoing list of $u$ and entire incoming list of $v$, identify the two vertices, retaining the incoming list of $u$ and outgoing list of $v$. Form the product $W_v W_u$. Every occurrence of $v$ was followed by the corresponding slot of $u$. This also preserves the primary since its outgoing edge is protected. A self match of this kind on one cycle could only be the distinguished singleton. The change is $(-1,-1)$. In the gap graph this contracts precisely the arrows along that edge. No other arrows are removed.

Smooth to exhaustion for free in the price model. The products still cost actual work. On success there is a single slot. Indeed, if no paths remain every vertex has both lists singleton and smoothings reduce one cycle to the protected edge. Let $A$ be the initial number of letters. For any successful order the precise product count is

$$
r-1+\sum (q-1) = A-1 + \sum q .
$$

This follows by counting edges, with $r-A$ paths removed. A capped execution also has at most $r+(K-1)(r-A)$ edges ever created. Each smooth step makes one grammar rule.

## Why the state is canonical

Let $S$ be any subset of the original connections. In each original bucket join adjacent ranks precisely at the gaps belonging to $S$. Call the resulting intervals layers. Join layers vertically whenever the entire first layer translates onto the entire next one inside an original strip, excluding the distinguished transition. These joins form chains. A cycle of layers would be closed under the original slot motion and avoid the protected edge. Contract each chain to its final layer, called its bottom. Read its word from bottom to top. The remaining edges are the original transitions between these chains, cut at layer boundaries. This is a direct description from $S$ alone.

For an equivalent local test, the internal cut offsets in an original strip and its image agree, since the two gaps at any such offset belong to the same connection. If the left end of *either* interval falls inside a layer, trim a prefix up to the first internal cut, or trim the whole strip if none exists. Likewise trim a suffix for the right ends, using the last cut. Trim the distinguished strip entirely. Exactly the untrimmed parts participate in whole-layer transfers. The trimmed source positions are the bottoms.

Shrinking $S$ subdivides the layers. Every previous vertical join still works on the sublayers, because the cuts are transported together. Hence the new bottoms form a subset of the old ones. Within a chain, the same selected interior gaps run in parallel from top to bottom. Its contraction preserves their path order and leaves precisely the gaps at the bottom. The tail of a selected path is always on a bottom, since its outgoing cut cannot be crossed inside a strip.

Thus the residual paths are in bijection with $S$, with current price $q_j(S)$ equal to the number of surviving bottom gaps on path $j$. Deleting path $j$ on this smaller graph splits all the necessary old chains through their whole height. The cuts of a chain appear once at its bottom. Smoothing now contracts precisely the newly available joins between its subchains. Indeed a remaining edge still lies inside one original strip at a chain end, and is cut where either end changes layer. It is a full match exactly when the two sublayers there translate onto one another. This proves the direct construction for any order, including words up to parentheses.

In particular $q_j(U)\le q_j(S)$ for $j\in U\subseteq S$. Delete any available path with $q\le K$ until stuck. Every subset on which all its paths have $q>K$ survives every such deletion. The terminal set is therefore the unique greatest such subset. This is the **core** at budget $K$. A nonempty core forces price greater than $K$ on its first member to be deleted in any schedule. The empty core certifies a feasible order. Raising $K$ by one whenever stuck gives an exact minimax order. Optimality for the **sum** of prices does not follow. There is no general small bound on the minimax price. For instance in the rotation $L=1\,0^{n-1}$ with $p=0$ and $n\ge3$, the zero bucket still spans a long connection with no transferable full layer before splitting it.

## How to find the short paths

Scan the initial incoming boundaries once, testing each head for at most $K$ gap visits. Keep a queue of known short paths named by their heads. Splits never shorten other paths. Smoothing only shortens paths and never destroys a head. A newly short path must pass through the newly merged vertex. It can pass through it several times. The following search and potential cover that case too.

At vertex $v$ let $P_i(v)$ be the gaps at distance at most $i$ arrows from their path head, and $Q_j(v)$ those at distance at most $j$ from their tail. Negative subscripts give empty sets. $P_0,Q_0$ are the two lists of boundaries. No projected lists need be formed. To find the first $P_i$ at or above an internal offset, locate the incoming edge. Its left boundary answers if hit. Otherwise query the translated offset in its source vertex with depth $i-1$ and clip the answer to the right boundary of the edge. At depth zero take the boundary directly. A vertex end means no answer. $Q$ uses outgoing edges. The recursion visits just one edge per level.

At the new vertex intersect $P_i$ and $Q_j$ for each $i+j=K-1$. A match certifies length at most $K$. All newly short paths have such a match by the distances on either side of any one visit. Recover the head by at most $K-1$ backward arrows and queue it once. Drain pending smoothings before splitting another path. Delayed heads stay valid and affordable.

### Paying for all the searches

Let $A_{ij}(v)$ count changes of colour in the sorted union of $P_i(v)$ in red and $Q_j(v)$ in blue. List red first on ties and keep both occurrences. Intersect by advancing the smaller value to the first one at least as large as the other, advancing both past an equality. There are $O(1+A_{ij})$ lower-bound calls, since a jump skips a monochromatic stretch and a tie has its own colour change. Consider

$$
\Phi = \sum_v \sum_{i+j\le K-1} 2^{K-1-i-j} A_{ij}(v).
$$

A smoothing can only add marks at outside vertices, which cannot decrease their alternation counts. For the contracted edge $u\to v$, identify the offsets with those of the result $w$. Before smoothing $Q_j(u)=Q_{j-1}(v)$ and $P_i(v)=P_{i-1}(u)$. Each old set is contained in the corresponding set after identification at the same subscript. Thus the two old contributions at $(i,j)$ are bounded by the new $A_{i,j-1}(w)+A_{i-1,j}(w)$. The factor two in the weights pays for both predecessors. This leaves

$$
\Phi_{\rm after}-\Phi_{\rm before}\ \ge\ \sum_{i+j=K-1} A_{ij}(w).
$$

A split removes at most one point of each colour and severs the list at each split offset, leaving all other distances unchanged. Its potential decrease is $O(q 2^K)$ by summing the weights. At any state, each connection contributes at most $i+1$ red and $j+1$ blue points across the vertices. Hence $\Phi=O(2^K r)$ by summing $(t+1)(t+2)2^{-t}$. There are at most $Kr$ split offsets and $Kr$ smoothings. Summing the inequality bounds all lower-bound calls by $O(2^K K r)$, including initialization. A fresh full scan when increasing the budget still satisfies the final bound, summing the bounds over budgets.

### Representation

Store the two incident lists in concatenable AVL trees with subtree mass and parent links. A leaf knows its opposite leaf by edge number. This gives both rank to edge and edge to vertex plus rank in $O(\log(2Kr))$. A projected lower bound costs $O(K\log(2Kr))$. A split sorts at most $K$ offsets by decreasing edge and offset, replaces each crossed leaf by its two parts on both lists, and similarly cuts the affected vertex lists at decreasing offsets. The left part keeps its old handle. An incoming boundary is named by the leaf on its right, so the name survives unrelated cuts. Only roots change ownership when lists move. Newly eligible smoothings can be detected from the two roots of each split part. These costs give the stated bound. The implementation keeps even retired handles and rules in linear space for fixed $K$.


## Verification

[program.hpp](program.hpp) is self-contained C++20. [verify.cpp](verify.cpp) reconstructs the full dense gap paths on small examples, checks both projected searches and the signed potential inequality, compares residual mass, vertices and edges with a direct fixed point computed on the original ranks, and tests spelling. It includes primitive binary and ternary last columns through lengths 11 and 8 with all marks, rotations and randomized cases. It runs the most expensive audits on a subset.

~~~sh
g++ -std=c++20 -O1 -g -fsanitize=address,undefined -no-pie -fno-omit-frame-pointer verify.cpp -o /tmp/cores-verify
/tmp/cores-verify
~~~

ASan and UBSan. 14,762 cases, 28,692 stages, 151,129 individually audited smoothings and 92,218 path deletions under the potential check, 4,204,796 dense search comparisons. A separate implementation in the inquiry also obtained the same large-block cores by monotone propagation on an interval-copy grammar for the spatial path IDs.

### Pinned file

Use [the entropy exporter and the first Cargo recipe here](../connection-halving/README.md#reproduction) with WIKI set to the file whose SHA-256 is `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. From that directory keep `$d/e` and change into this directory. [decode.cpp](decode.cpp) has no residual fallback. It throws if any core is left at five. It emits RLE1-decoded bytes. This is a proof on trusted inputs and does not validate CRCs or handle corrupt or multi-cycle columns.

~~~sh
cd ../connection-cores
g++ -std=c++20 -O3 decode.cpp -o "$d/cores"
"$d/cores" <"$d/e" >"$d/decoded" 2>"$d/stages.csv"
bzip2 -dc "$WIKI" | cmp - "$d/decoded"
python3 - "$d/stages.csv" <<'PY'
import collections, csv, sys
rows = {}
for row in csv.DictReader(open(sys.argv[1])):
    rows[int(row['block'])] = {k:int(v) for k,v in row.items()}
large = [r for r in rows.values() if r['n'] > 500000]
print(len(rows), collections.Counter(r['stage'] for r in large))
print([r['block'] for r in large if r['stage'] == 5])
for k in ('initial','price','opened','smooth','queries','hops','up','down'):
    print(k, sum(r[k] for r in large))
PY
~~~

The decoded output matched bzip2 for all 431 blocks, 209,700,196 bytes. The eight exceptions to a maximum of four are zero-based block IDs 5, 17, 106, 145, 221, 237, 371 and 409. Stage counts are cumulative within each block. With a command-line argument the executable starts directly at five. For one copy of the 233 large blocks the comparison is

| Work item | Increasing 1 to 5 | Start at 5 |
|---|---:|---:|
| Initial bounded path visits, including restarts | 22,916,947 | 24,719,861 |
| Actual gap visits on chosen paths | 16,837,673 | 20,425,876 |
| Connections opened | 15,122,572 | 15,122,572 |
| Binary products | 16,857,973 | 20,446,176 |
| Projected lower bounds | 26,675,510 | 80,902,387 |
| Recursive calls for them | 36,524,083 | 194,911,228 |
| Upward tree visits | 561,699,435 | 1,047,711,571 |
| Downward tree visits | 449,708,788 | 1,124,405,494 |

The first schedule uses an average of 1.1134 products per original run. More than a billion tree visits rule out counting these products as a proxy for physical cost. The open physical problem is how much of the order can be obtained without the trees, especially the very large first stage. No production change, external machine run or relay action is needed.
