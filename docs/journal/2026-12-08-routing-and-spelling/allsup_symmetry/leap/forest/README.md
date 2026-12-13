# A delimiter return map with shared LF prefixes

This [structural probe](forest.cpp) starts with raw maximal BWT runs. It skips Open's thin-row queues, endpoint induction and retained-edge table. It builds a smaller table of phrase returns directly. There is still a stable byte scatter of run IDs, a forest traversal and a dictionary. An ordinary output phrase takes one dependent successor, a spelling descriptor and a copy. Shifting the cut past the delimiter lets this copy go straight to decoded output. No paid time or hardware claim.

The earlier return-word investigation already considered cutting at a contiguous rank interval. The experiment here precomputes shared continuations **before extending any returns**. It reuses the same segment of symbols even if callers arrive at different offsets or one row at a time. There is no search for equal strings or adjacent pairs.

## How the work changes

Let D be the F interval of one byte. Split L runs only at D's ends. Each resulting piece A carries an LF translation and one symbol. If LF(A) lies wholly inside a single piece B outside D, set A's parent to B. Otherwise A is a root, either terminal if its image is in D or branching if the image crosses a piece boundary. The LF image of a monochrome piece cannot straddle D.

* Stable byte order puts all the images in rank order. In one merge over both lists, B's children form a contiguous sublist of these images. Record the sublist, not a separate adjacency structure. A cycle of parent links would force equal widths throughout, making a union of pieces closed under LF outside D. This contradicts a single primitive cycle with D nonempty.
* A root-to-child traversal appends the child's L symbol to the parent's word. This gives **forward** spelling because LF follows the text backwards. At a leaf append the current path once to a byte pool. Each ancestor's word is a prefix of its first descendant leaf. Its pool address is simply the current end of the pool on entering that ancestor. Translations add on descent. The root's branch/terminal bit applies to the entire path.
* Mark a piece as an entry if it is in D or its children do not cover it. Only these pieces need jump descriptors. A nonterminal jump lands in the image of a branching root. Every piece touched by such an image has uncovered positions, so all the pieces in the landed span are entries. Rank of the entry heads in a bit vector locates its first descriptor. A scan handles any further boundaries.
* Start with D and carry the corresponding starting offsets down the interval traversal. Each intersected jump translates that subinterval, prepending its pool prefix to the phrase accumulated so far. At a terminal, a width-w interval starting at r in D lands at d in D. Write w **forward** edges from d+i to r+i directly, all naming that phrase. The first return is a permutation of D. Every step preserves offsets within its subinterval, and the first-return paths partition the original cycle.
* Track the primary rank as a single optional preimage and distance on each forest path. On descent to a child, pull that preimage back by its translation if in range. Exactly one routed slice encounters the primary. If it is k LF steps from delimiter t, start the forward walk at t and put the first output at cyclic text position k. Only the final phrase can wrap. This avoids a separate primary search and output rotation.

## Example

The primitive cyclic text `ab:ab:ac:` has `L=cbb:::aaa`, primary 3 and D = [0,3) for the colon. LF maps the initial c to row 8 and the two b rows to [6,8), all inside the same a run [6,9). That a run maps to [3,6), a colon run whose image is D. Forest words from the root are the colon, then `:a`, then the leaves `:ac` and `:ab`. Both leaves share the route through `:a`.

Wire [0,2) to [1,3) emitting `:ab` each time, and 2 to 0 emitting `:ac`. The primary is two LF steps from delimiter row 1 (1 → 6 → 3). Start at row 1 writing at position 2. The three visits 1 → 2 → 0 spell `:ab`, `:ac`, `:ab`. That final colon lands at position 8 and the last two bytes wrap to positions 0 and 1. The resulting output is `ab:ab:ac:`.

## Remove the encoded output pass as well

The dictionary can store **final bytes**. Move the cut one byte to the right. Write each cyclic return as M u where M is the delimiter and u contains no M. Keep the same successor. Store the RLE1 expansion of u M on that edge. The next edge used to start with exactly that M. This changes the cut, without finding the next edge or comparing any strings.

**Certificate.** Exclude four consecutive M bytes in the cyclic encoded text. Every interior join follows an M. If the immediately preceding RLE1 run reached four, that M is the count and resets the machine. Otherwise the only state that could propagate is a run of M. Empty bodies can extend it, but it cannot reach four under the certificate. At the first non-M the state agrees with decoding that body from empty. Thus each shifted spelling can be expanded independently. A count byte equal to M works. For example the encoded word consisting of four a bytes and a colon expands to 62 copies of a, since the colon has byte value 58. Cutting before that colon would leave an unfinished count.

Four cyclic markers are equivalent to three consecutive singleton returns. During construction save the sources of singleton edges, then check up to two following edges for each. Length one in the compiled table identifies exactly a singleton, since a nonempty body supplies at least one literal and the delimiter is either another literal or a count preceded by four copies. Reject on a triple. For instance, in encoded `::::a` the a is a count. Independently treating each colon as an ordinary literal would give the wrong length. The checker asserts the fast-path conditions. A decoder must fall back if the guard fails.

**Primary seam.** The old last edge into t spells W = M u of length l. The primary is k backward steps from t with 0 ≤ k < l. When a terminal span covers t among its targets, register its source and compile two pieces. In zero-based half-open notation the new output order is

1. W[l−k,l) followed by M, starting from the primary.
2. The other m−1 shifted words, following the table from t.
3. W[1,l−k), which ends the linear block.

Step 1 also works for k = 0. The prefix supplies the first delimiter. The last fragment does not append one. Both fragments are compiled independently before emitting any output. This restores the linear RLE1 start and end even when the cyclic join would coalesce two runs. If the linear end lacks a required count the fast path must reject. Check the quartet guard before trusting the independent expansion, including its end state. The checker does speculative compilation before the guard, so an untrusted implementation must bound all sizes first.

**Example continued.** The edge into row 1 spells `:ab`, with k = 2. The first piece becomes `ab:`. From 1 the other two shifted words are `ab:` and `ac:`. The final fragment is empty. The reader appends those three strings in order straight into the decoded destination. It needs no wrap, encoded block, slab assembly or final RLE1 traversal. CRC still consumes every decoded byte.

[after.hpp](after.hpp) populates the decoded dictionary at each terminal and checks the block CRC while appending the results. [forest.cpp](forest.cpp) keeps a raw reader and an independent dense decoder as oracles in the same executable. Neither feeds the new reader. The executable is unsuitable for timing as a whole.

| Additional check, 233 blocks | Colon | Comma |
|---|---:|---:|
| Encoded block bytes | 209,697,662 | 209,697,662 |
| Encoded bytes passed to phrase compilation including seam fragments | 50,886,345 | 59,578,288 |
| Compiled dictionary bytes including seam fragments | 50,882,589 | 59,574,515 |
| Largest compiled dictionary, one block | 398,127 | 459,516 |
| Singleton edges / guard transitions | 261 / 261 | 0 / 0 |
| Compilations ending on a delimiter count | 0 | 0 |
| Full spans changing length | 8,134 | 8,130 |
| Final bytes checked against dense decode and CRC | 209,691,304 | 209,691,304 |

All 466 block/marker cases pass. Compiling 24.27% as many encoded bytes for colon does not imply saving 75.73% of the RLE1 time. The old pass is vectorized. The candidate still needs descriptor fetches, variable copies, CRC, and 209.69 MB of final writes. Its single stream has much less parallelism than a four-lane segment walk. The table has m entries. The split reader makes m−1 ordinary dispatches plus the two fragments per block. Report m to compare return systems.

[check.cpp](check.cpp) exhausts lengths 1–10 over NUL, colon and a, keeping marked strings with a complete RLE1 stream. [Results](check.txt) cover 84,494 cases, 6,162 guarded out and 78,332 decoded directly against a separate scanner. Of these, 4,140 exercise a marker as a count, absent from the corpus check. For the 78,022 primitive accepted cases the test also sorts rotations, builds maximal runs and drives the entire forest. The other cases check the seam rule independently of BWT construction.

## Measured structure

[Totals](summary.csv) and [per-block data](forest.csv) on all 233 large Wikidata blocks. Both fixed choices reconstruct every pre-RLE1 byte independently against dense Ψ and verify the reference's RLE1/CRC. The oracle runs outside the candidate.

| Work or storage | Colon | Comma |
|---|---:|---:|
| Final visits against Open's 26,567,581 | 10,152,696 | 7,087,031 |
| Pieces in merge and forest | 15,141,614 | 15,141,602 |
| Wholly contained pieces | 13,923,471 | 13,994,597 |
| Jump descriptors | 4,389,583 | 4,379,362 |
| Leaf pool bytes | 22,419,822 | 23,065,617 |
| Jump segments consumed | 8,853,721 | 14,653,064 |
| Corresponding individual LF segment steps | 37,237,710 | 53,815,558 |
| Entry lookups during routing | 7,208,669 | 13,130,914 |
| Terminal spans | 1,645,285 | 1,522,383 |
| Terminal spelling bytes | 50,877,976 | 59,567,386 |
| Direct unary-only spans / visits | 12,110 / 60,465 | 365 / 686 |
| Terminal bytes aliased into the pool | 38,172 | 2,202 |

In the raw control, a complete return in a single jump needs no terminal copy. These direct aliases save little. The colon raw control copies 37,237,710 − 38,172 bytes from the forest into the traversal stack and 50,877,976 − 38,172 bytes into terminal storage. The direct reader compiles from those prefixes and can release the pool after construction. The colon trace pays an additional 4,389,583 entry lookups to fill its jump array in forest order and initialisation of the rank directory.

Both choices fit ordinary 32-bit edges including a tag. The largest colon block has 47,702 visits or 190,808 edge bytes. Its edge table alone fits 256 KiB, which does not guarantee residency alongside spelling and output. At 32 bytes per run including order, the largest **logical** colon forest is 5,759,104 bytes. The largest live chart is 1,352,456 bytes (28 per entry plus 16 per 64 input ranks). The pool peaks at 218,297 bytes. The maximum per-block sum of tree, chart, pool and longest forest word is 7,175,815 bytes. These are structural live payloads, excluding input runs, spare capacity, vector growth and recursion frames. The raw and compiled dictionary sizes are alternative payloads. The audit executable also keeps both for comparison. The second traversal allocates n scratch bytes in this checker but its largest phrase uses 1,519. Both input distributions reach 71 levels of forest depth. Colon reaches 476 return traversal levels. A production implementation would require iterative stacks, bounded pool growth and fallbacks for missing markers, periodic inputs, unsupported sizes and untrusted data.

**Cheap stop.** Count the fully paid run scatter, containment merge, prefix formation and phrase wiring against the shipped construction and walk on the same inputs. Keep ordinary 32-bit edges. Report the issuer's bytes and cache demand for the forest separately. Compare against an uncontracted traversal splitting at the exact same L boundaries. Reject if building the forest plus routing consumes the saved walk, if output spelling traffic cancels the smaller table, or if fewer independent starts erase the latency credit. This probe uses a single lane. A multilaned comparison must charge segment placement. The structural novelty is a shorter walk without first building Open. A forest of this size is a serious risk.

## Reproduce

Run from the repository root with the twelve local windows in their original order. Set `d` to this directory.

```sh
set -eu
s="$(mktemp -d)"
g++ -std=c++17 -O3 -Wall -Wextra -Werror \
  -I docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar \
  "$d/forest.cpp" -o "$s/forest"
"$s/forest" "$windows"/w??.bin > "$s/forest.csv"
python3 "$d/summary.py" "$s/forest.csv" > "$s/summary.csv"
cmp "$s/forest.csv" "$d/forest.csv"
cmp "$s/summary.csv" "$d/summary.csv"
g++ -std=c++17 -O3 -I docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar "$d/check.cpp" -o "$s/check"
"$s/check" | cmp - "$d/check.txt"
```
