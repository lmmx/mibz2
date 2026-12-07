# Recovering Open’s return map from the word arriving at each row

**Proved.** Retain any nonempty set of rows of a finite BWT column. Write the byte word of each first return at its **destination**, in the inherited row order. This one column of words determines the entire first-return permutation in retained-row coordinates, even when the set is disconnected, distinct rotations tie, or several cycles meet it. The local rank of a retained mark selects where to begin emission. For Open, the final wiring already encounters each of these words together with its destination. The theorem takes just the arriving words indexed by retained rank. [Proof checker][toy] · [Open wiring][open]

**Checked.** A random-access index for the same operation recovered every word, successor and lane-anchor arrival on the 26,567,581 Open edges in the distinct Wikidata input. It takes **72,194,766 bytes**, against **106,270,324 bytes** of ordinary edges. The smaller image still takes **8.10 sibling-end comparisons per transition**, before mask ranking and the final destination lookup. That is the obstruction for this implementation. No i9 wall time or DRAM saving has been measured for it. [Index][index] · [Per-block counts][counts]

## What the workstation established

**Cited.** The starting `master` was `f842fa96a5f02583b28dd500013cac532378ccfd`. The destination is 838,800,784 decoded bytes in about 83.88 ms. For the 174.9 ms pinned reference, arithmetic gives roughly 40% scanner and 43% worker-service reductions under the existing decomposition. The model reader marked the broader matrix stale at entry. The two newer screens below concern only their frozen unpinned 10-thread, eight-worker cell. [Decoder contract][decoder] · [Capability contract][cap] · [Model protocol][model] · [Validated model record][modelreceipt]

**Checked.** Fetched the evidence branch at `75ba33ed05a36d77f721cda6d3108d4a058cabc9`. Re-scoring each archive with its own pinned scorer reproduced both `score.json` and `outcome.txt` byte for byte. The independent checker verifies archive hashes, clean harness heads, complete rounds, output length and SHA-256 against the libbzip2 reference, arm medians and the paired composition ratio. Each timing entry is the median wall in milliseconds over twelve fresh processes. The percentage column is the first screen’s share of the gap from its own SC to 83.88 ms. [First registration][reg1] · [Second registration][reg2] · [First scorer][score1] · [Second scorer][score2] · [First archive][e1] · [Second archive][e2] · [Independent checker][receipts]

| Intervention | First screen | Gap closed | Composition screen |
|---|---:|---:|---:|
| Real default | 165.55 | | 165.03 |
| Ideal scan and Open construction (SC) | 107.50 | | 107.88 |
| SC with vendored walk | 107.05 | | 107.88 |
| SC with segment codes and order | 96.12 | 48.2% | 97.05 |
| SC with destination spans | 104.32 | 13.5% | |
| SC with both | 102.76 | 20.1% | |
| SC with ideal MTF/RLE2 (SCM) | 89.21 | 77.4% | 88.89 |
| SCM with codes and order | | | 113.14 |
| SCM with codes, order and spans | | | 119.30 |

**Checked.** No arm met the frozen crossing rule. The paired ratio for adding codes and order to SCM was 1.2134 [1.1323, 1.3003]. Two combined rounds ran in 85.74 and 87.88 ms, one in 97.95 ms and nine in 108.25–117.91 ms. The summed copy median rose from 46.29 ms in SC to 95.82 ms in the combined arm and 100.69 ms with spans. Across arms the fastest walk could accompany the slowest wall. *Within* the twelve combined rounds the Pearson correlations with wall were **0.799 for copy and 0.936 for walk**. Round position and temperature do not uniquely identify the fast rounds. These rows contain no per-worker finish times or memory-controller counts. **Conjectured.** Bandwidth contention could contribute to the slow rounds. [Raw rows][e2] · [Branch findings][findings] · [Readback][receipts]

**Checked.** The crossing store includes 233 headers of 216 B and **106,270,324 B of u32 codes**. Replaying the four repetitions streams **425,081,296 logical code bytes**. The construction handover separately copies **425,081,296 B** in each ideal decode, a read and a write of that extent. In the combined arm the successful supplied-code loop takes an empty edge slice. The original immutable edges serve its bounded fallback, and the 932 supplied blocks per decode succeeded. The timed scratch copy is therefore dispensable for the nominal semantics of that arm. Removing it changes the cache experiment. [Recorder][recorder] · [Copy site][copy] · [Consumer and fallback][crossing] · [Original handover review][review]

**Checked.** In the older floor archive at worker count 10, the median of the per-row sum of controller reads and writes was 2.968 GB for all-real and 0.924 GB for the arm with only delivery real. The median walls were 196.54 and 53.84 ms. That experiment pinned its scanner. Spending 2.968 GB in 83.88 ms would require 35.4 GB/s. Neither that arithmetic nor any image size below supplies a DRAM byte count for a crossing arm. [Floor archive][floorbundle] · [Historical regime][floor] · [Workstation memory][hw]

## What is shared when a phrase recurs?

**Proved.** On one fixed permutation, a literal instruction giving a word of exactly $k$ Open codes and an absolute resume row $a$ has a unique start, $P^{-k}(a)$. A complete first-return segment ending at a specified anchor has a unique preceding anchor as well. The journal’s two three-cycles spelling `abc` have different underlying permutations. They establish a loss of *interior* geometry when a path is replaced by its action. Within one block, the reusable part is the spelling. The address after spelling it belongs to the **occurrence**. [Path witness][pathdag] · [Four-lane contract][lanes]

**Proved.** Let $f=\mathrm{LF}^{-1}$ and let $S$ be the retained rows in increasing order. A step from $x$ emits $F[x]$. From retained rank $i$, follow at least one step to the next retained rank $R(i)$. Write $U_i$ for the nonempty bytes up to that return and $V_{R(i)}=U_i$. All equations below use ranks in $S$. The restriction of a permutation to first returns is a bijection on the section, including cycles that meet it once. Cycles missing the section contribute no words. The infinite forward readings $X_i$ are weakly ordered by row. The forward map $f$ is strictly increasing within each first-byte bucket. Applying it once per equal byte preserves the order of the exits after a shared prefix. [Stable LF on equal readings][extended] · [Equal-word exits][astra]

### Inversion of the incoming words

**Proved.** The sorted list of forward readings satisfies

$$
(X_0,\ldots,X_{m-1})=\operatorname{sort}_{j}\left(V_j X_j\right).
$$

Each incoming word prepended to its endpoint’s reading is exactly its predecessor’s reading. Each predecessor occurs once. Begin with $m$ empty strings. If the sorted prefixes $X_j[0:t]$ are known, form the first $t+1$ bytes of each $V_j X_j[0:t]$ and sort. Every $V_j$ has at least one byte, so the sorted results are exactly the next prefixes, including multiplicities. This determines the marked row’s bytes to any finite length using only $V$ and the marked local rank. [Executable table inversion][toy]

**Proved.** Exact restart addresses require one more argument when rotations tie. Put $N=\sum_j |V_j|$, the total length of the meeting cycles. Every reading’s primitive period is at most $N$. A prefix of length $2N+1$ identifies that period, its primitive necklace and its phase by the periodic-word agreement bound. Multiple copies of one primitive necklace appear in a consistent copy order at every phase under stable LF. For each necklace, queue the retained ranks at each phase in their inherited order. If the head at phase $b$ has incoming word $V_j$, its predecessor phase is $b-|V_j|$ modulo the period. The following procedure resolves the ties. [Periodic order and finite keys][extended] · [Queue implementation][toy]

1. **Proved.** Start with all selected ranks of each copy in their queues. Follow the predecessor-phase arrows of the nonempty queue heads. Their targets are nonempty because the predecessor on the same copy is still present. This finite map has a directed cycle.
2. **Proved.** Along a head arrow the copy index can only decrease or stay equal. The target queue includes the predecessor from that same copy and its head is its earliest remaining copy. Around a cycle the indices must all agree. Its heads are therefore actual consecutive selected ranks of a single copy.
3. **Proved.** On a primitive copy there is one row per phase. Its selected rows form one first-return cycle. A nonempty subset closed under predecessor must be that whole cycle. Link the predecessor heads to their endpoints and pop all these heads. Every remaining copy still has all its selected ranks. Repetition terminates and assigns the exact $R$. The outgoing word at $i$ is now $V_{R(i)}$. [Independent dense comparison][toy]

**Checked.** With last column `bbaa` and retained absolute rows $(0,1,2)$, the incoming words are $(b,ab,a)$. Breaking equal periodic keys by endpoint rank gives forward links $(1,2,0)$. The true links are $(2,1,0)$, recovered by the phase queues. The checker compares both the infinite-reading prefixes and every reconstructed edge with a dense FL walk on all nonempty sections of all binary columns through length 7 and ternary columns through length 5. That covers **30,557 sections and 95,213 starting rows**, including periodic and multicycle columns. [Checker and witnesses][toy]

**Proved.** The older disconnected witness $L=10000, S=\{0,1,3,4\}$ has source words $(0,00,0,1)$. No ordering of bare word types puts both single zeroes in one bucket. Its incoming column $(1,0,00,0)$ nevertheless determines the links by the sort above. An interval admits the earlier, much cheaper single sort by comparing $uv$ with $vu$. Arbitrary sections retain identifiability while losing that comparator. Even two retained rows can require long prefixes in the iterative algorithm. For $L=10^{n-1}$, $S=\{0,1\}$, $n\ge3$, the true links swap, yet both source prefixes look like zeroes through depth $n-2$. The table inversion is a sufficiency proof. Its straight implementation builds $m$ strings at every width through $2N+1$. [Earlier witness and interval theorem][interval] · [Finite algorithm][toy]

## Paying for one forward lookup

**Proved.** A different use of the same result is to pay for local navigation. For an exact byte word $q$, list its destinations in increasing rank. Its sources are in the same order by stability on equal words. Thus the $k$-th source spelling $q$ resumes at the $k$-th destination of $q$. The remaining question is how to obtain $(q,k)$ from a source rank. Removing shorter terminal words from a source list leaves the proper extensions ordered by their first unequal byte. At a word that occurs both as a whole word and as a proper prefix, record one bit per surviving occurrence saying **stop** or **continue**. Record no bits at other nodes. [Navigation checker][toy] · [Packed query][index]

**Proved.** Connect each distinct word to its longest proper prefix that is also a dictionary word, or to a dummy root. Sibling words first differ at a byte within both words, so their continuation populations occupy consecutive intervals in byte order after deletion of the parent’s stops. At a node, the stop rank gives the occurrence number for direct selection. A continuing index subtracts the earlier stops and selects a child by its cumulative mass. This proves a local decoder for every retained rank. The masks accelerate access to a function already determined by $V$. They depend on **expanded bytes**. A consumer that exposes raw code IDs or an interior split needs a different certificate. [Forest layout][index] · [Dictionary aliases on Wikidata][aliases]

**Checked.** A single-cycle example using Open’s actual width-16 retention rule has $L=1010^{17}$, primary 4, and retained rows $(0,1,2,4)$. Its source words are $(0,0^9 1,0,0^7 1)$. At the node for the single zero the mask is `1010`. The example is below the production four-lane admission size. It identifies an ordering obstruction inside Open’s cut rule independently of that threshold. [Checker][toy] · [Retention and admission][open] · [Lane eligibility][lanes]

**Cited.** The closest earlier operations use a wavelet trie of delimiter-ended phrases (#553), a Huffman merge tree on the same Open permutation (9.48 dependent selects per step), and a rank/select-coded column on a trigram section. In the last experiment uncheckpointed wavelet matrices lost heavily while a band-head checkpoint layout passed its warm/cold VM gate. Here the section is the existing Open set, the source decision is terminal versus extension, and $V$ alone identifies even the tie routing. The prior-attempt search included the frontier evidence reader, atlas, journals and dead-ends ledger. [Delimiter construction][phrases] · [Open permutation study][merge] · [Trigram atlas receipt][atlasprior] · [Prior-attempt rule][methods] · [Acquisition criterion][essence]

### Wikidata census

**Checked.** The census recovered all 431 blocks from the pinned windows and verified their libbzip2 CRCs and the x1 compressed corpus SHA-256. It rebuilt the original last column, applied the width and mark rules and compared the marked lap to independently decoded bytes re-encoded to pre-RLE1 form. All 233 admitted Open blocks in this corpus had a full primary lap. Each packed query matched the independently reconstructed spelling, retained destination and arrival tag for the existing sixteen lane anchors. There were 117 first-half blocks with 13,042,101 transitions and 116 second-half blocks with 13,525,480. This is a census of fixed representations on the full input. Neither half served as an unseen timing test. [Input manifest][manifest] · [Pinned windows][windows] · [Preparation][prep] · [Independent column reader][column] · [Census][census] · [Rows][counts]

**Checked.** The first numeric column below sums distinct block-local images. The second gives four copies’ worth of serialized extents. The recorder deduplicates the source blocks. These columns are neither fourfold resident memory nor observed bytes fetched by a traversal. The existing spellings, `inline16`, lengths, output and worker buffers are common and excluded. A packed index *replaces* forward edges on eligible blocks. [Byte accounting and queries][index] · [Per-block ledger][counts] · [Crossing store][recorder]

| Quantity | Distinct input (B) | Extent ×4 (B) |
|---|---:|---:|
| Existing four-byte edges | 106,270,324 | 425,081,296 |
| Incoming column alone, fixed width per block | 33,589,458 | 134,357,832 |
| Source stop masks, individually byte padded | 4,819,347 | 19,277,388 |
| Incoming column and masks without query indexes | 38,408,805 | 153,635,220 |
| Complete forward-query image, including anchor flags | **72,194,766** | **288,779,064** |

**Checked.** The complete index uses 60,757,592 B of destination postings (packed ranks plus one arrival bit), 5,776,708 B for the prefix forest and emission IDs, 4,819,347 B of masks, 834,828 B of rank checkpoints and 6,291 B of headers and safe end padding. The postings replace the raw incoming column. One block image ranges from 157,236 to 627,298 B. A flat array packing just a canonical word ID, destination and anchor flag at each block’s minimum fixed widths would already take 94,346,944 B before metadata, mapping or guards. [Layout][index] · [Widths and counts][counts]

**Checked.** The layout still takes all 106,270,324 Open transitions on x4. Over x4 the reference made 860,663,384 sibling-end comparisons, 153,029,788 mask-rank queries, 2,179,649,488 preceding mask-byte visits for popcount and 106,270,324 posting lookups. The sibling fields alone represent 3,442,653,536 logical bytes before cache reuse. Together with the preceding mask bytes these two operations reference 5,622,303,024 B. The smaller image has purchased extra dependent decisions. These are reference-algorithm counts, including repeated uses of hot data. **Additional or removed DRAM bytes per decode and wall saving are both unmeasured.** [Instrumented query][index] · [Counts][counts]

**Proved and checked.** One part of a mask can be inferred cheaply in information terms. At a terminal prefix $q$, order the population by the next byte $c$. For a continuation that byte is in its spelling. For a stop it is the first byte at its destination. The latter first-column bytes are recoverable by sorting the histogram of first bytes of the incoming words. Only $(q,c)$ groups containing both cases need a bitvector. The census counted 128,071 mixed groups occupying 2,964,886 padded B on x1, against 4,819,347 B for all terminal masks. Restoring every original mask matched on every block. Group indexing and construction would cost extra. The packed-image row above uses the original masks. [Grouping test][census] · [Per-block counts][counts]

## What a producer would owe

**Checked in source.** During forward wiring, every event is already of the form “write code $w$ and target $j$ at source $i$.” These events suffice to assign $U_i=w$ and $V_j=w$ without following successors. The records-order variant advances $j$ through a span. The shipped queued variant groups writes by byte band and retrieves targets from its queues. A pre-wire producer must pay for that gather or for a different pass over the records. The code-to-spelling mapping is already available here. Equal spellings can have different production IDs, so canonicalisation needs real byte comparisons and an ID mapping. The packed node can carry a representative production ID in its emission field. [Wiring and records-order variant][open] · [Queue reader][outq] · [Alias census][aliases] · [Information-retention audit][retention]

**Proved.** A simple paid construction schedule would count canonical types, scatter both row-indexed columns from wiring events, scan sources to fill masks and checkpoints, then scan destinations to fill postings. It can omit the ordinary edge writes if those edges are never needed for recovery, or pay to retain or reconstruct them when falling back. The work includes canonical naming, temporary arrays, prefix-tree construction, order conversion and retirement. The corpus checker instead walked an independently recovered FL permutation to obtain ground truth. That walk earns no producer credit. This construction argument applies to **one native Open return**. A phrase spanning several Open edges has to establish its own endpoints and spelling before the same theorem can be applied. [Reference builder][index] · [Oracle extraction][census] · [Producer/consumer accounting][accounting]

**Proved, conditional on integration.** On admitted blocks equality of spelling and resume rank at every step preserves all lane segments, their endpoints and their byte strings. Retaining the existing bounded step/byte counts and stitch, marked-cycle repeat/truncate, RLE1 and independently computed block/stream CRC checks therefore preserves the logical result. A production adapter must retain the exact non-Open, wide, refused and invalid-input paths, including emitted prefix and error behaviour. These checkers exercise extracted permutations and valid corpus blocks. A full decoder or malformed-stream adapter has not been tested here. [Lane guards][lanes] · [Worker dispatch and CRC][lib] · [Current bounded fallback][crossing]

## The next physical comparison

**Conjectured, with a prospective decision rule.** A substantial part of the composition reversal may come from the copy that the supplied-code arm cannot read. Before spending an i9 run on a prefix index with eight search probes per transition, test that explanation at its one changed operation. Use three children in each paired round. Run original SCM, original SCM-with-codes, and SCM-with-codes omitting the scratch copy. In the last child preserve allocation, length growth, initialization and both resident stores exactly as in SCM-with-codes. Remove the copy and its black box, keep the allocation live and report actual copied bytes as zero. Preserve the immutable fallback. Compare the copy and its cache-warming effect at matched allocation. [Exact copy site][copy] · [Paired harness][reg2] · [Floor’s cold-store result][floor]

**Conjectured, protocol.** Freeze one attempt with twelve complete paired rounds, shuffling the three arms using the registered per-round seed (20261207 + round). Run at the original i9/build/corpus/10T-unpinned-8W plan, based on the composition harness commit. Each fresh child gets a record pass, a timed sink decode and an independent hashed check. Pin and record the instrumented child before the run. Use the registration’s output, temperature and plan guards and its vendored-control parity check in a preflight, with no measured-row rejection or extension. Require zero bad/missing/replayed-fallback blocks, 932 successful Open replays and the exact copy-byte counters. Record worker finish offsets and RSS. Enable controller reads and writes **only around the timed decode**, retain raw counts, enabled times and matched idle rates, and publish idle-corrected read, write and total B/decode and paired deltas beside wall. Missing counts, wrong units, multiplexing, wrong pin, output, plan or fallback invalidate the comparison. Full malformed-fixture output/error parity precedes timing. [Prior guards and environment][reg2] · [Timed counter handshake][fifo] · [Controller units and idle controls][imc]

**Conjectured, decision.** A paired 95% log-ratio interval for no-copy/copied wholly below 1 and a paired 95% interval for total DRAM-byte differences wholly below zero would implicate this delivery in both effects. Wall improvement without a resolved traffic drop supports a handover effect but leaves its mechanism open. Bytes down with wall flat or worse earns no constructor budget. If neither improves, close this copy-only rescue. Report crossing separately against the *in-run* SCM using median ≤83.88 ms, at least 8/12 rounds at target, and upper paired wall ratio below 1. An oracle crossing would price a delivery, never a real source for the code tape. [Composition rules][reg2] · [Lead 7][brief]

**Conjectured, budget for this representation.** To value the word index itself, its decisive pair is a borrowed immutable packed-edge SCM control and the indexed SCM, with identical spellings, real downstream handling, cache protocol and anchor-arrival convention. Charge every query and measure the same DRAM and wall deltas. Pre-tag both recorded products outside the clock. If fallback is needed, charge recovery of the untagged edges and use the existing bounded emitter. A crossing with lower traffic earns an investigation of paid wiring. For matched local constructor and consumer times the atlas budget is $C_{\max}=C_0+E_0-E-g$. In the coupled decoder, even a positive paired saving requires a fresh paid end-to-end comparison, including the scanner and guards. **No budget for a new constructor has been measured here.** [Atlas rule][atlas] · [Model conditions][model] · [Delivery brief][brief]

## Reproduction

**Checked.** From a checkout containing the companion commit, the commands below reproduce the receipt readback, finite check and per-block integer census. The last TSV field uses the system math library for a descriptive log-binomial sum. Its final decimals may vary by platform. The integer fields and the packed queries decide the comparisons. [Receipt checker][receipts] · [Finite checker][toy] · [Census program][census] · [Per-block results][counts]

```sh
J=docs/journal/2026-12-05-algebra-of-computational-structures
W=$(mktemp -d)
git fetch origin evidence
python3 "$J/return-word-routing/check_crossing_receipts.py"
python3 "$J/return-word-routing/check_return_words.py"
git fetch --depth=1 origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive FETCH_HEAD windows/wikidata-20261019 | tar -x -C "$W"
python3 "$J/assembly-checks/assembly_open_prepare.py" "$W/windows/wikidata-20261019" "$W/blocks"
c++ -O2 -std=c++17 -c "$J/assembly-checks/assembly_open_census.cpp" -o "$W/assembly.o"
objcopy --redefine-sym main=assembly_census_entry "$W/assembly.o"
c++ -O2 -std=c++17 "$J/return-word-routing/open_word_counts.cpp" "$W/assembly.o" -o "$W/count"
"$W/count" "$W"/blocks/*.block > "$W/counts.tsv"
cmp "$W/counts.tsv" "$J/return-word-routing/open-word-counts.tsv"
```

[toy]: https://github.com/lmmx/mibz2/blob/f9685dc7833ffe8dccbf22a7975fe3edc3b27e7d/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/check_return_words.py
[receipts]: https://github.com/lmmx/mibz2/blob/f9685dc7833ffe8dccbf22a7975fe3edc3b27e7d/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/check_crossing_receipts.py
[index]: https://github.com/lmmx/mibz2/blob/f9685dc7833ffe8dccbf22a7975fe3edc3b27e7d/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open_word_routing.hpp
[census]: https://github.com/lmmx/mibz2/blob/f9685dc7833ffe8dccbf22a7975fe3edc3b27e7d/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open_word_counts.cpp
[counts]: https://github.com/lmmx/mibz2/blob/f9685dc7833ffe8dccbf22a7975fe3edc3b27e7d/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open-word-counts.tsv
[open]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/src/open.rs
[outq]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/src/open/outq.rs
[lanes]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/src/open/lanes.rs
[lib]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/src/lib.rs
[manifest]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/bench/wikidata.json
[windows]: https://github.com/lmmx/mibz2/blob/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019/wikidata.json
[prep]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
[column]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_census.cpp
[retention]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/research/composition-probes/information-retention-audit/README.md
[pathdag]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/atlas/products/2026-12-02-step-split-path-dag.md
[reg1]: https://github.com/lmmx/mibz2/blob/8133626c253d0b32cdc62bd5198ac1dad9248b5c/research/composition-probes/oracle-crossing-2x2/README.md
[reg2]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/research/composition-probes/oracle-crossing-composition/README.md
[findings]: https://github.com/lmmx/mibz2/blob/0053f216b427a1a964d982296bab33a68b71f0fc/research/composition-probes/oracle-crossing-composition/findings.tsv
[e1]: https://github.com/lmmx/mibz2/blob/75ba33ed05a36d77f721cda6d3108d4a058cabc9/oracle-crossing-2x2/run-20261206T231245Z.tar.gz
[e2]: https://github.com/lmmx/mibz2/blob/75ba33ed05a36d77f721cda6d3108d4a058cabc9/oracle-crossing-composition/run-20261207T000427Z.tar.gz
[floorbundle]: https://github.com/lmmx/mibz2/blob/75ba33ed05a36d77f721cda6d3108d4a058cabc9/zero-copy-floor/run-20261126T112751Z.tar.gz
[copy]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/src/open.rs#L710-L749
[crossing]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/src/open/lanes/crossing.rs#L139-L204
[recorder]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/src/ideal/crossing.rs
[review]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-24-algorithm-level/ideal-parts/reviews/2026-12-02-renewal-s5-raw-control-review.md
[extended]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-12-05-algebra-of-computational-structures/extended-derived-bwts-and-the-primary-index.md
[astra]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-18-astra-c-output-first.md
[interval]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md
[aliases]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/research/explorations/knuth-dictionary-canonicity/README.md
[phrases]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-18-astra-investigation-1.md
[merge]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-24-algorithm-level/permutation-patterns/results.md
[atlasprior]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/atlas/products/2026-12-06-derived-column-routing.md
[methods]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-12-05-algebra-of-computational-structures/methods-toolkit.md
[decoder]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/DECODER.md
[cap]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/CAPABILITIES.md
[model]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/MODEL.md
[modelreceipt]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/model/receipt.json
[floor]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/report.txt
[hw]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-10-28-workstation-scaling.md
[accounting]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-20-producer-consumer-cost.md
[fifo]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/research/ideal-screen/README.md
[imc]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/bench/imc.py
[brief]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/claims/decoder-composition.toml
[atlas]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/frontier/atlas/README.md
[score1]: https://github.com/lmmx/mibz2/blob/8133626c253d0b32cdc62bd5198ac1dad9248b5c/research/composition-probes/oracle-crossing-2x2/physical.py
[score2]: https://github.com/lmmx/mibz2/blob/dddc58079811cdf6008d23214ae8abe567510654/research/composition-probes/oracle-crossing-composition/physical.py
[essence]: https://github.com/lmmx/mibz2/blob/f842fa96a5f02583b28dd500013cac532378ccfd/docs/journal/2026-11-24-algorithm-level/essence.md
