# Two weighted stacks for inverse BWT

The main change is to replace a single predicted continuation with a pair of **partial functions in opposite directions**. Each contact is assigned to just one function, by which interval ends first. The two routing problems are independent until the predicted paths meet. They reduce to weighted parenthesis matching. Only changes from backward to forward give states for the next level. The path words use ordinary concatenation.

Here is a sequential construction for any marked run exchange on n positions with r intervals, given both orders and ordinary letter labels. Open one slot at the mark. Write $\lambda_i$ for the lengths in rank gaps of the open connections after this cut, as in [the earlier spectrum result](../connection-halving/README.md). Write $b$ for the number of bits per letter, $w=\Theta(\log n)$ for RAM word size, $1\le b\le w$. The constructor takes

$$
O\left(r+\sum_i\lceil\log_2\lambda_i\rceil\right)
$$

time and words. The inverse can be read in the same bound plus $O(nb/w)$ time, including preparation of the graph paths for packed reading. There are no supplied orbit samples. The first term is at most $O(r(1+\log(n/r)))$. The same method resolves an open system of directed wires with external terminal intervals, including Open with a prescribed retained section. The internal work can be charged only to gaps with a bad endpoint. A parallel construction with the same expected work and polylogarithmic span follows as well.

The description is a *path grammar*. At one level many rules share two functions on a finite set of states. Each state carries a label naming an earlier rule. A rule reads a finite path on one function and then a finite path on the other in reverse state order, specified by starts and durations. These descriptions are not counts of binary grammar productions. In particular a path can use many complete turns around a cycle.

For a BWT, a run in the last column is an interval in the source order X. Stable sorting gives its image in target order Y. The translation carrying it there is $f=\mathrm{LF}$. The run letter is the label on this step. The word spelled by following f at the marked primary rank and stopping on its first return is the inverse lap **in reverse**. Reverse it and repeat or truncate as necessary. This covers periodic columns. Stable letter bucketing supplies the second order in linear work for a fixed alphabet.

The construction below grew from ordered queues and the gap charge. See also the independent [chord intervention](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-0706-independent-chords.md), which appeared during this work. The methods share the observation that the overlap graph of two interval partitions is a forest. There is a comparison below.

## Directed ordered wirings

Use the following networks, including open systems. A wire is a block of w slots, with a word common to all of them. A vertex identifies corresponding slots of its ordered lists of incoming and outgoing wires of equal total width. Following a strand from external input to external output spells the words of the wires it meets, including both external wires. We seek the maximal intervals of each input giving identical wire itineraries, the matching output intervals, and a description of all words. The number of external slots need never appear in the geometric construction.

Call the contact from an incoming wire to an outgoing one F if the incoming wire ends no later than the outgoing wire, and B otherwise. This is a one-pass test when overlaying the lists. Regard each wire as a state. An F contact points downstream. A B contact points upstream. The contacts with the given direction can be followed as a partial function on states. In either case, a contact assigned to a wire is a **suffix**. Write $f_i,b_i$ for its forward and backward widths, respectively, using zero if absent. Input wires have no B successor, output wires have no F successor.

On an internal wire i consider the two changes of direction. In strand order BF is an origin, FB a meeting. Thus the origins on i occupy a suffix of width $s_i=\min(f_i,b_i)$ and the meetings a prefix of width $m_i=w_i-\max(f_i,b_i)$. Regard the direction before an external input as F and after an external output as B. This gives the same formula for meetings there, and $s_i=0$. Start F legs at the internal origins and all external inputs. Start B legs at the internal origins and all external outputs. They meet pairwise, one F and one B, at the meetings. A leg of zero steps is allowed. In an open strand, a starting external input and a final external output count as sources in the two respective directions. A strand entirely without changes of direction is necessarily an internal cycle invisible at the external ports.

### Two independent parenthesis words

Fix F. The incoming children of a state i are the wires whose F contacts point to it, in contact order. They fill a prefix of i of length $w_i-b_i$ for internal i. Append the $s_i$ new origins. The combined length is $m_i+f_i$. The calculation is also valid on the external wires by starting the full width from an external input and using zero new origins at an external output. The first $m_i$ arrivals meet here. Forward the rest. This selects exactly the F legs. For B use the same recurrence with orientations reversed.

In a component with a sink, root the ordered tree there. To visit i, push its new origins as a single chunk on a stack with first rank on top. Visit its children from right to left. Pop $m_i$ slots from the stack, reporting the starting wire and offset, ending wire and offset and number of F steps on each resulting interval. The difference of depths suffices for the step count. Every child leaves exactly its own assigned width, in order. It never touches anything below its own material. The calculation is weighted parenthesis matching on the Euler tour of an ordered forest, opens before children and closes after them. In total there is one push per nonempty source and each close interval removes whole chunks and at most a prefix of one more chunk. Linear work.

### Feedback is one division

For a directed cycle choose a narrowest selected contact on it, width N. Cut it just after its source, and solve the tree rooted at that source. Replace the missing child by N unknown ordered arrivals. Treat the N final survivors of the tree as returning to those unknown arrivals.

Measure a slot's distance from the right end of its wire, starting at zero. Along a selected contact a distance d advances to $d+\delta$, where $\delta$ is the distance between the two right ends at that overlap. All increments are nonnegative. B increments are strictly positive. Following a contact of width w is possible exactly at distances less than w. Let the sum of increments round the cycle be L. A slot survives a full turn from the cut precisely when $d+L<N$. Necessity is the final contact. Sufficiency holds at every prior contact by the choice of narrowest and the nonnegative increments.

Write $q=\min(N,L)$. In increasing rank order the final tape has the last $N-q$ unknowns followed by q known arrivals. The removed unknowns have ordinals $z\in[0,q)$. When $q=0$ the feedback slots form inaccessible internal cycles. Otherwise set

$$
k=\left\lfloor\frac{N-1-z}{q}\right\rfloor,\qquad
p=z+kq.
$$

The source in the final tape is p, with k additional complete turns. These are valid known slots, an interval rotation of the rightmost q. Divide at $N\bmod q$ if needed. Two monotone scans of the postponed deaths against these known arrivals suffice. There is one wrap crossing the cut in addition to k complete laps. Potentials measured along the selected edges, with a single wrap at that cut, give exact hop counts and weighted lengths. This is the only place requiring division in the geometric solution.

### Composition and recursion

Zip the two lists at each meeting, in increasing ordinal. An overlap pairs the F source to the B source. The new wire has exactly this width. Identify each nonempty internal origin interval as a new vertex. Accept any external-to-external connection immediately as an answer. Every other connection is an internal or external wire in the next system, according to whether each end is an internal origin or external. The orders at a new vertex are the two source orders on its suffix.

The word of a new wire runs along the F path from its source through the meeting wire inclusive, then back along the B path omitting the meeting wire and excluding a final internal origin. Include external outputs. A wire at an internal origin is therefore spelled at the start of the next transfer, never twice. A transfer from one internal origin contains a positive number of internal letters if their labels are nonempty. It contains one source even if a leg has zero length. The two paths can have arbitrary lengths. They can be recorded by their start state and number of steps in the two functions. The B spelling visits the states of its function in reverse order with each state spelling in the usual order.

The tree pops are in increasing order within a birth. Death slots postponed for a cycle can be filled in place. They come from the remaining suffix of each known birth, split by at most one rotation. Thus lists sorted by both endpoints can be recovered in linear time by remembering each segment in birth order before zipping the meetings. The zip splits each recorded segment into an ordered sublist. No sorting of ranks or tracing of individual slots is required.

These give maximal equal-itinerary intervals. A new split occurs exactly at a change of source, a change of leg itinerary, or a change of destination. Every path between a given source and meeting is unique up to full laps. Feedback splits only at actual changes of lap count or a port boundary. Conversely identical old wire itineraries have identical directions at every contact by construction. Hence every split is necessary for the itinerary statement. Grouping by equality of word alone could be coarser.

## Pricing the recursion by gaps

The useful gaps are now **inside wires**. A gap between adjacent slots of one wire carries a directed arrow to a gap in a following wire exactly when both slots enter that same wire. This is a partial bijection with paths and cycles. A path start at an external input, or a path end at an external output, is good at that end. Any other end is bad. Bad starts and ends correspond exactly to the two types of one-sided boundary of the two lists of a vertex. Count a path with one or two bad ends as bad.

Along each path put landmarks at its good endpoints and its common origins, the gaps between two adjacent slots of one origin interval. A common origin necessarily has an incoming and an outgoing gap arrow because the entire origin lies within both predicted contacts. Conversely at an interior gap flanked by B then F arrows both slots are origins. The analogous statement holds for cycles. The common origins along a path are therefore nonadjacent and avoid both endpoints.

An interior gap of a new wire corresponds **exactly** to a segment between successive landmarks. In fact the two slots must follow a common wire itinerary throughout, which gives the old gap path segment. Conversely between successive landmarks all interior contacts agree on the two flanks, so a change of direction resulting in an origin takes place on both or neither. A good endpoint is external on both flanks. The two transfers stay in one wire. A segment joining two external endpoints is reported and removed. Adjacent such segments are linked by gap arrows precisely at their shared origin. Consequently the new paths are obtained independently on old paths. Cycles give only cycles or disappear. Good paths stay good or disappear. A bad path can yield at most one path with the same bad ends or disappear.

A bad path with $\ell$ gap vertices has at most $\lfloor(\ell-1)/2\rfloor$ common origins and at most one good endpoint. Its successor has at most $\lfloor(\ell-1)/2\rfloor$ vertices. No computation of these paths is needed.

Let T be the number of bad ends. Every new vertex requires a positive backward contact. This contact was assigned by a **strict** inequality, so it charges a distinct one-sided list boundary, hence one bad end. The number of new vertices is at most T. Consider any gap of a new vertex. This is a common origin on an old path or cycle. If the gap separates two new outgoing wires there is no following landmark on that component, so charge its bad terminal end. Similarly a gap separating two new incoming wires charges a bad initial end. Each bad end is charged at most once in this count, at the last or first such origin. A coincident cut charges both bad ends, correctly including disappearing paths. Therefore the sum of the two list lengths over all new vertices is at most $3T$. In particular there is no long tail of exact matches that requires an extra bypass pass.

For an initial system with a wires in all, the number of vertices is at most a. The number of bad ends is at most $2a$. The total construction and unexpanded description size are bounded by

$$
O\left(a+\sum_{\text{bad paths }i}\log(1+\ell_i)\right).
$$

The proof prices each round after the first against the previous T. The external slot count is absent. Entirely invisible internal cycles can disappear at any stage. An initial BWT is a single vertex, its internal wires the runs, with the marked row cut to one external input carrying its L letter and one external output of empty word. The single matched result is its whole marked inverse lap in reverse. Nonempty wire gap paths here are exactly the rank gap paths with their vertices replaced by their arrows, so the charge agrees with the connection spectrum after the cut. Placing many exterior terminals gives the Open problem as well. Every retained slot is opened. Group neighboring input slots of the same letter and neighboring output slots, and retain the external wiring for delivery.

## Packed evaluation in two directions

Consider layered descriptions in which a rule is a path of labels on one partial function followed by the labels of a path on another partial function taken in **reverse state order**. A label is a single letter or an earlier nonempty rule. Each path specifies a starting state, count and length in letters. The second path may be empty. Split out null endpoint labels from the requested paths. Positive lengths come from tree potentials measured in the recursion and per-lap corrections.

In a word RAM holding $h=\lfloor w/b\rfloor$ letters per word, the following works in linear preparation in the description, with $O(1+L/h)$ extra work per requested length L spelling. This gives an additive $O(nb/w)$ cost for the marked BWT inverse. We use ordinary integer operations, shifts, multiplication, quotient, population count and highest set bit. The latter two can also use tables of small subwords within the combined output budget. The reading bound is sequential.

For each label cache its normal first h letters or all if shorter. For a forward state, record the first h letters of the stream along its function, and mark the ends of whole labels therein using h bits. For a backward state use the high end of a packed word instead. Whole labels encountered during this walk are prepended to the writing interval at its right end. Keep their spelling in normal order. If the first label is too long, no complete bytes need be recorded at that state for this backward table. The same bit convention records whole lengths. Prepending a label to either record takes one shift-and-merge on each field.

The tables are obtained in linear time, roots before children. For a cycle initialize one state with the needed first h letters or their high-end equivalent, then go once round in reverse. On short cycles use a repetition mask and multiplication, with at most one partial cycle. On long cycles scan at most once for the initial prefix. On both tables keep the jump to the state following all labels whose ends are marked. The number of labels is the popcount. During a depth-first traversal in the reverse tree, use the active stack by depth to retrieve that ancestor directly. If the jump reaches the cycle use a modular index.

**The missing prefix.** A rule needs the *left* end of the backward spelling as well. Attach each such request to its starting state on the backward function. During a depth-first traversal from a sink or cycle to its incoming trees, maintain a packed stack with each label truncated to its first h letters. Pushing takes at most two word writes, and popping restores an index. Keep the starting offsets of every stack frame. For d labels wholly in the current tree path, read from the offset d frames back, truncate by the requested length. If a truncated label was crossed it alone accounts for h letters so the answer is correct. When a request reaches a cycle, the excess d gives the starting index on the cycle in reversed order, and the given total length minus the tree's true weighted depth gives the cycle part's length. Precompute all normal prefixes around that reversed cycle as above. Append any needed tree part from the beginning of the stack. Thus all these prefixes take linear work. Combining one with the forward part gives the new rule's own normal prefix.

**Reading.** If the total length is at most h write the prefix. Otherwise handle the two parts in their own directions. For a remaining part of length greater than h, take the longest packed jump of whole labels. If there is none, recurse on the next long label. When at most h remain, write them directly from the same table. In each part two consecutive ordinary jumps cover more than h letters, so the cost is linear in output words plus a constant per expansion of a long rule.

To bound those expansions, call a long rule unary if it has a long child with fewer than h letters outside that child. The only possible part with such a child is itself long, with the other part short. The first jump in that part goes exactly to the candidate whenever one exists. Compare the two lengths. For a unary rule, store a skip to the child and the intervening short prefix and suffix. The short prefix is always available. For a child on the backward path, the short suffix has just been obtained by the jump. For a child on the forward path, read the father's short tail of the forward part from the next state and append the backward part prefix. If the child has a skip containing less than h total side material, absorb it, keeping prefixes in outer-to-inner order and suffixes in inner-to-outer order. No skip contains $2h$ or more letters of side material.

Use every available skip during reading. In the unrolled tree of long calls, leaves are disjoint intervals of length greater than h. Branches are bounded by leaves. A one-child node supplying at least h outside letters can be charged to those disjoint letters. Any remaining one-child node must land on one of the previous kinds. Otherwise its skip would have absorbed the next short skip. Each such target has just one parent occurrence. This proves the desired bound. Cyclic repetition at the marked row and reversal of the final packed word stream can be done in output-word time, with short tables for reversal or an oppositely directed writing convention.

The fixed-byte reference uses bounded loops of at most eight in cycle setup and short jumps. It uses an explicit reversed output copy, performs full dense audits separately, and allocates more temporary memory than needed.

## Parallel construction

The sequential proof also permits expected linear work in the same charge and polylogarithmic depth to construct the description on a randomized shared-memory machine with concurrent reads. The random bits choose schedules only. Take work over active tasks, a binary fork and join, and an ordinary parallel prefix primitive with linear work and logarithmic span. For definiteness a conservative bound is logarithm to the fourth in total slot count for span with high probability. This statement concerns construction. The reference is sequential. Neither a parallel wall time nor parallel packed reading is inferred.

Here are details so that a weighted stack hides no sequential assumption.

1. Two sorted lists of endpoints can be overlaid in linear work and polylogarithmic span without a search per endpoint. In total length m, sample every $\lceil\log_2(2m)\rceil$-th entry on both sides. Binary search each sampled item individually in the other full list, resolving ties stably. This gives its final position. Consecutive samples in merged order delimit short submerges of at most two sample spacings. Fill them independently. Prefix sums give coordinates, and compact counts by flags. This handles all the local input overlays. The same method works for any remaining meeting zips in array form.
2. Ranking and reducing lists and cycles has a short Las Vegas implementation. On active nodes toss independent coins. Remove a tail whose successor is a head, bypassing it and saving the splice and the relevant partial sums. Exempt last nodes of paths and singleton cycles. A constant fraction of the remaining work disappears in expectation, since every unprotected node with a distinct successor has probability one quarter of removal. Compact survivors between rounds. Undo the splices to propagate ranks, totals or a component representative. Isolated terminal nodes are removed once their component finishes. This takes expected linear work and logarithmically many rounds with high probability by geometric expectation and Markov's inequality. The prefix compactions cost at most a further logarithmic factor in depth.
3. To locate the cycles of one selected function, regard its graph as undirected with two directed half-edges per edge, with the given child orders and the parent end inserted at one position. The permutation taking the opposite half-edge then the next half-edge around its vertex has one cycle on a nontrivial tree and two on a connected graph with one cycle. Remove leaves to see this, since each inserts a detour into one contour. The remaining bare cycle has two sides, including for a loop or a double edge. An edge is in the graph cycle exactly when its two half-edges have different contour representatives. The selected function has at most one cycle per weak component, and that cycle is directed. Reduce the cycle lists to choose a minimum-width cut, breaking ties by index. All child orders are supplied by the sorted contacts. Tree Euler tours after the cut are list ranking again, including the insertion of a fresh leaf for each unknown input. Prefixes on these tours give ordinary and weighted depths.
4. The tours determine linear sequences of weighted opening and closing symbols in full. In a cut cycle give the missing child an opening chunk of width N and add a special close of width N at the root to collect the surviving tape. The sequences are balanced. A completed matching needs the pairs of chunks and their offset ranges, not the separate parentheses. Let m denote the number of symbols in a sequence. Use blocks of $L=\lceil\log_2(2m)\rceil$ symbols. Match locally in each block by a stack. Its unmatched remainder is a list of closes followed by a list of opens. Store the two lists, with the next end to use first, as binary concatenation trees storing subtree lengths and leaf counts. Join neighbouring blocks in a balanced binary reduction. The only crossing matches at each join are between the unmatched opens of the left and the unmatched closes of the right. Split off equal weights, exhausting at least one list. Splitting costs one root-to-leaf descent and path reconstruction, including the possibility of cutting one weighted leaf. Concatenate the remaining lists in order. Heights are $O(L+\log m)$ since a split need not increase height and each level needs at most one added root per list. There are $O(m/L)$ joins. Their overhead sums to $O(m)$.
5. Flatten each consumed pair of subtrees into ordered chunks with prefix weights by their subtree counts and totals. Merge the two sequences as in step 1. Every consumed leaf is lost permanently, except for at most one fragment per split. Retain no unary nodes in the binary trees. Thus the streams flattened and zipped over all joins have linear total size. All this takes polylogarithmic span per level. To recover orders by original symbols, keep links at each split between the two consecutive portions of that symbol. Each matched fragment is replaced by its ordered list from the merge. The links can equivalently be a binary tree per original chunk expanded at each split, with final leaves from the merges. The total size is linear, depth polylogarithmic. No comparison sort of the whole relation is necessary.
6. At a cycle the special open and close give, in order, the unresolved deaths and the surviving arrivals. A cut produces at most one rotation. Merge the intervals in the two portions separately and link their pieces by original offsets. This gives both leg orders. The same linear merging at the meetings yields all new wires, including their two orders. State potentials including the possible complete-lap counts give every rule length. The rest is compaction and prefix sums.

The number of geometric levels is at most logarithmic, since total mass of common origins is at most half the present vertex mass by the disjoint two contacts per origin. The work claim follows by summation over the deterministic spectrum charge. A union bound gives high probability for all the list contractions by using a logarithmic tail allowance in the original problem size. The construction does not execute a serial phase order of Rauzy moves and the depth is independent of the length of any such order.

## Independent checks

The standalone program uses C++20 with assertions enabled and trusted bzip2-size integer bounds. It assumes positive words on input and internal wires. An external output word can be empty. It includes both the scalar and packed readers, a dense iteration of individual incidences, and a separate census of the full wire gap graph before and after each round. It is a mathematical reference.

The small tests generate weighted lists from permutations through order 7, variable vertex cuts, transposes, extra splits, external port cuts and random systems. They also include a 900,000-slot feedback case. The tests verify all output pairings, literal labels and the maximality of the reported itineraries. The dense census compares the multiset of predicted surviving lengths and endpoint types to the complete next graph for each round, including cycles, and checks the cumulative charge. The grammar test constructs arbitrary path descriptions including chains 300 levels deep with unary skips in both directions.

The modular and standalone checks passed ASan and UBSan. A total of 94,119 wiring checks, 10,159,518 slots, 688,766 reports and 175,570 rounds. The oracle visits 11,041,657 wire gaps, 2,339,434 gap components including 92,092 cycles and 864,866 bad paths. 899,998 lap corrections at the longest feedback example. Packed checks use lane counts 1, 3, 8 on each wiring. On the additional 320 synthetic rule books at lane counts 1, 2, 3, 4, 7, 8, there are 77,922 checks covering 118,291,536 letters, 60,613 combined skips and 56,246 backward unary cases.

**Wikidata**. The original file driver reads trusted entropy observations and builds MTF runs and the two external address lists. It verifies pre-RLE1 bytes against dense inversion and decoded bytes against bzip2. Six scalar settings including a Y page split and four packed settings reproduced all 431 blocks. The standalone driver reproduced all five unpaged settings below with the packed reader. One copy of the 233 large blocks, 209,697,662 inverse bytes. Single-row opening and width thresholds designate the external section. Do not count any repeated-copy reuse.

| threshold | starting wires | all wire states | contacts | legs | transfer rules | external reports | max rounds |
|--:|--:|--:|--:|--:|--:|--:|--:|
|0|15,141,851|23,345,563|28,831,756|11,059,664|8,203,944|233|6|
|1|8,423,351|13,948,602|14,318,431|13,534,812|6,037,687|3,738,105|6|
|4|3,974,528|6,061,012|6,017,674|5,650,766|2,497,173|1,645,940|6|
|8|2,941,840|4,341,952|4,251,793|4,073,364|1,694,888|1,239,982|6|
|16|1,817,569|2,673,634|2,610,449|2,615,105|1,053,651|827,858|5|

An unchanged label can pass through a transfer without a rule. The single-row system gets one full word per block. The threshold 16 system resolves the maximal intervals of Open, with 12,072,613 letters of spelling before sharing or page splits. This still takes 26,567,581 individual wire steps to evaluate in the reference. The packed reader at eight lanes takes 37,329,526 write units, 48,446,331 inner iterations and 11,351,284 rule calls for the single-row system. At threshold 16 these become 56,443,778, 39,958,942 and 35,175,438 respectively. These quantities include different parts of one computation. They cannot be translated directly to cycles. The scalar setup, graph arrays, many function lookups, packing preparation, terminal wiring and final input and output work are real costs. There is no hardware speed claim.

### Relationship to the other inquiry

I developed the construction before checking the independent synthesis intervention on chords at 07:08. Both calculations use a bipartite overlap forest and opposite directed pseudoforests. The other route eliminates a forest through an arbitrary leaf order, handles one loop, and uses consecutive projections to force spectrum halving. This route assigns right-end contacts on the original coincidence, follows both predictions **at once**, and recurses only at their origins. Its matching is two weighted parenthesis streams and one pointwise merge, with a division at a cut cycle. The words are paths of positive labels. This does not push all words to fixed surviving edges before the pairing, as sought in the chord question. It identifies a weaker useful interface. The two infinite continuation functions exist before the pairing and a merge needs only durations and pointers. The lengths to take from them remain unknown.

## Reproduction

The complete standalone sources here require a little-endian host and C++20. The proof implementation is intended for trusted valid observations within bzip2 block bounds. Keep assertions enabled.

~~~sh
d=$(mktemp -d)
for src in verify rules; do
  g++ -std=c++20 -O1 -g -no-pie -fsanitize=address,undefined \
      -fno-sanitize-recover=all "$src.cpp" -o "$d/$src"
  "$d/$src"
done
~~~

Use the same entropy observation as in [connection halving](../connection-halving/README.md). Its SHA-256 for the **compressed** file named WIKI is 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915. From this directory

~~~sh
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$(git rev-parse --show-toplevel)"}
EOF
cargo run --release --manifest-path "$d/Cargo.toml" -- "$WIKI" >"$d/e"
g++ -std=c++20 -O3 decode.cpp -o "$d/decode"
for k in 0 1 4 8 16; do
  "$d/decode" "$k" <"$d/e" >"$d/plain" 2>"$d/$k.csv"
  bzip2 -dc "$WIKI" | cmp - "$d/plain"
done
python3 - "$d" <<'PY'
import csv,sys
for k in [0,1,4,8,16]:
    rows=[r for r in csv.DictReader(open(f"{sys.argv[1]}/{k}.csv")) if int(r["n"])>500000]
    print(k,len(rows),{j:(max if j=="levels" else sum)(int(r[j]) for r in rows) for j in rows[0]})
PY
~~~

The driver splits off the primary from any run longer than k. All runs of original width at most k are ports. External outputs are grouped across adjacent retained slots, inputs across adjacent image slots of the same letter. Labels on external inputs at the mark are included in the spelled word. The driver uses a direct compact rank representation of the external wiring. Dense inversion is used only for the pre-RLE1 comparison. The label expansion is checked by a separate final byte comparison. No scanner, malformed-input handling, CRC, pool or delivery performance conclusion is intended.
