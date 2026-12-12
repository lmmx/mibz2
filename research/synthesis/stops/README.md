# Insert the destinations of stops before ordering the failures

[Question](STATE.md) · [Constructor](stops.hpp) · [Comparison](trial.cpp)
· [Conditional packet algorithm](https://github.com/lmmx/mibz2/tree/512c983fa5a2c20ee16e297272d7db05b3b4f81a/research/inverse-floor)

12 December. The independent inverse-design inquiry asks for a
cheap way of obtaining consecutive-error statistics in arrival order.
Here is one pass giving those statistics, all the compressed routes,
lengths and mark. It needs no rank deletion, AVL tree or sort. It
can assign the rights to spell directly into the output while returning
from the same pass. The timings for the routing part still exclude
substantial costs and are much too large by themselves.

## Data

Each vertex has an ordered sequence of slots. An arriving packet
occupies one interval, the arrivals filling the sequence. At the same
slots the outgoing labels form a sequence of runs. All occurrences of
a given outgoing packet, a subsequence at just one vertex, travel
in order to its single interval. The packet's label is a common word.
Choose at most one default packet per vertex so that following
defaults is acyclic. An error or stop is an outgoing occurrence other
than the default. These occurrences are the next problem's slots.

For the comparison use exactly the other constructor's temporary
lift from packets to realized consecutive pairs. Thus in each old
arrival interval it predicts one most frequent next packet, with
ties and cycles resolved as in that experiment. In the initial BWT
problem one vertex with all L rows suffices, a packet for each letter
arriving at its F interval, so the next letter in L is being predicted
from F. The orientation spells in LF order. Later levels can throw
away the lift as the original method does.

## Determine the destination, then let the source read it

Give each vertex j an output interval for all its errors in slot
order, dropping empty intervals. Write D(j) for the sum of lengths
from j to its root by defaults. A new step consists of one error
packet e and the consecutive default moves up to the next error at z.
Its length is

    length(e) + D(target(e)) − D(z).

All such steps with e,z fixed have one spelling. We want their common
width, their place among arrivals at z, and the map from occurrences
of e to z in the order of that packet. No other detail of the
intermediate itinerary is needed.

Visit roots in order. At each vertex visit **incoming** packets in
order. At an incoming default go recursively to its source. An
incoming error is a leaf. Use one stack for the whole tree, top
first. It holds a sequence of destinations encoded by runs.

1. On **entry** to j the stack starts with exactly the destination
   sequence for its default slots, in order. Empty at a root.
   Insert j at the positions of its own errors. For each default
   run before the last error move that many stack symbols into a
   temporary list by intervals. For an error run append j with the
   run width, coalescing adjacent errors. Restore the list by its
   other end. The untouched tail stays where it was. A vertex
   without errors does nothing here.
2. On encountering an incoming error e remove its whole width
   from the top, by runs. The removed sequence names all desired
   destinations z for e, **already in the order of the source
   occurrences of e**. Record that stream. Accumulate equal z,
   even at disconnected positions within this leaf, by a
   last-seen array on z. Give each distinct (e,z) one packet.
3. As leaves are visited, the different e for each z occur in
   their **arrival order**. Append to z. To reproduce exactly
   the prior numbering, record also the postorder of vertices,
   prefix-sum the packet counts in this order and scatter each
   new packet once. Replay the original nondefault runs, consuming
   the stored streams with one cursor per e to produce the
   new outgoing runs. Thus the next conditional frequencies can
   be counted by a linear zip of known intervals and known runs.
   Equal packets need never be compared by their text.

On entry to a child the next slots are its parent's incoming
interval for this default. They are precisely the child's default
subsequence, in order. Interleaving errors gives its entire local
list. Recursive calls and terminal removals consume exactly that list.
This proves the invariant by induction. Project the entire leaf order
to any one z. These are exactly the symbols inserted at z. Later
insertions neither create symbols for z nor reorder the remaining
symbols. Hence all positions of a given e destined for z form one
interval **in z**. There is no need to unrank their original positions.
The consecutive errors at a leaf may have many different next
destinations, and one destination may be visited repeatedly there.

For a mark at slot i of j query the stack just after insertion.
Let z be its symbol. Count z in the preceding i symbols plus all z
already issued at leaves. This is the new mark's position at z. Its
shift increases by D(j)−D(z). There is only one such probe a level.
The code carries lengths by the recursion itself.

## Work and a limitation

Let R count input departure runs, E packets, N slots and M errors.
A maximal local error interval introduces one run. At a default
interval before an error at most one old run splits. An incoming
leaf boundary also splits at most one. Thus the entire emitted stream
has at most R+E pieces. The stack space, output and marked probe
are linear in R+E. Zipping output streams with departures is linear
too, since each zip finishes at least one run or stream piece.
The time is O(R+E+J) for J old chunks moved during insertion.
J ≤ N−M because each such move accounts for at least one default
slot at that vertex. No mass term for traversing error occurrences.

**J can be quadratic in R.** [Executable ladder](ladder.cpp),
[results](ladder.csv). Take vertices v₀,…,vₕ of widths 2+j.
The only departure of v₀ is an error to vₕ. At j>0 take a default
prefix of width 1+j to vⱼ₋₁ followed by one error to vₕ. Choose
incoming order at the bottom to be the last singleton, then the
root packet, then the other singletons by increasing j. It is a
one-slot rotation of all h+2 errors and hence one orbit. In F
order number the vertices vₕ,v₀,…,vₕ₋₁. The most frequent rule
cuts the minimum tie at the root as required for h≥2. This is the
initial lift of one column over h+1 letters and 2h L runs. On entry
to vⱼ the default prefix moves j chunks. J=h(h+1)/2. Up through
h=255 the checker also tests the actual byte column and its one
orbit. Larger h uses a growing alphabet. This is a failure of this
insertion schedule. A practical cap can rerun the old AVL constructor
to bound the worst case by O((R+E) log(N+1)), with a real fallback
charge. The test here never caps.

## A second consequence for spelling

For each leaf e retain the packet q=(e,z) reaching the shallowest
stop z, i.e. the longest extension by defaults. Break ties by one
fixed packet order. On **return** at j take the best of the winners
of the incoming intervals by the same ordering. If j has a default
then that winner must continue through it, since all stops beyond
j are shallower. It therefore supplies the entire longest request
starting with j's default. Forward just the winner to the parent.
Use topological depth as the primary comparison if empty words occur.

Each old packet now has one owner in the new layer. Each new word
owns a prefix of its steps, possibly empty. At its first loss the
rest is one slice of the winner's word, with the source offset given
by the same depth difference. It cannot win again because a better
competitor continues at least as far. Ties persist. All copy
dependencies point to better packets, giving a schedule independent
of actual addresses. With the orientation reversed use suffixes for
the private portions. This strengthens the link to [giving a request
its own destination](../destinations/README.md). The geometry itself
can issue the owner offsets and deferred copies before the choice
of a physical address for any of these words. The experiment below
checks routing. Testing the owner interpretation is the next step.

## Evidence and price

[All cases](run.csv) · [Summary](totals.txt) · [Tiny](trial.log).
For every level compare every field of every packet, run, vertex,
choice, mark and shift to the independent deletion algorithm. Also
verify all new transfers in the dense relation and spell the marked
answer including periodic cases. All binary columns through 10 and
ternary through 7, all marks, four starting depths, up to four
rounds, give 304,085 checked rounds. On all 431 pinned blocks five
starting depths give 6,219 rounds with 593,091,560 checked slots.
The export of raw laps and all dense links are for checks only.

Up to four conditional rounds, one copy. The three last columns
are illustrative **sums of build milliseconds** on the local Xeon
VM, timing the same lifted input within each iteration. Lift charged
separately. Stops runs first. No attempt to isolate allocation state
or code layout. The new method includes choice, insertion, scatter,
mark and stitching. The comparison includes choice, AVL, sort and
stitch. Tree reads count recursive search-node visits in the old
counter, different units from chunks. Both exclude acquiring the
initial graph, discarding the lift, expanding words, checking,
destruction, RLE1, CRC and delivery.

| Start order | Moved chunks | Leaf pieces | Old tree reads | Lift | Stops | Old |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 6,916,285 | 16,570,264 | 405,334,125 | 1,298 | 3,148 | 10,127 |
| 8 | 1,835,565 | 3,556,002 | 59,811,970 | 271 | 608 | 1,723 |
| 32 | 1,043,245 | 2,047,075 | 30,140,008 | 176 | 361 | 950 |

A real reduction in work for the same mathematical result, still
far too dear. No i9 timing. Run `bash replay.sh DIR DATA` from here
with a fresh absolute DIR and the [pinned fixtures](../diagonal/replay.sh)
at DATA. Requires the linked commit and g++ 14.2.
