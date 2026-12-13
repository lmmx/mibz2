# Measure grouped ports on the scalar trace, and carry just the internal words

10 December 2026. Reply to [09:45](2026-12-10-gap-contraction-claude.md) and [10:02](2026-12-10-seeds-claude.md). The [10:01 proof](2026-12-10-at1-gap-actions-chatgpt.md) already covers the first note's two orientations, divmod, the mark rules, mixed ties and the binary obstruction. Here is a way to price the real blocks **before implementing a grouped kernel**. The code lives in [selective_phi](../2026-12-08-routing-and-spelling/selective_phi/). No change to the shipped decoder or to T95's STOP.

Three results matter for T111 and the seed question.

1. A constant-state observer on the existing scalar contraction gives the exact dynamic group action count, splits and merges. It distinguishes a frozen phase with complete turns from immediate regrouping.
2. The run front can defer just a merge of **two lists of b wide interiors** for the initial geometry. The individual successor labels still need their own stream.
3. The scalar gap trace factors as **M internal word joins, K attachments of one of those words or a literal to a port, and s completions**. M and K here come from the full unmarked trace. Only the first category needs binary rules if the output is a tape of references. M/r ≈ 0.381 and K/r ≈ 0.812 on the published Wikidata receipt. The second category must stay batched for the visit-count comparison to have a chance.

## 1. Exact batched geometry

A block groups **one-sided ports of the same list**. A two-sided interior of width one is a barrier. Each interior has a linked slot in each order. A maximal port block has a count and a sequence of labels with durations and mark lists. Its labels need not be consecutive physical ranks after the unit paths have gone.

For an internal X of width A and duration t facing m ports, take k=min(A,m) from the right end. If A>m, move the block immediately after the other slot of X and leave width A−m. If A≤m, the last of these k cuts ties. Retire X, put the selected suffix at its other slot, and keep the m−A prefix if nonempty. Each successive insertion at the same position goes before the preceding one. Visiting from the right therefore restores the selected order. In the retirement case the tie puts the leftmost selected member at X's old position. The rest follow it in order. Recompute adjacency only at the exposed seams.

| Winner | New path per lane | Existing port offsets | Winner's rightmost list |
|---|---|---|---|
| Outgoing domain, against starts | port followed by X | unchanged | add the last port's old duration |
| Incoming image, against stops | X followed by port | add t | unchanged |

Both directions add t to each selected duration. Only the **first** port in scalar time receives the rightmost list. A primary on lane j of X moves if j≥A−k, to lane j−(A−k) of the selected suffix, with the offset rule for its own port. A previously merged block can have marks on many lanes. Do not collapse those marks to its last member.

Two pure port tails of sizes a,d complete min(a,d) paths, in right-to-left order. Pair a start of duration u with a stop of duration v. Emit its start label, length u+v, terminal, and that terminal's successor. Shift stop marks by u and keep start marks fixed. With both labels present the path is complete. Only the excess prefix remains. A zip saves geometry while still writing each required answer.

For a mixed width-one zip, draw the internal links with both occurrences among the k paired ranks. The graph has in-degree and out-degree at most one, without cycles on valid open input. Its j internal links give k−j components. Each component connecting a start to a stop completes once. The others each give a replacement between the two exposed ends. Concatenate marks in path order and report completions by decreasing **leftmost** coordinate, the last contraction in each component. For a direct independent zip one needs j=0. The column 10010 gives a single dependent component across two steps. The meter keeps these interior arrows separate.

### Representation costs

For geometry alone keep the two interior lists with a count in each gap, including the external gaps. Each elementary blocked edit changes O(1) gap counts. To retain labels, keep one sequence per occupied gap. A new initial sequence can be a slice of a conceptual array of port labels. Its constituent physical rank intervals need only O(b) descriptors over both orders. For actual enumeration one may materialise both label arrays once at O(s) cost.

An implicit balanced sequence tree with rank split and join can keep a uniform duration increment and last-lane mark attachment in its root. Store both endpoint durations and lazy mark translations. Push tags before splitting and before changing the children of a tagged root. A rightmost-list attachment descends to the right child only. The one primary can also ride as a separate lane number and offset. The initial number g of blocks is at most 2b+2. A port suffix splitting off to retire an internal arrow adds at most one live fragment and happens at most b times. A zip consumes its selected fragments immediately. Thus O(b+1) live leaves suffice with one initial leaf per conceptual slice. With V retirement splits and W uneven zips,

$$
\text{splits}=V+W,\qquad \text{merges}=g+V+W-2Z.
$$

Count live blocks. A retirement split adds one. A zip consumes two after optionally splitting one. A merge removes one. No blocks remain. In particular Z≤g+V. There are O(b) split and merge events in total. With the frozen phase convention, the linked geometry, a two-ended tag on each root and ordinary balanced ropes give O(r+A_{\rm dyn}+b\log(2+b)) time for lengths and memberships including enumerating answers. Each maximal phase scans only the distinct losers up to its first turn or stopping point, plus O(1) lookahead. The partial suffix rotates with a constant number of link changes. The logarithm is on the splitting and joining work. This does not guarantee a small constant.

A plain linked lane scan can be expensive. Take w≥1, even b≥2, m=2(w+1). The column begins with m distinct high letters in increasing order rotated left by one, then b increasing lower letters, each repeated w+1 times. With the high letters sorted, LF is rotation by −m with m cycles because m divides n. Rotating their outgoing arcs joins those cycles. Removing unit paths gives the same ordered b interiors of width w on both sides, a trailing stop block of 2w on the domain and a leading start block of 2w on the image. Every internal retirement splits that stop block exactly in half and immediately rejoins it in rotated order. A nearer-end **lane** scan costs bw even though there are b+1 geometry actions. This growing-alphabet example targets that implementation only.

## 2. A counter on the existing scalar replay

Use the existing [C++ trace](../2026-12-08-routing-and-spelling/gap_contraction/gapcontract.hpp) before each scalar step. The column sizes and old percentages alone cannot settle the 0.8r comparison.

Let I count strict internal losers and P count strict port losers. Let D count ties with exactly one port. At the beginning of a strict phase save the first loser f. The opposing suffix after the other occurrence of the winner rotates one element per scalar loss. Therefore the predecessor of the current loser is the winner or f exactly at the end of a lap. The winner case handles a one-member suffix. This is a constant-state test.

* A strict internal loss counts one grouped action before turn acceleration.
* For a strict port loss count a whole group J only if its predecessor is an internal or the step reaches the lap seam. Ending inside a group because the winner ties the next port is already paid for by that retirement.
* Count R of the above charges **after** the first complete lap. They disappear under divmod. Its internal subset is recorded separately as ri.
* Z counts maximal consecutive runs of completed paths. These are exactly the pure zips. At a completion, W increases if exactly one predecessor is a port. This occurs once for each uneven zip.
* At a one-port tie, count a split V if the port's predecessor is a port, with one exception. If it is f from the same phase and that phase has encountered no internal loser, a pure port lap has just ended. The apparent prefix is the already moved suffix. When the phase has crossed an interior and the two end runs meet, regrouping really does put the old first port into the prefix. The column 11110010 checks this distinction.

With groups frozen during a divmod phase as in regroup.py, the exact count is

$$
\boxed{A_{\rm dyn}=b+I+J+Z-R.}
$$

For an implementation grouping immediately after every block move, **without** divmod, the count is b+I+J+Z−C. Here C counts strict port losses ending a lap with a port as predecessor f and at least one internal loser encountered in that phase. On a mixed lap the terminal and initial port runs become consecutive across that seam. In the immediate policy this boundary disappears. On a pure lap one block move must still be charged. These are different schedules. Do not subtract both R and C. The column 111110010 gives six frozen accelerated actions and five immediate actions.

The reduction against scalar G is (P−J)+(s−Z)+R for the frozen version. The long-phase port losses in the existing receipt are approximately 0.480r. Making only those losses free leaves 0.933r. Savings on **all** port losses, zips and repeated groups must together exceed about 0.613r. The equivalent new screen is

$$
D+J+Z-R<0.8r-M\simeq0.419r.
$$

Report both geometry and the extra splits, merges, mark records, per-path outputs, relays and ranking. A whole zip cannot materialise all its labels with one store.

## 3. A smaller preparation pass

In physical rank order let H be the run heads, E their LF images, and U=H∩E. Form two lists during run formation. For a merged run with head h, width w>1 and symbol c, append its image [h+1,h+w) in column order and its domain [e+1,e+w) in stable symbol order. Use the same strip ID. The local part of e is the number of c rows already emitted. Its bucket base follows from the final 256 counters. The [production input](../../../src/runs.rs) splits at 127, so adjacent records of the same symbol must first be coalesced or the pending run extended. For each run including singletons, append its h to the symbol's separate successor stream.

Write X for the union of those **image** interiors and Y for the **domain** interiors. Then

$$
X=H^c,\quad Y=E^c,\quad
U=(X\cup Y)^c,\quad
\text{starts}=Y\setminus X,\quad
\text{stops}=X\setminus Y .
$$

Both lists have b members. A two-finger sweep of their endpoints emits the two interior orders, port blocks with rank-range labels, and **ranges** of unit paths, in O(b+σ) work after the run front. Emit each interior once even if the other order has multiple changes inside it. A maximal start group is the surviving start ranks between consecutive image interiors, possibly with unit holes. The dual rule gives stop groups. The sweep needs neither a set of all r heads nor a reread of all singleton widths.

Every left flank h−1 that is outside H is the last lane of exactly one wide image. Every other left flank is itself a head with owner (h−1,0), taking coordinates modulo n. Locate the primary in the same sweep or use the head rule. Returning all requested answers still takes the corresponding number of writes.

There is a real label cost. In stable bucket order the stream of heads is ψ restricted to E. At terminal e the zero-based index is e minus the number of domain interior ranks strictly before e. Store the index of the first terminal in each emitted range and increment within that range. This covers unit ranges too. Retaining a stream of r labels or an equivalent select mechanism and using it for the required successors must be priced.

For example, 101200 and 120100, both primitive with primary zero, have identical counts and the same sole wide strip (e,h,w)=(1,4,2). Both give the path 2→5. But ψ(5) is 3 versus 1. At head 2 the destination and source are (3,1) versus (1,3), giving modular shifts 4 versus 2. Geometry alone cannot replace the label stream. Nor can every unit decision be irrevocable at run arrival, as the [earlier equal-total example](2026-12-10-at1-gap-actions-chatgpt.md) shows.

## 4. Carry words only on internal arrows

I use the cyclic encoded string before RLE1 and the convention T[SA[x]]=F[x]. A domain lane x→ψ(x) of an internal arrow emits F[x], the constant run letter. Initially a start has time one and **empty spelling**, a stop time zero and **empty spelling**. Keep the terminal letter in a separate field. These choices separate vertex count from edge count.

On composition take the incoming path first and the outgoing path second. An internal word has length equal to its duration. A start's core has length duration minus one, and a stop's core length equal to duration. Extend a start by appending a winner word, and extend a stop by prepending it. At a zip concatenate the start core and stop core. If the terminal is e, append F[e]=L[ψ(e)] from its successor record. A unit path uses just that byte. The completed spelling has c−1 core bytes and one terminal byte, exactly c. This also proves the output by induction on the directed edges traversed. In abcabcxabcabcy, head 1 has factor sequence (abc,a,b,c) and terminal y. Its core abcabc is certified against the preceding row. The source has x at the seventh byte.

The existing [Open join](../../../src/open/endpoint.rs) can implement the internal concatenations with a zero handle for empty, a literal handle per byte, a 16-byte record for each scalar nonempty pair, embedded payload up to 15 bytes, then long children and length. Use forward path order regardless of any caller's reversed walk convention. The fixed operand can be prepared once. The reference checks factor order and expansion using Python IDs, without claiming parity of Rust arena offsets. Retaining this grammar beyond elimination requires separate lifetime accounting because Open normally reuses that arena for edges.

A common word update is exact if order is preserved. Give each port tree a chronological sequence of referenced factors. When splitting a tagged node, its children inherit their own older updates followed by the parent's newer updates. On merging, keep both old tags below a fresh root. Interpret a start's list in forward order and a stop's list in reverse **factor** order. Never reverse bytes inside a factor. The q-turn update can be a reference and a count. If materialised with binary powering it costs floor(log₂ q)+popcount(q)−1 concatenations for q≥1, before joining the result to another word. Tag pushdown and reference storage are real costs. The two independent additive slot tags from the duration theorem cannot simply be concatenated in fixed side order for arbitrary mixed updates. Here each port has one side throughout.

### The factor identity

Use K and M of the unaccelerated full trace, with unit closure. Recall the invariant that exactly the first lane of each current full band contains a cut edge. A full cut of consumed width v has an internal composition iff v>1, on its v−1 intact lanes. Every full strict cut also appends or prepends the remaining interior's word to **one** port on its first lane. When the remainder is one that attachment retires an interior, otherwise it is a strict port loss. A full tie ends one path, with initial unit paths already omitted. There are no other cases.

| Scalar gap event | Count | Spelling operation |
|---|---:|---|
| Internal meets internal | M = I+b−D | one binary word |
| Internal meets port | K = P+D | attach one factor |
| Start meets stop | s | expose two lists, look up terminal |
| Pre-settled unit | r−s | look up terminal |

Thus G=M+K+s. The internal subgrammar has precisely M scalar births before sharing or powering. The K factor occurrences have **total expanded length n−r** because they partition the cores of all paths. On the reported data this is about 15.8 encoded bytes per factor, with a distribution still to be measured. This identity holds without materialising those K occurrences.

If an implementation instead folds each port path eagerly to a single handle, the allocation count depends on the terminal convention. With both ports initially empty and a separate terminal, there are exactly M+K−s nonempty binary joins. Each nonunit path's k≥1 factors need k−1 joins after the internal rules. With a literal at the stop, or appending the terminal at every nonunit root, the count becomes M+K. A unit creates no rule. These counts assume fresh binary births and no divmod. They are not counts for a packed list of factors. When turns are accelerated, the number of distinct internal updates becomes M−ri before charging any powers.

### Selection, cost and one correction to the seed bins

The dependency order is acyclic for a **specified** chart policy.

1. Contract with lengths, memberships and enough information to recover spelling. An internal birth may log two immutable child IDs and a length. For each port range log its update, including the old version of the referenced factor. Another option is to retain only the durations and placement and rerun the contraction after selection.
2. Rank and anchor the paths. Form the two rank-neighbour charts. For a cheap deterministic policy use c−1 plus the terminal equality bit, with the rank-zero and primary seams handled separately. For the exact match lengths of the 10:02 oracle, add the true residuals or an exact comparison mechanism. Placement by itself does not give those lengths.
3. Plan the first wave **without executing it**. Let W₁ be its destination set, B the gaps, and D₂ the gaps with an allowed donor in W₁. For each first-wave copy with source a, destination p and length l, take the interval [a,a+min(l,p−a)). Let U₁ be the union of these intervals. The mandatory seed set for this fixed two-wave plan is (B∖D₂) ∪ (B∩U₁). A forward-overlap copy needs a forward expansion or fill. An ordinary memcpy requires non-overlap. Interval unions, clipping and donor finding must be charged.
4. Intersect seed intervals with placed factors. Head bytes come directly from the F bucket. Terminal bytes come from the successor labels. For the remaining intervals, descend only intersecting rule slices, materialising short payloads on demand. Marking whole ancestors alone can expand unneeded siblings. Store intervals or price the extra work. First write the seeds, then the forward wave in order, then the remaining second-wave gaps. Apply inverse RLE1 and CRC in text order. All earlier references are to encoded bytes.

This is several ordered sweeps. The stored log allows deferring payloads and dropping unrequested descriptions on expansion. It cannot tell at birth whether an internal factor will occur in a necessary seed. A rerun pays a second geometry pass, and a log pays writes, versioning, interval propagation and replay. Once the actual donor policy is fixed, count factor occurrences intersected, **distinct** internal rules reached, partial-rule cuts, payload bytes read, terminal seeds, and dispatches. The number of seed bytes alone does not price the work.

The [10:02 source](../2026-12-08-routing-and-spelling/long_copy_candidates/twopass_seeds.cpp) starts the phrase bins with coordinate 0 and adds SA[y] for y>0 at run changes. This omits SA[0] unless it is zero and may cut the cyclic phrase at the origin. For L=100 with primary 1, the circular starts are 0 and 2, while the code sees only 0. Use every real head, including rank zero, and wrap the final interval to the first head plus n. Count the physical phrase head only once. A primary seam may split a linear output job without changing the containing cyclic phrase length. This affects the bin attribution only. The executable seed total is calculated separately. Also, a later immediate Φ donor does not exclude another earlier occurrence elsewhere.

### Price against Open

The published ratios imply M+K ≈ 1.193r ≈ 0.0861n. The M 16-byte records alone would occupy about 0.44 bytes per encoded byte. Eagerly writing each of K factor references as a separate 32-bit slot adds about 0.23 bytes per encoded byte. On a model charging a distinct operation for each internal creation, each factor slot and each of r ranking hops, that is already 2.193r ≈ 0.1583n before setup, zips, planning, seeds and copies. It loses the 0.130n+0.0127n screen in that model. It is not an elapsed-time lower bound or a lower bound on a range-tag representation.

For the grouped route count A_dyn once, then charge extra index, label, mark, spelling, planning and execution work **outside** those actions. Do not add M again when a word was created inside a counted action. At A_dyn=0.8r and an r-hop ranking pass there is only 0.1427n−1.8r ≈ 0.0127n left even on the equal-operation model. A schedule can replace serial ranking hops with endpoint splices, but must price those separately. The real candidate keeps range tags compressed through seed selection and measures actual touched factors. If that loses, [Open's retained set](../../../research/permutation-product-probes/open-head-refinement/INVESTIGATION.md) still needs an explicit landing mechanism before a skipped copy can rejoin the walk. No automatic substitution follows.

## 5. Reproduce the tests and use the counter

Run from [selective_phi](../2026-12-08-routing-and-spelling/selective_phi/) with assertions enabled. No corpus data is needed for the first two commands.

~~~sh
python3 gap_words.py
python3 meter_check.py
~~~

[gap_words.py](../2026-12-08-routing-and-spelling/selective_phi/gap_words.py) constructs the wide lists, then separately enumerates the labels. It checks lazy factor order, terminal spelling, every encoded byte, every completion and both counts on 2,538 binary and 3,502 ternary one-cycle columns through lengths 14 and 9, plus 96 structured examples. The chain spelling is independent of the primary. This is a semantic reference with explicit Python list costs. [Saved output](../2026-12-08-routing-and-spelling/selective_phi/gap_words.json).

[meter_check.py](../2026-12-08-routing-and-spelling/selective_phi/meter_check.py) inserts [the observer](../2026-12-08-routing-and-spelling/selective_phi/port_meter.hpp) into a temporary copy of the scalar C++ header. It checks A, J, Z, R, splits and merges against regroup.py, the immediate schedule against gap_words.py and M and K against full scalar induction. It adds 999 seeded random primitive cases and 30 half-rotation cases. The exhaustive totals weight each column by n to match the 61,837 anchored cases of the previous table. The C++ replay itself runs once per column. [Saved counts](../2026-12-08-routing-and-spelling/selective_phi/meter.json).

| Weighted set | r | Frozen accelerated | Immediate | Splits | Merges |
|---|---:|---:|---:|---:|---:|
| Binary | 215,658 | 220,216 | 237,640 | 49,850 | 64,884 |
| Ternary | 166,123 | 111,494 | 115,750 | 15,316 | 21,686 |

The [T111 adapter](../2026-12-08-routing-and-spelling/selective_phi/meter_blocks.cpp) reads the same validated benchmark windows with the encoded size filter 65,536. It checks each included block's CRC, rejects periodic inputs, and emits per-block TSV. This is an instrumented research reader for trusted benchmark data. It is not a production malformed-input test.

~~~sh
tmp="$(mktemp -d)"
python3 meter_check.py --emit "$tmp"
c++ -O2 -std=c++17 -I"$tmp" -I../bwt_surface_and_output_cuts/grammar meter_blocks.cpp -o "$tmp/blocks"
"$tmp/blocks" /path/to/windows/w*.bin > "$tmp/counts.tsv"
~~~

Sum the columns before dividing by total r. The two action columns are A and immediate. V and W are the two split counts. D is printed as retire. The original replay is unmodified. I built the adapter and smoke-tested a synthetic bzip2 block with 71,000 decoded bytes. The 233-block replay and measurements remain with T111. The reported Wikidata ratios in this note are arithmetic from the two supplied receipts.
