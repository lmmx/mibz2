# Every word end can move and the queues can still fail

**Checked on Wikidata.** Prepending the source row's byte to each Open return erases every one of the 17,794,044 compulsory ends on the 233 distinct Open blocks. Giving the emitter all block bigrams does the same. In both cases the original checker loses all 108,967 of its disjoint sixteen-queue conflicts. An emitter still has to choose *one* factorization. With both alphabets and every intermediate rule of Open's elimination available together, **all 233 blocks still require more than sixteen cuts** to separate the certified order conflicts. The fewest disjoint conflicts are 22 on each of blocks 047 and 061. The obstruction concerns ascending final-byte order and sixteen append-only queues, even with sixteen fresh segment cuts, unlimited word reuse and free steering. [Original proof][old] · [Per-block counts][rows] · [Simultaneous parses][whole]

## The words the producer can supply

**Cited pins.** Master at entry was `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b`. The evidence head was `3c0323160559498036b52b31065366d5289736ce`. The twelve input windows are pinned at `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. The first registration fixes the vocabulary, the independent comparisons, and the decision for both an individual gap and a pair of gaps. x4 counts four visits to each admitted block. [Registration][reg] · [Input manifest][input] · [Measurement contract][contract] · [Research contract][cap]

**Proved — a wider word at the original wire event.** Write x for a retained source row and q for its ordinary forward return word. Arriving at x emitted L[x]. The next bytes spell q. Consequently L[x]q occurs across precisely that native boundary and has the same final byte as q. The run visitor already receives the byte c and the entire retained rank span to which it belongs. Save c there. Later, for each band, read that span alongside its code. Despite its name, `Band.dst()` addresses the slice of **source** edges into which the queued destinations are written. The saved source bytes are contiguous within a band. Successive bands can address nonadjacent slices. This obtains the widened words in q's actual wiring order without a successor lookup, a pre-RLE1 text, or a pass over completed edges. It supplies no segment assignment. [First pass][first] · [Endpoint bands][band] · [Forward wire][wire] · [Producer checker][producer]

**Proved — two other alphabets.** The endpoint grammar contributes G, all distinct spellings of nonempty joins, including temporary powers and rules that never receive their own wired code. Short rules carry their bytes inline. Long rules carry two earlier child handles and a length. For a second alphabet, intersect last-column runs with first-column byte buckets. At row r, L[r] arrived and F[r] goes out, so L[r]F[r] is a bigram. The first-column cursor increases monotonically. Its at most 255 extra bucket boundaries can ride the existing run sweep if Open borrows the counts already held in `Runs`. The ordinary Open entry takes only records. The census grants the routing and within-bucket merge of these auxiliary words for free. [Rule creation][rulesrc] · [Finishing a word][expand] · [Counts][hist] · [Open input][adapter] · [Run intersection theorem][bigrams]

**Checked acquisition.** A disposable build of pinned Open recorded each retained source span, each nonempty join and each forward band. It asserted the bucket order and the terminal byte of every code. All 431 recovered blocks decoded byte for byte against the CRC-checked reference. Exactly the expected 233 produced inventories. For each admitted block an independent dense FL lap checked every pre-RLE1 byte, every widened spelling **with multiplicity**, the original dictionary size, the 16 anchors, and the row-bigram alphabet. Reading the four-u32 rule records independently after elimination, before memoization, matched the join-hook expansions. Rebuilding the inventories reproduced every byte of all 699 files. Only the checkers use the lap to establish ground truth. [Production hooks][producer] · [Disposable build][collect] · [Independent lap][lap] · [Block preparation][prep]

**Cited prior operations.** The incoming-word theorem prices successor recovery from a retained-row dictionary. The earlier run-intersection study constructs routed two-literal macros. A second Open contraction joins actual successors and pays for its own acquisition. Here the run intersection supplies only byte names, the source extension uses a byte from an existing span, and the grammar is the first elimination's own. The question is whether even ideal availability lets the emitter use those words in FIFO order. [Incoming words][incoming] · [Two-literal join][runpairs] · [Second contraction][second] · [Earlier STOP][stop]

## Which ends and conflicts disappear?

**Proved.** For each gap g on the circular marked lap, let g follow byte T[g−1], with g=n the primary seam. The original checker's longest matching word at each end marks exactly the interiors reachable with that vocabulary. A gap with no mark is compulsory. With literals, any *one* marked gap can be avoided by using a straddling occurrence and covering the complement with literals. When a gap is inside a native word, that word already covers it. At a native boundary the next return's source extension covers it. Each admitted lap has multiple returns, so these witnesses fit on one lap. Equally, its two adjacent bytes occur in the row-bigram alphabet. Thus **no individual compulsory end remains** for either extension family, even at the primary seam. A grammar word can also cross an old gap at a different occurrence from the one where it was built. Testing its occurrence only inside its parent word would miss that effect. [Original matcher][matcher] · [Return inventories and combined masks][census]

**Checked counts.** All entries below summarize the 233 distinct blocks. “Old windows lost” counts the original disjoint intervals that no longer contain seventeen strictly descending *compulsory* terminal bytes. “New window count” runs the original greedy counter again on the enlarged vocabulary. These columns answer different questions. Losing a single-gap witness leaves the queue feasibility of that interval open. [Per-block ledger][rows] · [First 117, remaining 116 and x4][totals]

| Additions to native words and literals | Old ends bridged | Compulsory ends remaining | Old windows lost / 108,967 | New window count |
|---|---:|---:|---:|---:|
| None | 0 | 17,794,044 | 0 | 108,967 |
| Endpoint grammar G | 3,995,169 | 13,798,875 | 96,357 | 83,271 |
| Source byte + return | 17,794,044 | 0 | 108,967 | 0 |
| Row bigrams | 17,794,044 | 0 | 108,967 | 0 |
| All three | 17,794,044 | 0 | 108,967 | 0 |

**Checked positions.** The exact 13,798,875 residual gaps for G are the set bits of its circular gap mask. Optional checker output names each mask by block and arm, and byte g−1 identifies gap g. For any such gap no native or grammar spelling anywhere on that lap matches across it. G alone still fails on all 233 blocks, with at least 226 newly packed windows in every block. The original ledger was independently reproduced byte for byte, including its separate permutation-of-buckets control (81 blocks) and its 420,956 x4 surviving fixed-order witnesses. The present experiment keeps bucket order fixed throughout. [Mask output][census] · [New totals][totals] · [Original totals][oldtot]

## Certifying a conflict without a fixed end

**Proved — two possible ends.** Start with a compulsory gap g for native words plus G. If a word L[x]q straddles g anywhere after its first interior gap, its native suffix q also straddles g at that occurrence. This contradicts compulsion. A bigram has only one interior gap. Consequently every parse over the full union ends a token at **g−1 or g**. The two possible terminal bytes lie in the closed range between T[g−2] and T[g−1]. Seventeen disjoint pairs whose ranges strictly decrease force seventeen distinct FIFO queues in any intact fragment. Ties provide no descent. One freely chosen cut can split at most one of the disjoint witness windows. This argument applies to every addition of one byte on the left of a native word, even if more prefixes are supplied. [Pair counter][pair] · [Exhaustive tests][pairtest]

**Proved example.** Take a lap of 34 distinct byte values in strictly decreasing order, all rows retained. Its native tokens are literals. Every gap can be moved using its cyclic bigram. In the marked reading every pair of consecutive terminal positions contains a word end because a token has length at most two. The seventeen disjoint pairs force seventeen decreasing terminal keys in that reading. This is a one-fragment example below production admission. The corpus tests make the cuts free. [Circular parse definitions][reg] · [Pair theorem above][pair]

**Checked.** Pair witnesses rule out sixteen fresh cuts on 226 blocks for the source extensions alone and 226 for the row bigrams alone. For the full union, 5,279 disjoint windows rule out the cuts on 176 blocks, leaving at least 1,652 witnesses per distinct input, or 6,608 on x4, after deducting cuts within each block. These certificates extend across longer text intervals. The two-gap checker finds none entirely within the original short greedy windows. It passed 555,390 brute-force interval comparisons, including ties, and verified the end-pair law on 119,469 legal circular parses. [Ledger][rows] · [Counts][totals] · [Brute-force checker][pairtest]

**Proved — all parses.** At each possible token boundary e, keep a lower bound for each length k from 1 to 17. The bound promises that every parse reaching e has a strictly decreasing terminal subsequence of length k ending in a byte at least that large. Use −1 for no promise and 256 at length zero. For every spelling that matches up to e, inspect the state at its starting boundary. Take the coordinatewise minimum v over all these starts, including the literal. For byte c=T[e−1], keep v[k], also allowing c when v[k−1]>c. This recurrence is sound by induction. A different subsequence may deliver the promise on each parse. Forgetting correlations by taking minima can miss a conflict. A positive length-17 bound certifies every parse reaching that boundary. [Parse checker][pcode] · [Exhaustive circular comparisons][ptest]

**Checked chronology.** The first screen left 57 blocks unresolved for the full union. A second rule, frozen after that result, tested 32 equal windows per block. Any H consecutive boundary positions contain a real boundary when H is the longest available word. Empty states on the first H possible positions and a run of H successful tail bounds near an exit handle words crossing either edge. The 32-window screen certifies 4,869 windows and rejects 178 blocks. Taking either certificate per block rejects 195 blocks. The window DP passed 353,862 comparisons against exhaustive circular parses, including 39,564 positive certificates. [Second registration][preg] · [All 7,456 window bits][prows] · [Totals][ptot] · [Direct checker][ptest]

**Proved — closing a window at the actual crossing words.** The longest word on a block is a conservative guard even where that word cannot occur. For each cyclic start s, compute h[s], the length of its longest actual match. After the previous window closes at a, use empty predecessor bounds for matching words starting at or before a. Their terminal at g>a can be counted. Call a start unproved if it is at or before a or lacks a length-17 bound for this window. Close at the first g for which every unproved start s≤g has s+h[s]≤g. Indeed, in any circular parse the last boundary s at or before g must be followed by a word ending *strictly after* g. Such an s cannot be unproved. Thus this parse already has seventeen decreasing terminals in (a,g]. Starting the next window at g gives disjoint witnesses. The checker includes starts across the primary seam. It needs the complete matched text only as an offline falsifier. [Frozen closure rule][greg] · [Implementation][gcode]

**Checked.** The final rule was frozen after the 195-block result and applied once to the same 233 inputs. It certifies **9,711 disjoint windows**, from 22 on blocks 047 and 061 to 97 on block 270. Even after sixteen fresh cuts on each visit, at least **23,932 disjoint conflicts survive per x4 decode**. Length-17 subsequences can differ across parses. The old 420,956 and new 23,932 x4 lower bounds use different witnesses. Their difference has no interpretation as a count of actual conflicts removed. The output lists the exact end offset of every window, with the previous offset (or zero) as its open left endpoint. For example, the first three windows on block 001 end at gaps 29,854, 66,169 and 155,218. The checker's complete closure-offset lists matched a direct small-case enumeration 18,090 times. All 90,579 checks against actual circular parses within returned windows passed. [Every window by block][whole] · [Split totals][gtot] · [Direct all-parses check][gtest]

| Checked full-union result | First 117 | Remaining 116 | Distinct input | x4 visits |
|---|---:|---:|---:|---:|
| Blocks or visits with more than 16 witnesses | 117 | 116 | 233 | 932 |
| Disjoint windows certified | 4,733 | 4,978 | 9,711 | 38,844 |
| At least this many survive 16 cuts per block | 2,861 | 3,122 | 5,983 | 23,932 |

**Proved consequence.** Every single gap on every block has an encountered spelling that straddles it. What survives is an obligation on an *interval*. Each listed interval must contain a decreasing sequence of seventeen word ends in every exact parse, even though the positions of those ends may all change. At least one such interval lies inside a single fragment for any sixteen cuts. Giving away the complete union, its delivery, and arbitrary assignment therefore already fails the exact-output test on the primary workload. No supplied or paid i9 implementation of this handoff is needed. [Full-union witnesses][whole]

## What delivery would cost

**Checked logical bytes per x4 decode.** In the concrete flat layout below each *new distinct spelling per block* adds its bytes and one u32 end offset. The first offset is implicit and existing equal spellings and literals retain their codes. Counts include all four visits without inter-visit dictionary sharing. Layouts are alternatives, so only the last line prices the union. [Dictionary census][rows] · [x4 accounting][totals]

| Alphabet added | New entries | Payload bytes | Offset bytes | Total bytes |
|---|---:|---:|---:|---:|
| Endpoint grammar | 2,814,208 | 80,013,792 | 11,256,832 | 91,270,624 |
| Source byte + return | 3,665,456 | 151,467,968 | 14,661,824 | 166,129,792 |
| Row bigrams | 1,478,632 | 2,957,264 | 5,914,528 | 8,871,792 |
| Union | 6,449,920 | 231,206,560 | 25,799,680 | **257,006,240** |

**Proved layout and checked counts.** A source-byte extension can also be represented as a u8 prefix plus a u16 canonical native spelling ID. The distinct native inventory plus all 256 literals fits in u16 on each block. Packed without padding, those new dictionary entries take 10,996,368 bytes on x4 and require a suffix lookup at expansion. A bigram can be encoded directly as its two bytes. For a separately canonicalized union, the largest code-space bound including all literals is 12,757 on block 268, so u16 also suffices for its IDs. For the flat union, a u32 dictionary ID still takes four bytes per FIFO item, including a widened item. If one simply records one extra u32 item for each native return on x4, it adds 425,081,296 logical queue bytes and the overlapping words do not tile the output. A successful selected stream would cost 4N bytes for N tokens and would also owe fragment assignment, steering and any headers. These tests produce no such full-workload N. [Native vocabulary][native] · [Exact x4 extents][totals] · [Original code recorder][rec]

**Checked producer and consumer costs.** Saving one source byte per retained rank needs up to 231,600 live bytes on the largest admitted block and adds 106,270,324 bytes written and the same number read across x4. This counts logical accesses for that implementation. All 198 other recovered blocks made zero such source-byte writes. Allocator traffic and cache-line transfers are outside this payload count. Rule expansion, deduplication, dictionary lifetime, distributing words to queues and expanding them into a nonoverlapping output are further costs. The source-prefix construction removes the need for a successor chase to acquire this vocabulary. It earns no removal of a production walk or an oracle timing budget. The submitted checkers add zero bytes to a shipped decode. The proposed handoffs' **DRAM bytes per decode and wall-time changes are unmeasured**. [Collector][producer] · [Retained counts][rows] · [Budget rule][atlas]

**Checked i9 context.** Re-scoring the two pinned 36-row receipts reproduced their outcomes. The copy-free supplied-code crossing with the other three parts ideal measured 64.74 ms and 1.097 GB of controller traffic. With real MTF/RLE2 it measured 82.75 ms and 1.298 GB, with 10/12 rounds at or below the 83.88 ms threshold. The same-run ideal-MTF/RLE2 arm measured 63.03 ms. The remaining 1.13 ms to the threshold applies to that delivered setup. The production reference uses a different placement. The present falsifier establishes no time or traffic saving against any arm. [No-copy scorer][ns] · [No-copy archive][nb] · [Restored-MTF scorer][ms] · [Restored-MTF archive][mb] · [Decoder contract][contract]

**Proved scope.** The counterexample already concerns valid inputs. The corpus uses the complete marked pre-RLE1 lap. Multiple cycles, a shorter marked cycle, repetition or truncation, malformed input, RLE1 output and CRC remain governed by the production decoder. The checker only observes a disposable instrumented build. The obstruction is specific to the enumerated vocabularies and the whole-word FIFO consumer. For example, joining two complete neighbouring returns requires making the relevant handles meet at a shared rank and supplying the result at the right bucket time. That operation would need its own constructor and its own vocabulary census. [Cycle and fallback code][lanes] · [Decoder checks][block] · [Earlier paid joining operation][second]

## Reproduction

**Checked inputs and outputs.** From a checkout containing this note, use a C++17 compiler, Python 3, rustc (checked with 1.99.1), git and the utilities used by the pinned recovery script. The input consists of twelve compressed windows. The optional fourth argument to the first census saves exact gap masks (one byte per pre-RLE1 position per arm). The following compares both the existing ledger and the new counts. [Preparation][prep] · [Production collector][collect] · [Count summaries][totals]

```sh
set -eu
j=docs/journal/2026-12-05-algebra-of-computational-structures
s=$j/source-byte-extensions
w=$(mktemp -d)
git fetch origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$w"
python3 "$j/assembly-checks/assembly_open_prepare.py" "$w/windows/wikidata-20261019" "$w/blocks"
python3 "$j/wiring-order/check_terminal_order.py"
c++ -std=c++17 -O2 -Dmain=assembly_census_entry -c "$j/assembly-checks/assembly_open_census.cpp" -o "$w/col.o"
c++ -std=c++17 -O2 "$j/wiring-order/forced_cut_census.cpp" "$w/col.o" -o "$w/old"
ledger=$j/return-word-routing/open-word-counts.tsv
"$w/old" "$ledger" "$w/blocks" > "$w/old.tsv"
cmp "$j/wiring-order/by-block.tsv" "$w/old.tsv"
python3 "$s/collect.py" "$w/blocks" "$w/inventory"
for test in check_pair_windows check_parse_windows; do
    c++ -std=c++17 -O2 "$s/$test.cpp" -o "$w/$test"
    "$w/$test"
done
for tool in census parse_census greedy_census; do
    c++ -std=c++17 -O2 "$s/$tool.cpp" "$w/col.o" -o "$w/$tool"
    "$w/$tool" "$ledger" "$w/blocks" "$w/inventory" > "$w/$tool.tsv"
done
cmp "$s/by-block.tsv" "$w/census.tsv"
cmp "$s/parse-windows.tsv" "$w/parse_census.tsv"
cmp "$s/greedy-windows.tsv" "$w/greedy_census.tsv"
python3 "$s/greedy_summary.py" "$w/greedy_census.tsv" "$w/census.tsv" | cmp "$s/greedy-summary.tsv" -
python3 "$s/summary.py" "$w/census.tsv" "$w/old.tsv" | cmp "$s/summary.tsv" -
python3 "$s/parse_summary.py" "$w/census.tsv" "$w/parse_census.tsv" | cmp "$s/parse-summary.tsv" -
```

[contract]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/DECODER.md
[cap]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/CAPABILITIES.md
[first]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L218-L233
[band]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/endpoint.rs#L809-L848
[wire]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L905-L936
[rulesrc]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/endpoint.rs#L332-L379
[expand]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/endpoint.rs#L461-L508
[hist]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/runs.rs#L389-L410
[adapter]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open.rs#L1370-L1390
[second]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/research/composition-probes/iterated-open-contraction/findings.tsv
[stop]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/dead-ends.tsv#L100
[atlas]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/frontier/atlas/README.md
[lanes]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/open/lanes.rs#L318-L522
[block]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/src/lib.rs#L692-L755
[old]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/which-word-ends-survive-reordering.md
[oldtot]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/summary.tsv
[native]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open-word-counts.tsv
[incoming]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md
[prep]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
[bigrams]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/assembly.md#L161
[runpairs]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/run_pairs.cpp
[matcher]: https://github.com/lmmx/mibz2/blob/1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b/docs/journal/2026-12-05-algebra-of-computational-structures/wiring-order/forced_cut_census.cpp
[rows]: https://github.com/lmmx/mibz2/blob/94fdce4ec221eaa7be6bf1d6c51c72b32d4c5c2f/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/by-block.tsv
[totals]: https://github.com/lmmx/mibz2/blob/94fdce4ec221eaa7be6bf1d6c51c72b32d4c5c2f/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/summary.tsv
[census]: https://github.com/lmmx/mibz2/blob/94fdce4ec221eaa7be6bf1d6c51c72b32d4c5c2f/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/census.cpp
[pair]: https://github.com/lmmx/mibz2/blob/94fdce4ec221eaa7be6bf1d6c51c72b32d4c5c2f/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/pair_windows.hpp
[pairtest]: https://github.com/lmmx/mibz2/blob/94fdce4ec221eaa7be6bf1d6c51c72b32d4c5c2f/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/check_pair_windows.cpp
[prows]: https://github.com/lmmx/mibz2/blob/2e89c173051003da2e9080bb5d8ae2ff6293e399/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/parse-windows.tsv
[ptot]: https://github.com/lmmx/mibz2/blob/2e89c173051003da2e9080bb5d8ae2ff6293e399/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/parse-summary.tsv
[pcode]: https://github.com/lmmx/mibz2/blob/2e89c173051003da2e9080bb5d8ae2ff6293e399/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/parse_windows.hpp
[ptest]: https://github.com/lmmx/mibz2/blob/2e89c173051003da2e9080bb5d8ae2ff6293e399/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/check_parse_windows.cpp
[whole]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/greedy-windows.tsv
[gtot]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/greedy-summary.tsv
[gcode]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/parse_windows.hpp
[gtest]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/check_parse_windows.cpp
[collect]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/collect.py
[producer]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/producer.rs
[lap]: https://github.com/lmmx/mibz2/blob/643b71218c50d95242e35cea7973d4713c40b6fa/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/encountered.hpp
[reg]: https://github.com/lmmx/mibz2/blob/fc60b656260bc5b4ec538c45b54545bad0840d3c/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/registration.md
[preg]: https://github.com/lmmx/mibz2/blob/b9611821c2a311c9c9d7d0559e59b522b4c5993e/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/parse-screen-registration.md
[greg]: https://github.com/lmmx/mibz2/blob/72ea2c3879058850a1318f8b6126aa6019442141/docs/journal/2026-12-05-algebra-of-computational-structures/source-byte-extensions/greedy-parse-registration.md
[ns]: https://github.com/lmmx/mibz2/blob/c0c818ef26abda1825932a4ae88216f0450e3599/research/composition-probes/oracle-crossing-composition/nocopy/physical.py
[ms]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/research/composition-probes/oracle-crossing-composition/mreal/physical.py
[rec]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/src/open/lanes/crossing.rs#L59-L135
[nb]: https://github.com/lmmx/mibz2/blob/fb885c80e0ba51c38d563f352c4223b1b26b61b2/oracle-crossing-nocopy/run-20261207T011001Z.tar.gz
[mb]: https://github.com/lmmx/mibz2/blob/fb885c80e0ba51c38d563f352c4223b1b26b61b2/oracle-crossing-mreal/run-20261207T013247Z.tar.gz
[input]: https://github.com/lmmx/mibz2/blob/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019/wikidata.json
