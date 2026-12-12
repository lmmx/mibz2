# One rightmost occurrence gives both an address and a spelling

Here is a direct construction of the marked primitive inverse BWT as **an ordered literal stream with sparse copies**. It uses [two weighted stacks](../two-stacks/README.md) for lengths and keeps no grammar. Every surviving transfer is a prefix taken on one side of a cut followed by a suffix on the other. The maximum endpoints of the slices already give their final addresses. No heavy path selection is needed. The short pieces are never assigned an individual address. They are small values in a register algebra.

With a single path through every slot and T letters fitting one word, the construction takes deterministic

$$
O\left(r+\sum_i\lceil\log_2\lambda_i\rceil + n/T\right)
$$

work and $O(r+n/T)$ words of **live** space, including ordered literal material and the program. The parameters are the runs and lengths of the gap connections after cutting the primary as in the two-stack theorem. For a fixed alphabet the two orders are obtained directly from the runs. Evaluation of the resulting program is a flat loop in $O(1+n/T)$ work. Every interval is logically written once and copies have a fixed dependency order. This is a sequential statement.

On the 233 large blocks of the pinned Wikidata file, T=8 gives **33,261,002 literal bytes, 1,446,607 literal placements and 3,151,563 copies**. That includes *finding the answer order*. No exterior row list is supplied. The fully paid implementation is far slower than Open. In matched serial VM tests giving away the final program more than halves wall time relative to paid Open, but even giving away the constructor's uncompressed intermediate lists does not reliably beat Open. The gap to a practical result remains in how to acquire and place the pieces.

The connection with the [direct writer study](../../../docs/journal/2026-12-12-two-stack-direct-output.md) and the [shared spellings study](../../synthesis/solitary-side-shared-spelling/README.md) is that shared slices can be **constructed at their own output locations**. The following derivation and checks were developed independently. I read those two results after the construction was running. Section numbers refer to my working record. The first location proof uses explicit addresses at all right ends. The second erases most of them. A self-contained reproduction follows the tests.

## 53. Computing with one address at each right end

The first approach I tried required reconstructing a forest, its depths and a state-to-request assignment. On the two weighted stacks this information is mostly forced by the geometry. I will prove a stronger assertion. **The contraction does not need a path grammar at any stage.** It can emit requests to extend either end of each block of aligned letters, and instructions to take slices of the extensions. The origins of the slices are the same rightmost occurrences that determine output addresses.

Use f spelling direction in the proof, reflecting the final addresses for delivery. Each layer is an ordered system of wires, each of width w carrying one nonempty word W on all its slots. The terminals at the initial level isolate one input and one output slot at the primary, with the outgoing terminal word empty. Assume a single open path visiting every slot and no other component. This hypothesis holds for the tested primitive inputs. At later stages the unit input and output wires may carry longer words. The words' lengths are available. Their content is initially just letters.

### A centre inside an occurrence

Record the **rightmost slot** of every wire. Use its actual address in the final spelling as the variable $D_i$. A matched pair of right ends at a vertex gives consecutive recorded words, so if the incoming wire is i and the outgoing one j,
$$
D_j = D_i + |W_i|.
$$
These ties form disjoint chains. A cycle of ties would be a separate closed orbit. The only starting wires of chains are the exterior input and the wires whose right end on arrival lies strictly inside a wider predecessor. A terminal output with such a strict arrival may form a singleton. I call the word of a chain a seed. Ties force it to be contiguous.

Apply the two-stack contraction. On each overlap use F if the incoming interval ends first, ties included, B otherwise. Each incoming wire has one F suffix at its output end, each outgoing wire at most one B suffix at its input end. At a slot with B followed by F start a new transfer. These slots are a suffix of each relevant wire, including the rightmost. At F followed by B the two predicted stretches meet. A transfer includes the word on the starting slot, includes the meeting on the F side, and does not include the word at the next start. A positive exterior output belongs to the end of its last transfer. All these statements are in path order.

In particular a nonterminal wire has an F departure from its rightmost slot. It starts a new transfer there iff the arrival is strict B. Thus **each origin of the next graph corresponds to the beginning of exactly one seed chain**. The input does too, with no incoming transfer. Last slots at either side of the new vertex are inherited from the same rightmost occurrence. If transfer e is the last outgoing one there, and d the last incoming one,
$$
D_i = D'_e = D'_d + |W'_d|.
$$
Here prime refers to the rightmost occurrence of a transfer in the contracted system. The input chain starts at 0 and a singleton output wire of length h starts at $n-h$. These equations find every old address from the new addresses by tracing the ties once. At the last stage there is one transfer at 0. No words have yet been evaluated. In particular every old internal centre sits at the **start of a seed or a tie inside one at the next level**. It can be stored as the new centre's name and one offset.

### A nested family on either side

A rightward translation of an F path within its starting wire preserves every F step as long as the starting slot exists. Indeed F starts in a suffix. In coordinates measured from the right, each step adds a fixed nonnegative distance. Moving the start rightward decreases that distance at every step by the same amount. The translated path may go *farther*. Backwards along B the same argument applies, with strictly positive increments. Therefore every transfer leaving a given origin spells on its F leg a **prefix** of the F spelling from the last slot. Every transfer ending at a given origin spells on its B leg a **suffix** of the B spelling into the last slot. The ordered F lengths are nondecreasing in the outgoing list, and the B lengths in the incoming list. The meeting word is included only on F, which is consistent even if the translated B path would have a different meeting. A path into an empty terminal has no final letter to include.

Let $A_i$ denote the forward extension including the seed at origin i and $B_i$ its backward extension immediately before the seed. The pair is a word with a distinguished cut, resident at $D_i$. A transfer e from i to j has ordinary word
$$
W'_e = \operatorname{prefix}(A_i,f_e)\ \operatorname{suffix}(B_j,b_e).
$$
The two lengths, measured by the matcher, and the two incident names suffice for its spelling. Include the output terminal's own word on the side assigned by its unique transfer. Unlike a vertex group potential, these two truncations can vary with the incident slot, subject to a monotone order and the actual pairing. No inverses occur. A common displacement on every walk would lose these degrees of freedom.

### How to extend the seeds

Assume all current rightmost words have already been placed at their D addresses. For each chain head i the seed is a prefix of $A_i$. At its last wire k, if there is a strict F step into j, the rest of $A_i$ is an initial interval starting at $D_j$. The rightward translation argument proves this, since the actual step into j may have landed in its interior. The interval consists of part or all of the suffix of j's seed starting at j, then possibly part of that seed's own forward extension. The length is $f_e$ of the last departing transfer minus the known seed length. A chain reaching a tied terminal output has no remaining forward work.

For each B arrival at i with immediate predecessor wire j, the word still needed before $D_i$ is an interval ending at $D_j+|W_j|$. Its length is $b_d$ of the last arriving transfer, less the output terminal word when that word was assigned to B. This follows by translating the backward continuation from j to its rightmost slot. If the backward extension is nonempty it ends with j's whole label. If it needs anything more, j itself has an incoming B suffix and is therefore a chain head. This request can use that backward extension immediately before j. There is no dependence on a forward extension. A meeting at j requires no B copy of j.

Thus the two remaining systems are independent. Orient the copying direction separately in each. Each demand x has form
$$
U_x=\operatorname{prefix}(Q_x U_{p(x)},d_x),
$$
where $Q_x$ is a **nonempty** already owned seed fragment contiguous with the parent's destination in that direction. A sink needs only a known fragment. For a tree, fill parents before children, one interval copy per demand. On a cycle choose one demand and read its successive Q fragments until full or back to the initial demand. A completed lap that still leaves work gives a period, so finish it by doubling. Then use the same one-copy rule around the cycle in the opposite order. The equalities force the spelling because a positive length of unknown word is removed on each substitution. One turn per cycle takes at most the total number of states. A subword period can be filled directly. There is no copying from unready output.

Now all other forward or backward legs of rightmost transfers are single prefix or suffix copies from their respective centres. Their destinations are disjoint from what has been written because they are different parts of the partition into rightmost transfer occurrences. The remaining transfers' non-rightmost occurrences belong to subsequent levels. The rightmost intervals at a level are a subset of the rightmost intervals of the next, covering exactly the seed pieces there. This proves the induction, including disjointness and completeness. At the root the whole word has been written **once**.

The work and word space to prepare this plan are bounded by the number of states and transfers of the two-stack construction. Packed delivery adds $O(nb/w)$ for b-bit letters, with O(1) overhead per command. This gives the same deterministic connection spectrum bound as for the path representation. There is no traversal of an implicit path grammar, no choosing donors by lookup among output ranks and no literal duplication for the two directions. A long sequence of ties need only supply the aggregate word length and those interior offsets actually requested by other contacts.

## 54. How many copies should survive?

The boundary proof makes the oracle question more precise. Supply the entire geometry, with lengths. Or supply the entire final write program. Or choose T, preserve only copies of at least T bytes and supply all other bytes in destination order. This last intervention tells me simultaneously the value of short words in registers, locating them economically, grouping them into runs and paying for the few surviving long-range copies. Exposing the final order of arbitrary literal fragments could be almost as difficult as computing the text. I use this oracle to set a price, with no presumption of an implementation.

One VM vCPU, one copy, matrix.cpp with ORACLE_STUDY and matrix2.csv. Each timed pass starts at resident compressed bytes, parses them and runs the real front for the large blocks, with normal decoding on the remaining 198 blocks. RLE1 and both CRCs are included. The reader and worker pool of the workstation are absent. All oracle objects coexist in the same process for the entire study. A paid run reconstructs the intermediate objects from scratch for each block. The real-cost cell F uses §53. All 91 timed passes compared byte-exact and verified block and stream CRCs. Medians in ms across seven cyclic orders starting OIHJKLMRNPGQF. The control O varied 436.76–450.80. Compare within this experiment. The reported sizes below are **decimal MB** of the supplied representation across all 233 large blocks for one copy. F also constructs the 117.77 MB program. Prepare and inverse include distinct operations (inverse contains prepare). See the raw logs for all fields.

|Route|Supplied MB|Literal MB|Wall|Inverse|Prepare|Write|
|---|---:|---:|---:|---:|---:|---:|
|O paid Open|0||441.26|293.62|||
|F real geometry|0||4023.97|3870.07|1253.88|121.07|
|G supplied geometry|706.70||2170.70|2023.18|1903.39|118.45|
|H supplied write program|117.77|15.14|261.25|118.78||118.67|
|I T=1|104.43|15.14|208.62|62.64||62.54|
|J T=4|71.85|23.01|179.81|36.60||36.51|
|K T=8|64.27|33.26|172.30|29.42||29.34|
|L T=16|66.36|45.37|169.07|26.55||26.46|
|R T=16, memcpy|66.36|45.37|172.87|30.82||30.61|
|M T=32|74.75|60.30|167.27|23.38||23.30|
|N T=64|97.14|89.19|164.54|22.50||22.42|
|P T=128|127.31|123.43|166.32|24.18||24.09|
|Q T=256|169.45|168.20|167.11|25.50||25.42|

Construction alone in F was 2471.35 ms. A simultaneous improvement on the order of 15× in all preparation would be needed just to make use of the spare time versus O here. Even that would not yield a workstation result. This comparison isolates a large avoidable delivery cost, and a larger unsolved price of acquiring the program.

Each T plan splits periodic repeats into doubling copies and pays 8 bytes per retained copy. It encodes each literal run in 4 bytes, 20-bit destination and 12-bit length, splitting at 4095. A 32-byte guard per block permits a single unaligned store on interior short literal runs. The runs increase in destination order, so excess speculative writes touch uncommitted output only. Then come the copies in dependency order with exact extent, using two overlapping endpoint stores for the short sizes. This is a logical single-write program. Some bytes may be stored twice in the interpreter. R uses exact memcpy at both sites. The supplied stream in this experiment was extracted from a fully evaluated answer. In particular K is **not** a 64 MB decoder. Skipping copies beyond T=16 buys little, even under the oracle. A more useful target is T near one machine word and no small-word address computation.

## 55. Erasing short addresses

**The issue.** The T oracle supplied bytes from the final answer. Those bytes may include many transfers and subwords acquired only deep in the construction. Can the constructor know which ones to supply, get their values in word operations and put them in the right order? This is a different computational object from a grammar and reader. It is a partially evaluated text, with every unfilled interval licensed by a long copy.

**Threshold theorem.** Take a single open path as in §53. Let $T\ge1$ letters fit in one machine word. A deterministic two-stack contraction can produce the following using just the stream of successive levels. A literal stream in final address order. A partition of the rest into disjoint holes of length at least T. A schedule of ordinary interval copies that fills the holes from already written bits of output, allowing one period instruction and multiple copies for one hole per dependency cycle. The total number of instructions and maximal literal intervals is $O(1+n/T)$. The preparation takes $O(S+n/T)$ work and $O(r+n/T)$ words of live memory where S counts wires and contacts across all levels and r is the initial wire count. The n/T term includes writing the literal bytes into the representation. Evaluating the resulting program takes $O(1+n/T)$ work, with a flat interpreter. No old geometry or address table need be retained after its layer. For variable T the machine operations are those of the packed reading section of the two-stack proof, with final reflection implemented by storing short values in the output orientation and using separate end conventions. The byte reference uses byte swap, T=1,2,4,8,16, and fixed-size loops in a few places.

**Derivation.** A current label shorter than T is a packed value. A longer one is a linear resource, a distinguished rightmost occurrence. Compute two ephemeral registers per wire. Starting at i follow the unique F successor, packing whole short words in order until the register fills or the first long word. For B start at i and follow the immediate predecessor of the B suffix, packing at the other end. Only queries whose endpoints are word boundaries and whose total length is below T are made to these registers. So they cannot require even part of a long word. Truncation inside the last word of the register is harmless. A value is the join of one old label and a shifted copy of the next register, truncated. A path to a sink or a long label takes one step per vertex in reverse order. For a cycle of short labels initialize one state with at most one turn and a geometric repetition mask, then go around in reverse. In the reference fill at most 16 slots to initialize. An empty terminal ends the stream. A short new transfer is just one extract from each register. No occurrence of it is ever given an output address.

Consider a long new transfer. Access to its spelling in the constructor is linear. It may take old distinguished occurrences only where the rightmost slots actually lie. Everywhere else it must take **values or references**.

* The longest F leg at a head owns the whole seed. Insert each long child once, copying no data. Append short children from their registers or carried values. If an output terminal is owned by the B side, insert its whole word on that side instead.
* A non-owning leg below T is a value. At or above T it takes one long slice from the last outgoing or incoming transfer, respectively. Its donor must be long by nesting.
* An F extension after the seed is likewise a value below T. If long, look up the chain containing j, the first wire it enters. The last departure of that chain must be long because its F leg covers this slice. Use its position plus the offset of j.
* A B extension of length at least T immediately before a seed ends at $D_j+|W_j|$ for the last predecessor j. A long parent containing j supplies this coordinate immediately. Otherwise $|W_j|<T$. Something more is needed before j, so j is itself a B arrival. If its last incoming transfer is long, its end plus $|W_j|$ is the required coordinate. If it too is short, the whole demand lies in **two** short words. Append a suffix extracted from the reverse register of j's predecessor, then j. A short B extension uses a register directly.

In the last two cases a source offset may fall outside the body of its named word. Interpret it as an affine coordinate in the entire answer. Dereference the location only after resolution. For instance a B donor may describe a suffix of one transfer followed by a prefix of the following one. The proof of §53 certifies adjacency. The only nonliteral dependency of either extension can be on an extension of the same orientation. Short extensions and those evaluated with two short words are sinks for this purpose. Apply the same two partial-function schedules as in §53 to the remaining long demands. Schedule all secondary copies last within this level. When the literal stream has been placed, all these schedules run in **increasing** contraction level. An old donor has then been filled in its unique assigned interval.

**Storage.** An instructive first implementation links every long child to its unique long parent with an offset, then computes all its start addresses in decreasing level order. A parent can inherit the address of any one long child with a signed displacement. Fresh addresses are needed only when all children are short. These first long occurrences are disjoint and number at most $\lfloor n/T\rfloor$ (with a separate short root case). Even this forest can disappear.

Keep each long word as a list of blocks. A block has an immutable body of at least T letters and may carry a short literal prefix. A body is a T-letter literal or a hole. A word has a short trailing literal as well. When short literals touch, join them in registers, promote T letters to a permanent body whenever they fit, and keep the residue. When two long children are concatenated, the left word's trailing register and the right one's leading register meet. Promote if necessary and attach the residue to the right first body. Link the two lists. This is constant work. The lists are used once, so no persistence is required. The gap to the next literal or child position automatically supplies a hole if one or more long operations have been reserved. Every gap is empty or has length at least T. Crucially, even when the prefix of a body changes, **the body survives**. Every provisional coordinate can be rewritten at end of layer as the identity of a first body and a signed offset from its immutable start. It never needs adjustment at another level.

Thus no more than $\lfloor n/T\rfloor$ permanent bodies are created. Each long operation reserves at least T letters disjointly. Splitting one operation per cycle into a turn requires in total at most the number of participating operations in additional commands. Repeats can be stored as single commands. To execute a period of length below T, first produce a full register by geometric repetition with a partial last period as needed, then double from whole words. This avoids a hidden log T cost. The reference T is constant and expands doublings into separate copies.

One traversal of the final list in reverse f order produces sorted literal runs and gives every permanent body its absolute address. One pass over the instructions substitutes these origins. No rank sort, text traversal to extract small answers, or hierarchy of named paths is needed. r bounds one layer's storage up to constants by the gap contraction argument. The bodies, commands, current long words and a dense packed output are $O(1+n/T)$ words. For the marked single-orbit BWT case of the two-stack theorem this proves the same deterministic connection-spectrum time bound while limiting live space to the initial layer plus packed output order.

## 56. The price of the ordered residual

The literal stream and long copies are constructed from the runs. The first reference keeps the parent of each long transfer, the list reference inlines blocks of T bytes. Both validate all reads and writes. The tests in verify.cpp pass ASan and UBSan on 12,427 networks including 2,480 with multiple vertices at T=1,2,4,8,16. The independent dense check uses the actual slot permutation. 13,633 dependency cycles and 13,389 repeats across those 62,135 instances. In 37,281 more checks I assigned random initial short strings at T=4,8,16. This hit the case with both neighbouring B source transfers short three times and the case using an incoming end 1,091 times. All 431 pinned blocks passed the comparison of bytes. Below are counts for the 233 large blocks.

|T|Long transfers|Permanent bodies|Literal runs|Literal bytes|Copy commands|Total plan bytes|Blocks differing from oracle|
|---:|---:|---:|---:|---:|---:|---:|---:|
|4|6,566,373|9,184,294|2,089,808|23,005,990|5,059,307|71,847,134|3|
|8|4,401,966|5,935,164|1,446,607|33,261,002|3,151,563|64,267,390|4|
|16|3,179,154|3,973,028|1,138,768|45,365,714|2,053,826|66,358,850|4|

The last column compares literal stream and run commands exactly and the multiset of copy triples, ignoring order. The method need only produce the right answer. Deciding on long **whole** extensions before expanding cycles can change the oracle's treatment of tiny pieces in the cycle. No answer bytes are read by the constructor. At T=8 the plan is 14 bytes larger than K and supplies 22 fewer literal bytes. It contains 4,598,170 commands including the literal placements. This count excludes the individual machine moves inside commands.

Same serial paid protocol, seven cyclic orders starting OCDBFAE, matrix3.csv. Two thresholds, real and supplied variants for each. Medians in ms.

|Route|Wall|Inverse|Acquire|Prepare|Write|
|---|---:|---:|---:|---:|---:|
|O paid Open|455.85|298.21||||
|A T=8 real|4741.87|4581.20|4388.46|146.24|36.62|
|B T=8 supplied body lists|552.67|388.03||363.81|25.48|
|C T=8 supplied plan|214.19|52.82|||52.59|
|D T=16 real|4880.44|4661.51|4519.84|103.31|37.29|
|E T=16 supplied body lists|470.11|322.53||299.67|22.28|
|F T=16 supplied plan|194.52|53.21|||53.09|

The T=8 uncompressed list and provisional commands weigh 241.71 MB, T=16 208.31 MB across the large blocks, excluding vector capacity and transient work. Preparing a supplied list means following its links to assign addresses and stream the literal material, then resolving the copy addresses. It is more expensive out of the resident store than in a fresh block. On this run there was wide variability. C ranged 166.52–323.16 and F 166.32–342.02 ms. Use these results only for the separation of prices. Compared to §54 the acquisition has changed from an oracle to an exact algorithm with no per-row cost term. The physical acquisition price remains prohibitive. In particular **this is a construction theorem and a paid negative result**. I do not recommend sending this implementation to the i9.

The [independent islands question](https://github.com/lmmx/mibz2/blob/86169b9dc95df4930a65ae8b217db03584661278/docs/journal/2026-12-08-exchange/interventions/2026-12-12-0858-inverse-islands.md) arrived while I was doing this. In the construction above the inserted pieces use output sources. They have an order of dependencies, and no initial dictionary. An exact variant for arbitrary preassigned long references follows by treating a reference as a marked registerful of letters, contracting the residual with its reference marks preserved, then projecting those marks out of the packed result. The residual need not be sorted by row. Its spelling is itself a weighted path problem, and the reference marks simply travel with their values. This leaves open the price of obtaining a *useful* residual from runs. The argument is independent of the number of visits with empty or short responses.

## Reproducing the checks

The code here uses the data header from [two weighted stacks](../two-stacks/README.md). The new geometry is the same stack engine with a length argument. The single header direct.hpp also contains the uncompressed boundary algorithm, register contraction with both address representations, and the oracle program for comparison. These are research implementations for the trusted observations described here. Preconditions include a little-endian host, one full open lap and bzip2 block lengths. No malformed-input or general decoder API claim.

From this directory, on Linux with g++ and a C++20 library

~~~sh
d=$(mktemp -d)
g++ -std=c++20 -O1 -g1 -no-pie -fsanitize=address,undefined \
    -fno-sanitize-recover=all verify.cpp -o "$d/verify"
"$d/verify"
~~~

For the 431-block input set WIKI to the compressed file of SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 as in [connection halving](../connection-halving/README.md). Set BASE to an absolute checkout path of mibz2 0.5.24, here b292a2add4cf6718ae054369fb510fead4fc6c84. Cargo 1.90.0 in this experiment. Entropy export and checks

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
g++ -std=c++20 -O3 pinned.cpp -o "$d/pinned"
"$d/pinned" <"$d/e" >"$d/check" 2>"$d/perblock.csv"
cmp "$d/check" "$d/plain"
python3 - "$d/perblock.csv" <<'PY'
import sys,csv
data=list(csv.DictReader(open(sys.argv[1])))
for t in (4,8,16):
    group=[r for r in data if int(r["n"])>500000 and int(r["k"])==t]
    assert len(group)==233
    print(t,{k:sum(int(r[k]) for r in group) for k in data[0] if k not in ("k","block")})
PY
~~~

The totals should match tiles-summary.csv. The pre-RLE1 output and the dependency schedule are checked on every block. The last comparison is against the independent bzip2 output. The two timed studies use the Rust parser, actual run front and final checks. They do not use the entropy export. On a Skylake-compatible host, with a permitted CPU number in CPU

~~~sh
cp matrix.rs "$d/src/main.rs"
for t in 2 3; do
  if [ "$t" = 2 ]; then
    flag=-DORACLE_STUDY
    routes=OIHJKLMRNPGQF
  else
    flag=
    routes=OCDBFAE
  fi
  mkdir "$d/$t"
  g++ -std=c++20 -O3 -march=skylake -DNDEBUG $flag -c matrix.cpp -o "$d/$t/study.o"
  ar rcs "$d/$t/libspan.a" "$d/$t/study.o"
  RUSTFLAGS="-Ctarget-cpu=skylake -Lnative=$d/$t" \
    cargo build --release --manifest-path "$d/Cargo.toml"
  taskset -c "$CPU" "$d/target/release/observation" \
    "$WIKI" "$d/plain" 7 "$routes" >"$d/matrix$t.csv"
done
~~~

The reference raw times are in matrix2.csv and matrix3.csv. The first six fields of work after CPU time separate parsing, front, inversion, final RLE1 and CRC, small blocks, and the construction subpart of inversion. Prepare and write are the remaining measured subparts. Scratch destruction is inside the inversion timer. The grammar_bytes column is the field footprint of the first object, or just the literal bytes for oracle study cells I through R. The span_bytes column is the final program's footprint. The small blocks use the standard path in the timing harness. All comparisons cost time outside the measurements. The per-pass construction variants have no access to the decoded bytes as input.
