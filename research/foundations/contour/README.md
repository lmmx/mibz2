# Decompressing interval equalities by tracing the forest contour

This is a construction for **arbitrary grounded bidirectional copy systems**. The commands can point either way, overlap themselves and have arbitrarily overlapping donors. There can be cycles of whole commands. There must be a known value at the end of each individual position's dependency chain. The algorithm can check this last condition itself. I have not surveyed priority for these results.

For m nonliteral commands on n cells the validity test and the compilation into disjoint writes take deterministic

$$
O\big((m+1)(1+\log((n+1)/(m+1)))\big)
$$

work and words. Delivery adds the packed answer size. Even a command that points into a donor assembled from many sources need not be walked by the decoder byte by byte. The proof uses the ordered interval trace in [two weighted stacks](../two-stacks/README.md). It has three steps.

1. Lift equality to the two visits in a forest contour. Changes of sibling adjacency admit a sparse sweep. A single length observation tests whether anything is ungrounded.
2. Reduce the resulting partial bijection by assigning each unknown prefix to just one side. Every unresolved donor owes at most one target.
3. Project by **first assignment**, using the fact that the operation that schedules writes also supplies their spatial order. The emitted program never needs a second copy of the answer.

The [BWT application and timings](gaps.md) explain the problem that motivated this construction. They include a quadratic example with two commands, a fast direct case with no general-solver work on the pinned inputs, and the bounded construction including detection and recovery after a partially completed write. The two pages retain the original numbering for cross references. Earlier sections are in the two-stack proof and [right-end construction](../endpoints/README.md).

## 67. Bidirectional copying is a return problem

**Input.** On n linearly ordered positions, suppose m disjoint nonempty target intervals receive equal-length translates of intervals of the same array. All positions outside the targets are literals, supplied in order. Donor intervals can overlap each other or the targets arbitrarily. On individual positions this is a partial function from child to parent, with literals precisely the positions having no parent. Call the system valid when every position reaches a literal. This is the usual byte dependency condition on a bidirectional macro scheme. I allow a contiguous literal range to stand for an arbitrary packed word string, so m counts only the nonliteral instructions. There is no requirement of a literal between targets. All coordinates and contiguous parts of an interval fit in a word.

**Claim.** Set $B=(m+1)(1+\log_2((n+1)/(m+1)))$. There is a deterministic validity test using $O(B)$ work and words, independent of the literal values and of the lengths of individual chains. On a valid input one can form a program of $O(B)$ interval instructions in the same bound. It emits the packed text in $O(B+1+n/T)$ work if T letters fit a word, with exactly one logical assignment per answer position. The interval operands are literal slices, earlier disjoint output slices and repetitions from an already known end. Subsequent reading does not consult the macro scheme. The extra 1 covers even the empty problem, which can be handled separately. No claim of a matching lower bound.

**Opening the forest.** Use two virtual positions $I(x)=x$ and $O(x)=n+x$ at each x. Choose an order on the children of x. In that order, with the obvious empty convention, form these directed links

$$
I(x)\longrightarrow I(c_1),\qquad
O(c_j)\longrightarrow I(c_{j+1}),\qquad
O(c_k)\longrightarrow O(x).
$$

For no children the link is $I(x)\longrightarrow O(x)$. Every virtual position has exactly one predecessor and one successor except for absent predecessors at I of the literals and absent successors at O of the literals. Each rooted component therefore has the ordinary depth-first contour from I to O of its root. Both visits of each vertex in it are on the contour. Every component without a root is a union of closed walks on its virtual positions. Consecutive positions along a link always have equal letters. This last point includes links between siblings.

**Ordering without enumerating children.** Sweep parent coordinates and keep a doubly linked list of active copy commands. A command mapping target $[s,s+w)$ to donor $[d,d+w)$ is active on $[d,d+w)$. At x it gives the child $x+s-d$. Put a new command first and unlink a departing command at its present place. Each consecutive pair of entries, including fixed left and right sentinels, gives a single translation section for as long as that pair remains consecutive. The left sentinel stands for I of the current parent as a tail, the right for O of the parent as a head. An ordinary predecessor stands for O of its child and a successor for I of its child. A birth opens two new adjacencies, a death opens one. Including the initial sentinel pair there are **at most $3m+1$ sections**. Ties can be processed in any order by dropping zero-width lifetimes. For general m the list has linear total edits even when a single point has m children and many sources intersect a common long source.

Sort events and then the sections in both virtual orders by elementary stable radix scans. Base a power of two between $m+1$ and $2(m+1)$ for $m>0$ costs $O((m+1)(1+\log(n+1)/\log(m+2)))=O(B)$. Check target disjointness and ranges separately, and find at most $m+1$ root intervals. Give each I interval of roots an incoming port, each O interval a departing port. There is one ordered-wire vertex. Its two lists cover exactly $2n$ positions each.

**Test.** Run the all-terminal trace of [the two-stack paper](../two-stacks/README.md), with one unit of length for each virtual departure, including final external departures, and zero for external arrivals. At every matching of width w and length l accumulate $wl$. Unrooted cycles are invisible to the trace and require no special traversal. The sum is exactly $2n$ if and only if the copy system is valid. The initial number of wires is at most $5m+3$. The sum of interior gap path lengths is at most the sum of wire widths, which is at most $3n$. Concavity in the two-stack bound yields $O(B)$. This assertion includes invalid inputs. Coordinate tests reject invalid boxes before making their wires.

**Compile.** Supply the same ordered literal string on both sets of ports. Apply the equality solver of §59 to produce the two virtual tracks, initialized on O of the roots from the literal supply, using $O(B)$ instructions. This works since every path with a terminal is monochromatic and the test excludes every other path. The next section eliminates the doubled output and scratch. The same gap complexity estimate applies. A test of validity is optional if the scheme comes with a proof that the byte map is grounded.

Depth-first traversal and the doubling of edges into a contour are classical. The role of the contour here is to make an arbitrary set of overlapping donors into a bounded ordered *bijection of intervals* in which no sum, label concatenation or path ordering has to be transported during decoding. Only equality travels. A parent may have many children but its value need not be copied separately down all its chains.

## 59. The dual problem only transports equalities
Suppose a partial bijection between cells is given by interval translations. Missing successors are terminal values. Every path reaches a terminal. Find the value at every cell under the rule that value is constant along an arrow. This is a setting for evaluation of **injective** bidirectional macro schemes. The following construction gives a flat program of disjoint writes, even with feedback among the whole intervals. It avoids both a search tree for demands and a graph of all intersections of composed intervals.

**Addresses in the reduction.** Use the ordered-wire representation. The slots of an internal wire are a contiguous interval of real answer addresses at its source vertex, that is, where the wire departs on the domain side. Its other end is a contiguous range in the target order at its destination vertex. The value to be assigned on a slot equals that of its continuation. Source-only and sink-only wires are external. Give both external sets their values in their orders. If only the sinks are supplied, a terminal trace gives the transport to sources by disjoint interval copies. This costs linear additional work in the trace and packed size of these values, using a separate source buffer if necessary. In [§58](gaps.md) the two exterior orders already supply both sets of letters.

Find the F and B suffix contacts, and the suffix of BF origins, exactly as before. The only values we delegate to the next level are the origins. For a contracted transfer its slots occupy the corresponding contiguous subinterval of the origin wire. If it starts externally the source is external again. If it ends externally and starts at an origin, copy the values from that external end to the origin interval now. It is a known output at the next level. There is nothing to emit on transfers between two external terminals. In the reverse pass all of the delegated values are therefore ready. The other cells in current internal wires must be filled without touching a delegated cell. Stop even before solving the streams at a level with no origins.

**One choice per receiving wire.** Write $f_i,b_i$ for the assigned suffix widths in the two directions, $w_i$ for total width and $s_i=\min(f_i,b_i)$. Every external slot is known. Every internal wire has a known suffix of size $s_i$. When $f_i\ge b_i$, the F children of i partition its entire unknown prefix of width $w_i-b_i$. When $f_i<b_i$, the B children partition its unknown prefix of width $w_i-f_i$. Give **all** of that prefix to the indicated children, meetings included. Each child provides exactly its assigned suffix.

An internal child j can supply an unresolved F suffix only if $f_j>b_j$. Then it can supply no unresolved B suffix. The symmetric case is identical. Every child is therefore a possible unresolved donor to **at most one** target. Copy all ready suffixes. On the graph of outstanding dependencies, point each donor at its recipient, and process the vertices of indegree zero. What remains is disjoint cycles, one unfilled interval in each participating wire. There is no need to compute general strongly connected components.

**Cycle.** Pick a narrowest unfilled interval of length m. Its source is the suffix of length m of the preceding wire. Read from the right. That wire has a known tail of length $\delta\ge0$ after its own unfilled interval. Copy as much of the tail as is needed. Everything further needed is a suffix of that unfilled interval, because its length is at least m. Repeat backwards round the cycle. If all tails were empty, the rightmost slots would form a separate path cycle, excluded by hypothesis. Thus if one turn is insufficient we know a positive period and can finish by doubling from the end. Then discharge the rest of the edges by whole suffix copies. No source is unready and no destination is replayed.

One pass down the levels issues known terminal copies, the reverse pass issues the prefixes. The suffix schedules can be made when the layer is built, retained as a flat list and read by levels backwards. There is a constant number of interval operations per participating contact amortized. Including the geometry this is the two-stack spectrum bound in work and word records plus the output-word count. There is no letter work in constructing the dependencies. For a general injective scheme with m intervals including the ports on n cells the coarser work bound is $O(m(1+\log(n/m))+n/T)$, allowing constant factors where both terminal sides are counted. The period instruction uses the same packed convention as §55.

## 68. First assignment survives projection

Start with any correct write-once schedule for two tracks with equal final letters on corresponding positions. Include the initializations as writes. Ordinary copies read disjoint already assigned intervals or an external string. A periodic command assigns a range by extending the p already assigned letters just beyond it to the left. Allow the symmetric extension if needed. Each instruction and its read intervals are within a single track, though the source track and destination track can differ. This convention is automatic in the construction above. A section lies on one track at departure. Later storage is a subinterval of earlier storage, and a period is expanded inside one such interval.

Overlay the two partitions of $[0,n)$ by writing instruction. For every resulting piece keep the earlier assignment only. In chronological order, issue the surviving pieces of each job from right to left for a leftward expansion, or in the other direction for a rightward one. All addresses are now projected to $[0,n)$. The combined partition has at most the total number of assignments minus one pieces. There is no dependence on the relative order of the partitions.

Here is the correctness argument. When an ordinary copy was issued, each of its source positions was already defined. The first assignment of every such projected source precedes this instruction. In particular no projected source can coincide with any still unassigned point of the destination. The projected copy therefore reads a disjoint ready source. The same argument applies to literal reads, which always have a separate known source. For a leftward expansion and retained piece $[a,b)$ use the same period p starting at b. All of $[b,b+p)$ is assigned. Every portion within the expanded interval but to the right of the retained piece was assigned either earlier in chronological order or by a retained piece already emitted in this job. The remaining portion is part of the original ready seed, and the entire virtual interval has period p. This proves the induction. In the packed model use a word multiplication or ordinary shift and mask on the short period to form the first register of material, then stream or double already written registers. Equivalently double from a seed of at least T letters with a constant setup per doubling absorbed by the number of full registers. A final partial-word store need only assign the requested bits.

This projection also works with any previously solved set of positions. Discard the additional assignments to those positions, overlaying the wanted ranges as one more partition. They are already available for any read, including reads for a periodic command. The instruction bound increases by at most the number of new cuts.

**Recovering the sorted partitions in linear work.** There is no second sort of all the instructions. At each step of §59 the destination cells of one internal wire partition into a prefix covered by its chosen contacts, then a single suffix passed to the next vertex. Link the writes for each chosen contact in positional order. A split at a cycle is already reported in reverse positional order. Keep the two incidences of a donor separate when it provides two ready suffixes. Link the contacts themselves in their order at the recipient. Place an empty child for the remaining suffix. The outgoing list of its new vertex is precisely a refinement of that suffix in positional order. A new exterior departure in this list already has its initialization and becomes a leaf. At the first vertex use the physical order, with the departing root intervals initialized too. An ordered tree traversal gives the writing jobs in address order. The two tracks split at n. A pass in schedule order also gives each job a time. Merge the two address orders, appending the winning subinterval to its timed job list, then discharge these lists. All overhead is linear in the wires, contacts and jobs, with disjoint current holes, so the bound of §67 holds including projection. This proof does not require integer sorting of $B$ keys in time $O(B)$ when there are very few original commands.

**Tests.** The definitions in contour.hpp and tests in verify.cpp check the test and both virtual and projected programs against direct functional graph propagation. All partial functions up through six positions with one extra choice for a literal, 30,000 random interval systems, coprime rotations with a missing edge, and stars. The total was 156,247 including 37,816 valid systems on 2,707,447 positions. Another 22,862 invalid ones survived elementary range, self and root tests and were rejected by the contour count. In all, 46,928 dependency cycles in the virtual solver, with 22,835 periodic instructions. ASan and UBSan. Each virtual read and assignment and each projected read and assignment was checked. The largest case had 10,000 positions.

The definitions in anchored.hpp, orbit.cpp and fibre.cpp apply the same checks to [§65](gaps.md) and the family in §66. Both T settings, 431 blocks correct in the primary order, and independent post-RLE1 comparison on the T=16 stream. Sums on the large blocks are as follows. Wires and contacts are counted once for the compiler, with an additional length trace used for certification. Projected jobs include literal assignments.

|T|Copy inputs|Contour sections|Wires|Contacts|Virtual jobs|Overlay pieces|Projected jobs|Of which periodic|
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|8|1,517,143|2,908,454|10,541,213|12,044,618|10,008,689|6,621,651|5,742,761|3|
|16|1,221,313|2,304,233|8,140,631|9,283,634|7,613,200|4,935,438|4,247,349|1|

This solver is general and the counts exceed those of the fast case of §65. On these particular inputs the right use is likely as protection against slow acquisition of feedback, if it is needed at all. It is also a way to move the mathematical problem. Any technique for finding a small grounded family of translated interval equalities with packed literals can now use this compiler. Donor monotonicity, disjointness, time direction and the size of cycles among whole commands need no longer be part of the search.

## Reproduction

The trusted C++20 reference takes bzip2-sized blocks on a little-endian host. It deliberately checks every output position in the verifiers, independent of the word-RAM costs of the algorithms. Do not compile the correctness tests with NDEBUG. The general compiler itself is in contour.hpp. In the small tester, the input is a vector of boxes (target start, donor start, length). The supplied letters follow in the order of the root intervals. The general construction supports arbitrary numbers of children. Coordinates in this proof implementation are signed int and all tests are within one million cells.

~~~sh
d=$(mktemp -d)
flags="-O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all"
g++ -std=c++20 $flags verify.cpp -o "$d/general"
"$d/general"
for m in 0 1; do
  g++ -std=c++20 $flags -DACQUIRE=$m partial.cpp -o "$d/partial"
  "$d/partial"
done
g++ -std=c++20 -O2 fibre.cpp -o "$d/fibre"
"$d/fibre" | cmp - fibre.csv
~~~

The first three nonempty lines of summary.txt give the expected counts. The second part runs from the marked exchange. ACQUIRE=0 means unrestricted leg scans, 1 means the batched method on every leg, and 2 means choosing the batched method when the explicit steps would exceed a linear allowance. The default is zero for comparison. In partial.cpp and resume.cpp all three use the budgeted evaluator of §69. Fibre.cpp also runs the old unbounded evaluator only for positions up to 17,711. Its last two columns count projected commands and periodic expansions.

For the pinned checks use WIKI, BASE and CPU as in [the endpoint study](../endpoints/README.md). The compressed file hashes to 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915. BASE is an absolute checkout of b292a2add4cf6718ae054369fb510fead4fc6c84. The Rust toolchain here was 1.90.0. Build the entropy observation and run the checks from this directory.

~~~sh
mkdir "$d/src"
cp ../connection-halving/entropy.rs "$d/src/main.rs"
cat >"$d/Cargo.toml" <<EOF
[package]
name = "observation"
version = "0.1.0"
edition = "2021"
[dependencies]
mibz2 = {path = "$BASE", features=["moonshot"]}
EOF
cargo run --release --manifest-path "$d/Cargo.toml" -- "$WIKI" >"$d/e"
bzip2 -dc "$WIKI" >"$d/plain"
for mode in orbit 2 1; do
  if [ "$mode" = orbit ]; then
    src=orbit.cpp
    number=0
  else
    src=resume.cpp
    number=$mode
  fi
  g++ -std=c++20 -O2 -DACQUIRE=$number "$src" -o "$d/run"
  "$d/run" <"$d/e" >"$d/check" 2>"$d/$mode.csv"
  cmp "$d/check" "$d/plain"
  python3 - "$d/$mode.csv" <<'PY'
import csv,sys
rows=list(csv.DictReader(open(sys.argv[1])))
for t in [8,16]:
    selected=[r for r in rows if int(r["n"])>500000 and int(r["k"])==t]
    assert len(selected)==233
    print(t,{k:sum(int(r[k]) for r in selected) for k in rows[0] if k not in ("k","block")})
PY
done
~~~

The results give the three tables in summary.txt. The last two peak columns are summed per-block maxima there. The spent column is the exceptional budget used. The oracle test in orbit.cpp checks validity and performs both virtual and projected assignments on each block. The paid diagnostic in the application instead uses the unguarded direct search and the same Rust front, finish and correctness harness as in the endpoint study. It includes a real rebuild in both A and E, and six supplied-object cells. It does not use the entropy observation. On a Skylake-compatible Linux host with a permitted CPU number in CPU, using the temporary directory above

~~~sh
cp ../endpoints/matrix.rs "$d/src/main.rs"
g++ -std=c++20 -O3 -march=skylake -DNDEBUG -c matrix.cpp -o "$d/study.o"
ar rcs "$d/libspan.a" "$d/study.o"
RUSTFLAGS="-Ctarget-cpu=skylake -Lnative=$d" \
  cargo build --release --manifest-path "$d/Cargo.toml"
taskset -c "$CPU" "$d/target/release/observation" \
  "$WIKI" "$d/plain" 9 OBADEGCFH >"$d/matrix5.csv"
~~~

The raw timing log here is the original experiment. The supplement collects the relevant definitions and includes the later opt-in guards. A rebuild is not expected to reproduce times. There is no i9 trial.
