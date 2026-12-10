# Packed-word endpoint schedules and a phase-aware register window

**10 December 2026. Source and experiment audit at 265fda0fa1b6011afbb741360404b22ff3601e32.**

The useful next kernel is a **phase-aware register window**. The per-step packed schedule removes intermediate link states. A coherent tail window can retain some of the final states across steps. During a strict phase, representing the moved suffix virtually gives the stronger result:

\[
\boxed{k+O(1)\text{ packed-link loads and }O(1)\text{ packed-link stores for }k\text{ cuts}.}
\]

No preliminary phase scan or loser-ID array is needed. The ordinary width comparison discovers the phase as it executes. But the pending suffix is essential: a cache containing only the tails and their predecessors does not, by itself, give one newly exposed link load per cut.

I checked the schedules against an independent list-edit oracle. The [committed checker](../2026-12-08-routing-and-spelling/endpoint_packed_words/check.py) covers 126,871 single steps, 158,323 suffix splices and 48,659 steps through a bounded coherent window. These are link-geometry checks, not a Rust implementation or a timing experiment.

## 1. What the measurement establishes

Your patch supplies useful evidence: a local geometry rewrite substantially reduces the generated constructor's instructions and data-reference events in the recorded build. It preserves the join's position and operands, while replacing the proper-tie geometry. At this pin it remains an experimental patch; production endpoint.rs still contains the original helper sequence. [Patch](https://github.com/lmmx/mibz2/blob/265fda0fa/docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/direct_tie_replacement.patch) · [Recorded results](https://github.com/lmmx/mibz2/blob/265fda0fa/docs/journal/2026-12-08-routing-and-spelling/endpoint_tie_replace/results.txt)

I would soften only the causal claim. The 16.6 reads and 4.8 writes are whole-constructor differences divided by the number of ties. They do not identify which removed accesses were packed links, spills, or other state. The branch organization also changed, so unchanged strict source bodies need not have identical generated code. The retained directory has no annotated assembly establishing that the compiler could not forward a particular half-word.

Callgrind's data-reference events are also not a literal inventory of architectural load/store instructions; its cache simulator inherits conventions that count some memory-modify instructions as a read. The practical conclusion survives: make the final packed values explicit and inspect what the pinned compiler emits. [Callgrind event definitions](https://valgrind.org/docs/manual/cl-manual.html#cl-manual.options) · [Simulation conventions](https://valgrind.org/docs/manual/cg-manual.html#cg-manual.sim-details)

Everything below counts **32-bit node-link words**. Widths, word handles, rule records, stack spills and cache-line traffic are separate.

## 2. The exact packed schedule for one materialized step

Define

\[
L_s(v)=\langle P_s(v),N_s(v)\rangle
      =P_s(v)+(N_s(v)\ll16).
\]

Node 0 is the sentinel: its low half is the tail and its high half is the head. Source order is side 0; image order is side 1.

All right-hand values below are from the pre-step state. First combine assignments that address the same packed word, then write each final word once. Do not execute these formulas as a series of independent half-word read-modify-writes.

For a fixed representation with the final lists materialized, the write count is exact: every counted live word changes, and one store per changed word suffices. Read counts depend on which halves are already known. The tables assume both complete sentinel words have been obtained during tail discovery. Further cached values, known heads and reciprocal links can reduce reads.

### 2.1 Strict A: a > b

Here x wins and image-tail y moves immediately after x. Put

\[
q=P_1(y),\qquad r=N_1(x).
\]

If q = x, the move is a list identity. **Write no link words.** Width and spelling updates still occur. In particular, do not apply the generic formula with the old r = y: the scalar pop temporarily changes that successor to zero before reinserting y.

Otherwise the final five assignments are:

\[
\begin{aligned}
L_1(0)' &= \langle q,N_1(0)\rangle,\\
L_1(q)' &= \langle P_1(q),0\rangle,\\
L_1(y)' &= \langle x,r\rangle,\\
L_1(x)' &= \langle P_1(x),y\rangle,\\
L_1(r)' &= \langle y,N_1(r)\rangle.
\end{aligned}
\]

The only destination alias is q = r, meaning exactly one node separates the winner from the tail. Merge its two changes into

\[
L_1(q)'=\langle y,0\rangle.
\]

Thus the exact packed write count is

\[
W_A=
\begin{cases}
0,&q=x,\\
4,&q=r,\\
5,&\text{otherwise}.
\end{cases}
\]

The generic additional read set is

\[
\{L_1(y),L_1(x),L_1(q),L_1(r)\}.
\]

The first two identify the splice boundaries and supply x's preserved predecessor. The latter two supply the preserved outer halves. If q = r, neither outer-half load is needed: that word is fully known. If q and r are consecutive, reading one determines the other's preserved half by reciprocity.

For this local schedule, with sentinel words already available:

| Nodes strictly between winner and tail | Additional packed reads | Final packed writes |
|---:|---:|---:|
| 0 | 1 | 0 |
| 1 | 2 | 4 |
| 2 | 3 | 5 |
| At least 3 | 4 | 5 |

The read column is not a hardware lower bound; it states what this local information model needs.

### 2.2 Strict B: a < b

Use precisely the same schedule on side 0, with winner y and moving tail x. In other words, exchange the roles of x and y and the active side.

The shipped helpers make six half-link setter calls for either strict direction. In the ordinary separated case, two of those update the two halves of the moved node, so they become one complete assignment. In the adjacent case, all six setters describe a temporary change followed by restoration. [Current helpers](https://github.com/lmmx/mibz2/blob/265fda0fa/src/open/endpoint.rs#L275-L297) · [Packed layout](https://github.com/lmmx/mibz2/blob/265fda0fa/src/open/endpoint.rs#L34-L54)

### 2.3 Proper nonadjacent tie

Let x != y and a = b. Define

\[
p=P_0(x),\quad u=P_0(y),\quad v=N_0(y),\quad q=P_1(y).
\]

For p != y, the source assignments are

\[
\begin{aligned}
L_0(0)' &= \langle p,N_0(0)\rangle,\\
L_0(p)' &= \langle P_0(p),0\rangle,\\
L_0(x)' &= \langle u,v\rangle,\\
L_0(u)' &= \langle P_0(u),x\rangle,\\
L_0(v)' &= \langle x,N_0(v)\rangle.
\end{aligned}
\]

The image pop contributes

\[
L_1(0)'=\langle q,N_1(0)\rangle,\qquad
L_1(q)'=\langle P_1(q),0\rangle.
\]

There are two source-side aliases:

- If u = 0, y was the source head. The sentinel's final value is \(\langle p,x\rangle\).
- If v = p, one node separates y from x. That node's final value is \(\langle x,0\rangle\).

Both can occur together. Hence

\[
\boxed{W_{\rm tie}=7-[u=0]-[v=p].}
\]

The bracket is one when its condition holds. This is seven, six or five packed writes. Equal node IDs on opposite sides do not merge writes: they address different words.

A fully separated read set, in addition to the cached sentinels, is

\[
\{L_0(x),L_0(y),L_0(p),L_0(u),L_0(v),L_1(y),L_1(q)\}.
\]

That is seven additional reads in the generic case. Alias merging, known heads and reciprocal links can reduce it. In particular, a word whose two halves are determined by the update does not need an old-value read merely because it will be written.

There is **no write to y's link words**: y is retired. There is one survivor-handle update at x, but no width update. The old helper sequence's write to y and its temporary x.prev = y are not final-state obligations.

### 2.4 Adjacent tie: read y's source word first

Adjacency can be tested as v = x, using the packed word L0(y). This is equivalent to p = y, but it avoids reading L0(x) merely to discover the adjacency.

The source suffix u,y,x becomes u,x:

\[
L_0(u)'=\langle P_0(u),x\rangle,\qquad
L_0(x)'=\langle u,0\rangle.
\]

Add the two image-pop assignments. That is **four packed writes**. If u = 0, the source sentinel becomes \(\langle x,x\rangle\).

The ordinary read set is

\[
\{L_0(y),L_0(u),L_1(y),L_1(q)\},
\]

omitting any already-known word. Thus at most four additional reads are needed after the sentinel loads. Tiny lists permit further inference, but they do not justify complicating the main loop without a measured reason.

Your arm 0 still calls separate setters for x's two halves in the nonadjacent case. Whole-word assignment removes that remaining intermediate state.

### 2.5 Common-tail removal

For x = y = t, independently pop each side:

\[
p_s=P_s(t),\qquad
L_s(p_s)'=\langle P_s(p_s),0\rangle,\qquad
L_s(0)'=\langle p_s,N_s(0)\rangle.
\]

With at least two live nodes there are four changed packed words. With a sole live node, each side's two sentinel-half updates merge into one zero word: two stores in total.

A straightforward local schedule reads the tail and predecessor word on each side, at most four additional words. Known heads reduce this; a sole node identified from the cached sentinels requires no further link read.

### 2.6 The materialized-step ledger

| Class | Shipped half-link setters | Arm 0 half-link setters | Final packed-word stores |
|---|---:|---:|---:|
| Strict, separated | 6 | 6 | 5, or 4 for the one-node gap |
| Strict, adjacent | 6 | 6 | 0 |
| Proper tie, nonadjacent | 10 | 8 | 7, 6 or 5 |
| Proper tie, adjacent | 10 | 4 | 4 |
| Common tail | 4 | 4 | 4, or 2 for the sole node |

These counts answer which writes are forced **when the lists are materialized after each step**. They are not predicted Dr/Dw deltas. Once we permit a virtual overlay across steps, a word can be changed and restored without ever being written to memory.

## 3. A concrete six-word window

The bounded cache can be specified exactly. At each step boundary retain

\[
\begin{aligned}
C_0&=\{L_0(0),L_0(x),L_0(P_0(x))\},\\
C_1&=\{L_1(0),L_1(y),L_1(P_1(y))\}.
\end{aligned}
\]

Deduplicate aliases, including the sentinel. These are at most six persistent link words. This is a cache of side-words, not of complete nodes: retaining L0(x) does not retain L1(x), x's width, or x's spelling handle.

### 3.1 Invariant

The logical lists are the backing arena overlaid by the authoritative cached values.

1. Every resident key has one value, even if several role names refer to it.
2. Cached values are current. Only the backing copies of dirty resident keys may be stale.
3. All link reads consult that authority; preserving one half never reads a stale backing copy.
4. Compose a step's final assignments, coalescing address aliases before writeback.
5. Before evicting a dirty live word, write its current packed value once.
6. A retired node's dirty link values can be discarded. Endpoint does not reuse retired nodes in this design.
7. Refill the next tails' predecessor slots before establishing the next boundary invariant.

A “dirty” bit means touched, not necessarily different from the original memory value. Avoiding a write after restoration needs either an original-value comparison or a structural proof of restoration. The counts below do not assume that extra optimization.

### 3.2 Exact upper bounds, including refill

Here is one concrete schedule for this window. Required temporary values are read once during the step; live dirty values outside the next six-word window are committed once.

| Step class | New packed-link loads, including next-window refill | Live dirty words written back during the step |
|---|---:|---:|
| Strict A or B, nonadjacent | At most 3 | At most 3 |
| Strict A or B, adjacent | 0 | 0 |
| Proper tie, nonadjacent | At most 5 | At most 3 |
| Proper tie, adjacent | At most 2 | 0 |
| Common-tail removal | At most 2 | 0 |

Initial fill costs at most six packed loads. A forced flush costs at most six packed stores. The table excludes those boundary costs, widths, handles and rules.

For a separated A step, the three possible misses are:

- x's side-1 word, which is not x's cached side-0 word;
- the old successor of x on side 1;
- the predecessor of the newly exposed image tail, needed to refill the window.

The three potential writebacks are the moved loser's side-1 word, x's side-1 word, and the old successor's side-1 word. The sentinel and new tail remain cached.

For a generic tie, the additional values are y's source word, its two source neighbors, and two newly exposed predecessor words. The three potential writebacks are x's new source word and those two source-neighbor words. The new tails and sentinels remain resident; y is discarded.

An adjacent tie is better: y's source word is already cached as x's predecessor. The changed live words are all in the next window. It needs only the possible refills of the new source predecessor and new image predecessor.

These are upper bounds for a specified schedule, not claims of globally minimum reads. Aliases and reciprocal-link inference reduce some cases. The generic 3/3 and 5/3 bounds are attained in the finite model.

### 3.3 Why the stronger proposed bound does not follow

The transition theorem identifies the next tails from x,y,p,q. It does not identify every word whose preserved half the current splice needs.

An A step also touches the winner's image successor. A tie touches y's source neighbors. They can lie away from both tail windows. Knowing a next-tail ID is therefore weaker than having the next step's entire update frontier resident.

The six-word window is still useful. It removes repeated sentinel loads and stores, preserves new-tail state and makes alias coherence explicit. But “one new predecessor per list” is not the general per-step memory budget.

### 3.4 Commit points

Flush dirty live cached words, and any cached winner remainder or handle, before:

- returning from eliminate for arena growth;
- returning because remaining reaches zero;
- assign_bottom reads side 1 and reuses its link storage;
- entering an existing slow path, audit or consumer that reads the arena without consulting the overlay.

No flush is inherently required merely because A transfers to tie or B. The next specialized entry can inherit the coherent cache.

The existing join and power routines need no logical link flush: their operands are supplied handles and their rule region is separate from node links. Their register demand still matters. [Growth and final handoff](https://github.com/lmmx/mibz2/blob/265fda0fa/src/open/endpoint.rs#L743-L774)

“Six persistent words” is a semantic bound, not a promise that the compiler will keep the complete loop in registers. A step can temporarily need another five link values, as well as IDs, widths, arena pointers, rule cursors and remaining work. The Python checker uses a dictionary to express the proof; it does not recommend a dictionary or associative-cache loop in production.

## 4. The strict phase is where one exposed link load becomes achievable

For the active list, write its initial order as

\[
P,\ w,\ M,\ B,
\]

where w is the winner, B is the suffix of distinct losers already consumed, and M is the still-unconsumed middle. The virtual order is

\[
P,\ w,\ B,\ M.
\]

Let f and l be the first and last nodes of B in list order, p the last node of M, and r its first node. Equivalently, p was f's predecessor and r was the winner's original successor.

### 4.1 Packed price of the range splice

For nonempty M, the final assignments are

\[
\begin{aligned}
L(0)'&=\langle p,N(0)\rangle,\\
L(p)'&=\langle P(p),0\rangle,\\
L(f)'&=\langle w,N(f)\rangle,\\
L(l)'&=\langle P(l),r\rangle,\\
L(w)'&=\langle P(w),f\rangle,\\
L(r)'&=\langle l,N(r)\rangle.
\end{aligned}
\]

There are six distinct destinations in the generic case. The only destination aliases are f = l, for one loser, and p = r, for a one-node middle. Therefore

\[
\boxed{W_{\rm phase}=6-[k=1]-[p=r].}
\]

For a full turn, M is empty and the list returns to its initial order: zero link stores.

This corrects a tempting miscount: the generic k > 1 splice is **six packed words**, not five. Five belongs to the single-loser case or the one-node middle.

The changed fields at f and l are the outer boundary fields. Their other halves are internal links of B and remain unchanged. Save them when their words are read during the backwards traversal.

### 4.2 Discover the phase while executing it

A strict loop can maintain the winner, its remaining width, the first consumed loser, and the current suffix boundary. Leave the original successor implicit in the winner's unchanged active-side word, and load it only if a nonempty-middle splice must be committed. This lazy boundary read is what gives a full turn exactly k traversal loads, rather than k + 1. At each cut:

1. Read the exposed loser's original packed predecessor word.
2. Read its width and spelling handle.
3. Perform the same join and survivor-handle assignment as the scalar loop.
4. Subtract its width from the register-held winner remainder and remaining-row count.
5. Advance to its predecessor in the original suffix.
6. Compare against the next loser's width to continue, tie, or reverse.

Do not update the link arena during this traversal. Instead maintain the constant-size description of the virtual order above.

The width comparison is the phase detector. There is no second traversal to certify the batch, and no array of k loser IDs. Words and rule births remain in scalar order.

For a separated k-loser suffix, backwards traversal plus boundary materialization needs at most

\[
\boxed{k+3\ \text{packed-link loads}}
\]

with the sentinel already available: k loser words, the winner's active-side word, and at most two outside-neighbor words. Aliases or existing cached values reduce the constant. The complete-turn case needs the k traversal loads and no link stores.

The winner width is committed once, not once per loser. The irreducible per-loser work here is a width read, a word-handle read, the join, and a handle assignment if retained. Rule loads and allocations are not removed by this geometry schedule.

| Work over a strict k-cut block | Quantity |
|---|---:|
| Packed-link loads | At most k + 3 |
| Packed-link stores | At most 6 |
| Winner-width stores | 1 |
| Loser-width reads | One per newly encountered loser, plus the exit candidate |
| Loser-handle updates | Up to k |
| Join/rule work | Same scalar sequence |

### 4.3 The virtual-state contract

During the phase, the backing active list keeps its initial links. The range descriptor defines its logical current links. The winner's logical width is the register remainder. Already processed loser handles in memory contain their current words.

Consequently:

- The next loser is obtained from the original predecessor chain, not the stale sentinel tail.
- No ordinary arena reader may inspect a phase boundary without applying the virtual mapping or first committing it.
- The unmodified side remains materialized.
- An arena-growth or remaining-row return commits the range and remainder.
- Before a tie or direction reversal, commit, or hand the fully resolved boundary values to a destination entry that explicitly understands them.

Require the consumed width sum to remain strictly below the initial winner width and not exceed remaining. If it exhausts remaining, commit and return before choosing another step.

At the full-turn seam the next loser is the first consumed loser again, with its updated word. Restore the phase descriptor to an empty moved suffix and continue from that identity if the width comparison permits. Do not follow the original predecessor into the winner, and do not apply the nonempty-middle formula to an empty middle.

### 4.4 What this says about “window versus splice”

A basic tail cache still writes or processes interior splice changes. A phase-aware window can suppress them because it knows the internal links of the moved suffix will be preserved. The descriptor and the deferred splice are the same mechanism viewed during execution and at commit.

Thus a phase-aware window needs no separate batch-discovery pass. But it should not be credited to caching alone. The gain comes from composing the permutation before materializing its boundary.

A larger generic cache could also retain temporarily changed words until they are restored. It would still execute the intermediate updates and need a restoration test. The range descriptor proves in advance which internal links never need a store.

## 5. Verification and the engineering choice

The checker uses source order 1,...,d and every permutation of image order for d <= 8. Relabeling covers every pair of list orders. It checks:

- 126,871 elementary schedules against independent list edits;
- that each materialized schedule writes exactly the changed live packed words, once each;
- all listed alias write-count formulas;
- 158,323 strict suffix batches against their scalar sequence;
- 1,000 seeded weighted traces, 48,659 steps, through the coherent six-word window, including refills, dirty eviction, retirement and final flush.

The observed maximum link-load/writeback pairs are A = 3/3, B = 3/3, proper tie = 5/3, and common-tail removal = 2/0. The checks do not execute Rust joins, validate malformed-input behavior or replace B5, Miri and the arrow audit. [Checker](../2026-12-08-routing-and-spelling/endpoint_packed_words/check.py) · [Results](../2026-12-08-routing-and-spelling/endpoint_packed_words/results.json)

The prior register-caching failure remains relevant: caching word handles and widths in a different u64 AoS loop increased spills and code size. It is evidence for keeping live ranges small, not a proof that this packed-link schedule loses. [Prior code-generation audit and failed variant](https://github.com/lmmx/mibz2/blob/265fda0fa/docs/notebook/2026-11-28-post-1328-a6b-dict-dissection.md#L54-L84)

I would order arm 1 as follows:

1. **Explicit final packed assignments on top of arm 0.** Keep joins and rule IDs unchanged. Fuse x's two link halves, omit dead-node and restored-adjacency writes, and handle the two nonadjacent-tie aliases coherently.
2. **A strict-loop range window.** Keep the winner remainder and suffix boundaries, execute the original joins, and commit links at phase boundaries. This is the route to k + O(1) link reads and O(1) link stores.
3. **Carry a small named frontier across transfers only where it saves generated work.** The six-word model specifies a sound contract and exact accounting. It is not a requirement to keep every possible neighbor resident or to build a general cache.

This keeps the experiment aligned with the improvement already observed: remove intermediate memory states, preserve words and rules, and count any spill or bookkeeping introduced to do so. The phase window supports the stronger bound you want; tails and predecessors alone support the weaker but still useful 3/3 and 5/3 bounds above.

