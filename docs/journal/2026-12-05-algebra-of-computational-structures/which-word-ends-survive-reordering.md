# Which word ends survive reordering?

**Checked.** All 233 distinct four-lane Open blocks in Wikidata defeat the following handoff. As it wires, Open appends each word to one of sixteen forward queues. The emitter can pop whichever head it likes, rename equal words, change where words end, and choose sixteen new segment cuts anywhere on the block. Even granting those choices for free, every block contains more disjoint ordering conflicts than sixteen cuts can separate. The smallest count is 302, on block 061. This result concerns whole-word delivery in Open's byte-bucket order. It earns no i9 time or DRAM credit. [Frozen question][reg] · [Per-block census][rows]

**Proved.** The obstruction can be read off the bytes. Suppose no spelling that Open wires can cover the gap after a particular byte in its interior. Every exact spelling of that part of the output must finish a word there. Open wires words ending in a low byte before words ending in a high byte. If the bytes at seventeen such unavoidable ends decrease strictly within a fragment, each needs a different queue. This observation uses neither the original word boundaries nor the identity of any retained row. [Wiring][wire] · [Spellings][spell] · [Independent checker][small]

## What is allowed to change

**Cited.** The starting master is `e367235ce4306a2a5c1287b46372e7c82e4897b2`. The incoming-word theorem recovers a retained row's exact successor. Its index needs 8.10 sibling-end comparisons per transition on Wikidata. An earlier occurrence-queue theorem recovers a word's last byte as the byte selecting its queue at the destination. The November permutation-pattern census already counted decreasing subsequences of the successor permutation. Here the ordered objects are byte positions that survive even when the emitter forgets the successors, the code IDs and the factorization. [Incoming words][incoming] · [Occurrence queues][queues] · [Permutation-pattern census][patterns] · [Prior constructor STOP][stops]

**Proved.** Let a forward return from retained row x to y spell q. Its final step emits L[y], so the key of that word is its last byte. In production the endpoint code appends bucket byte a to each excursion, including the literal case. The forward wire exhausts that bucket's bands before starting the next a. Consequently every subsequence pushed into one FIFO has nondecreasing keys. Within-bucket order can be discarded entirely for this test. The four lanes in the shipped decoder follow addresses independently. A bound on FIFO delivery applies when those address lookups are removed. [Band byte][spell] · [Word suffix][expand] · [Wire loop][wire] · [Shipped lanes][lanes]

**Proved.** Let T be one cyclic lap of pre-RLE1 bytes, of length n, and D the distinct byte strings on its block's wired returns. For the relaxed consumer grant all one-byte literals, unlimited reuse of words, arbitrary synonyms, arbitrary queue assignment and scheduling, and independently writable contiguous fragments. Each fragment grows by appending bytes in forward order. Each FIFO item spells one complete word and is consumed in its queue's insertion order. The oracle may steer or time pops for free. It cannot emit arbitrary bytes independently of those pops. Single literals are already in Open's expansion table. Granting extra literal *occurrences* makes the test easier. [Literal table][literals] · [Registration][reg]

**Proved.** When every admissible word has length at most n, the following operation finds exactly the gaps common to **all** circular factorizations over D and the literals. For each position keep only the longest matching word ending there and mark its strict interior gaps, wrapping around the end of T. Return the unmarked gaps. All shorter suffix matches are covered by the longest. An unmarked gap cannot lie inside any legal token. Conversely, use any occurrence that straddles a marked gap and cover the complementary arc with literals. This gives a legal circular factorization that avoids that gap. The converse is per gap. There need not be one factorization avoiding every individually movable gap at once. The necessity survives restoring the actual finite supply of words. [Circular matcher][census] · [All-rotation check][small]

**Checked.** Take the last column `100020`, retained absolute rows {0,1,2,4,5}, and mark 1. The native reading is `0|00|2|1|0`. Interchanging the first two tokens gives `00|0|2|1|0`, with identical text and inventory. On a line the compulsory ends occur after byte positions 3, 4, 5 and 6. With a free origin they occur only after 3, 4 and 5. The rotation `00|0|0|2|1` starts at the last zero and straddles the old seam using the same inventory. The internal bytes 2 and 1 still force two different queues whenever emitted in this order in one fragment. Counting the final zero would give a spurious third compulsory circular end. This is a first-return example below the production size gate. [Executable witness][small]

## How many times must order be recovered?

**Proved.** In any one fragment a strictly decreasing subsequence of d compulsory terminal bytes occupies at least d queues. Other fragments may drain the same queues between its pops. Projecting onto just this fragment preserves FIFO order. To find disjoint obstructions for k queues, close a window as soon as it contains a descending subsequence of length k+1, then start again. One new cut can separate the selected terminals of at most one disjoint window. Hence W such windows on the circle require at least W cuts if every resulting fragment must use only k queues. An exception mechanism that independently supplies individual end tokens needs at least one exceptional token in each surviving window. A different word vocabulary requires recomputing the gaps. [Count implementation][census]

**Checked.** The frozen census visited every recovered input block, matched the previous 233 admitted block identities, word counts, lap lengths and retained counts, and matched every byte of each marked lap to the independently decoded and re-encoded pre-RLE1 reference. All admitted laps were full. The screen took four repetitions as the x4 workload. The two x1 columns use distinct blocks in filename order under identical frozen rules. [Corpus windows][windows] · [CRC-checked recovery][prep] · [Prior ledger][prior] · [Checker][census] · [Totals][totals]

| Checked quantity | First 117 | Remaining 116 | Distinct input | x4 occurrences |
|---|---:|---:|---:|---:|
| Native Open ends | 13,042,101 | 13,525,480 | 26,567,581 | 106,270,324 |
| Compulsory ends with free refactorization | 8,836,211 | 8,957,833 | 17,794,044 | 71,176,176 |
| Anchor segments | 1,872 | 1,856 | 3,728 | 14,912 |
| Segments requiring at least 5 queues | 1,870 | 1,851 | 3,721 | 14,884 |
| Segments requiring at least 17 queues | 1,811 | 1,796 | 3,607 | 14,428 |
| Disjoint witnesses against 4 queues | 665,643 | 673,850 | 1,339,493 | 5,357,972 |
| Disjoint witnesses against 16 queues | 53,693 | 55,274 | 108,967 | 435,868 |

**Checked.** With the native boundaries the maximum terminal-byte width is 77. After free refactorization a segment still certifies width 75. Across the distinct blocks, 66.98% of native ends remain individually compulsory. Even allowing sixteen **new** cuts per block leaves at least 420,956 disjoint witnesses against sixteen queues per x4 decode (435,868 minus 14,912). A proposal retaining this vocabulary with a separately delivered token at each exception has that many exceptional ends to account for. A single instruction may cover many ends. [Per-block rows][rows] · [Totals][totals]

**Proved.** A second certificate survives choosing a different byte-bucket order. Take t successive disjoint windows, each containing all the same t distinct compulsory terminal bytes. For any common ordering of the producer's byte buckets, choose the t bytes in its descending order, one in each successive window. They require t queues. The common order can be chosen separately for every block. [Fixed byte sets and test][reg] · [Window counter][census]

**Checked.** The five fixed ASCII digits `01234` give 58,074 disjoint groups on the distinct input. All 233 blocks have more than sixteen such groups. The seventeen fixed bytes `-0123456789abcdef` give 3,985 groups. At least one occurs on 232 blocks. **81 blocks** have more than sixteen groups, so even simultaneously permuting the buckets and moving all sixteen cuts cannot rescue sixteen queues on those blocks. The other 152 blocks remain undecided by this joint test. [Counts by block][rows] · [Split totals][totals]

**Proved corollary after the census.** Even four queues each visiting the byte classes in its *own* order, once per class, cannot serve sixteen freely placed fragments on these blocks. Within a complete five-digit window, at least one of four queues must switch digits among the chosen pops. Disjoint windows in one fragment charge distinct switches in its projected queue readings. Without revisiting a digit, each queue has at most four switches among the five digits. Thus sixteen fragments can contain at most 16 × 4 × 4 = 256 intact windows, and their cuts can split at most sixteen others. **Checked.** The smallest frozen five-digit window count was 711, on block 231, exceeding 272. The corollary was derived after seeing the counts and uses the registered alphabet. A switch in a projected reading is a combinatorial event, with no assigned machine cost. [Five-digit windows by block][rows]

## What this buys a decoder designer

**Checked.** Re-scoring both pinned i9 archives from their 36 raw rows reproduced each archive's score and outcome. With scanning, Open construction and MTF/RLE2 ideal, supplied codes and order, and the unread copy skipped, the arm took 64.74 ms and 1.097 GB of median controller traffic per decode. In the restored-MTF run the supplied-code arm took 82.75 ms and 1.298 GB (10 of 12 rounds at or below 83.88 ms). Its ideal-MTF partner took 63.03 ms and 1.059 GB. The same-run control with ideal scan and construction took 107.49 ms and 1.807 GB, including a scratch copy that the supplied arm omits. The 1.13 ms difference between 82.75 and the threshold is conditional on that whole delivery. The pinned production reference of 174.9 ms has different placement from these unpinned 10T/8W screens. [Decoder contract][decoder] · [Capability contract][cap] · [No-copy scorer][ns] · [No-copy archive][nb] · [Restored-MTF scorer][ms] · [Restored-MTF archive][mb]

**Checked cost.** This checker uses the decoded lap, dense FL, the block dictionary, a pattern matcher and the segment cuts as offline evidence. It adds zero representation bytes to the decoder. For comparison the existing crossing recorder streams 425,081,296 logical bytes of u32 codes per x4 decode, in addition to its headers. With the same u32 per end convention, separately recording just the 420,956 unavoidable exceptions would occupy **at least 1,683,824 logical bytes** before positions, steering, queue payloads or headers. This conditional arithmetic supplies neither a constructor nor a saving. The DRAM-byte delta per decode and wall-time delta for a changed handoff are **unmeasured**. A compact formula or a new spelling that covers several windows has a different accounting. [Crossing recorder][rec] · [Existing extent audit][incoming] · [Registered controller measurement][ms]

**Proved handoff.** A constructor proposing wider spellings can run the circular matcher on the union of its vocabulary and D. Any surviving disjoint witnesses still constrain queues **if** the new words obey the same terminal-key production order. Vanishing witnesses permit the supplied-delivery test. They do not suffice to construct a valid schedule. The producer still owes the wider words or the information for revisiting a bucket from facts encountered during wiring. This gives a specific reason to change which words are produced, how often a byte class may be visited, or what the consumer can synthesize independently. It gives no reason to time the exact few-queue implementation refuted here. [Matcher][census] · [Registration][reg] · [Atlas budget][atlas]

**Cited scope.** All proofs concern whole forward words and pre-RLE1 bytes. Direct final-byte synthesis, splitting FIFO items or visiting a class in several phases changes the contract. Short or multiple cycles require the decoder's marked-cycle length, bounded repetition/truncation and fallback. On a one-lap circular test a word longer than that lap cannot be a token in its factorization. The toy checks cover that distinction. The implementation in this contribution runs only as a checker. Production's input validation, RLE1 processing and CRC checks continue to determine output and errors. [Lane/fallback code][lanes] · [Block checks][block] · [RLE1][rle] · [Small checker][small]

## Reproduction

**Checked.** On all nonempty sections of binary columns through length six and ternary columns through length five, the independent Python checker compared 37,869 marked laps (31,008 shorter than the column) and 72,705 retained-ending prefixes. It enumerated cuts and all rotations, and checked 1,176 attainable output cases by direct FIFO simulation. The C++ corpus ledger was reproduced byte for byte under a second build. Its SHA-256 is `b367711d1ab3406a432acf1dcfdeae0b9da348cbcd7a7bff101db5ab8be1bd5d`. The following commands run from the root of the result checkout with the pinned windows available. [Independent checker][small] · [Corpus checker][census] · [Aggregator][sum] · [Pinned windows][windows]

```sh
j=docs/journal/2026-12-05-algebra-of-computational-structures
w=$(mktemp -d)
git fetch origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$w"
python3 "$j/assembly-checks/assembly_open_prepare.py" "$w/windows/wikidata-20261019" "$w/blocks"
python3 "$j/wiring-order/check_terminal_order.py"
c++ -O2 -std=c++17 -Dmain=assembly_census_entry -c "$j/assembly-checks/assembly_open_census.cpp" -o "$w/column.o"
c++ -O2 -std=c++17 "$j/wiring-order/forced_cut_census.cpp" "$w/column.o" -o "$w/census"
"$w/census" "$j/return-word-routing/open-word-counts.tsv" "$w/blocks" > "$w/rows.tsv"
cmp "$w/rows.tsv" "$j/wiring-order/by-block.tsv"
python3 "$j/wiring-order/summary.py" "$w/rows.tsv" > "$w/totals.tsv"
cmp "$w/totals.tsv" "$j/wiring-order/summary.tsv"
```

[reg]: https://github.com/lmmx/mibz2/blob/88005da4f70b64551c656cf0e7cdbc8a439bdeb4/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/registration.md
[wire]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/open.rs#L905-L936
[spell]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/open/endpoint.rs#L810-L839
[expand]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/open/endpoint.rs#L461-L480
[small]: https://github.com/lmmx/mibz2/blob/fd28b26be229b7839794eb2151414686c450882d/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/check_terminal_order.py
[incoming]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md
[queues]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/docs/journal/2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md
[patterns]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/docs/journal/2026-11-24-algorithm-level/permutation-patterns/results.md
[stops]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/frontier/dead-ends.tsv#L20
[lanes]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/open/lanes.rs#L323-L522
[literals]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/open.rs#L1448-L1464
[census]: https://github.com/lmmx/mibz2/blob/fd28b26be229b7839794eb2151414686c450882d/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/forced_cut_census.cpp
[rows]: https://github.com/lmmx/mibz2/blob/fd28b26be229b7839794eb2151414686c450882d/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/by-block.tsv
[totals]: https://github.com/lmmx/mibz2/blob/fd28b26be229b7839794eb2151414686c450882d/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/summary.tsv
[windows]: https://github.com/lmmx/mibz2/blob/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019/wikidata.json
[prep]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
[prior]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open-word-counts.tsv
[decoder]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/frontier/DECODER.md
[cap]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/frontier/CAPABILITIES.md
[ns]: https://github.com/lmmx/mibz2/blob/c0c818ef26abda1825932a4ae88216f0450e3599/research/composition-probes/oracle-crossing-composition/nocopy/physical.py
[ms]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/research/composition-probes/oracle-crossing-composition/mreal/physical.py
[nb]: https://github.com/lmmx/mibz2/blob/fb885c80e0ba51c38d563f352c4223b1b26b61b2/oracle-crossing-nocopy/run-20261207T011001Z.tar.gz
[mb]: https://github.com/lmmx/mibz2/blob/fb885c80e0ba51c38d563f352c4223b1b26b61b2/oracle-crossing-mreal/run-20261207T013247Z.tar.gz
[rec]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/src/open/lanes/crossing.rs#L59-L135
[atlas]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/frontier/atlas/README.md
[block]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/lib.rs#L692-L755
[rle]: https://github.com/lmmx/mibz2/blob/e367235ce4306a2a5c1287b46372e7c82e4897b2/src/rle.rs
[sum]: https://github.com/lmmx/mibz2/blob/fd28b26be229b7839794eb2151414686c450882d/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/summary.py
