# RLE1 as a four-step shift of edge labels

23 December 2026 · `permutation-product-discovery--diagonal-settlement`.
A product operation for F1b-style labelled first returns. No new valuation.

**Exact under an isolation check.** The delayed edit rule handles a finite
prefix of *any* marked orbit, including a partial final lap. It removes the
ordered RLE1 scan. A terminal queue coordinate recovers every one of 12,026
edits on 233 Open blocks from the split column and sealed bands. The full
paid cost remains open. The acquisition-only held-out screen took 0.9240×
a standalone AVX2 scan, with two losses in seven trials. The bridge into
sealed words more than doubles the search work.

[Code, raw counts, timings and reproduction](../../../research/permutation-product-probes/diagonal-settlement/README.md)
at `0c57d9cb979f0ddff4319b6c2798eebcb5650e64` for code and results.
Base `0164e72d0a7fc7e0924d649e4dd2917b80239f30`. Frozen question
`7823fd650`, acquisition `e31632cd9`, counts and timing `14368ee46`,
first repair contract `5646c9137`, second `fe2812869`.

## A worked example and two dangerous cuts

For an accepted, de-randomised input let Ψ invert stable LF, F be the
sorted L, and p the mark. Read F[p], F[Ψp], ... for exactly n encoded
steps, parse RLE1 greedily and verify bzip2 CRC over the result. Apply
this route only to ordinary non-randomised blocks. Leave upstream errors,
other routes, size checks and combined CRC handling unchanged.

* L = `aaaab 02`, p = 4. Visit 4,3,2,1,0,5. F spells `aaaa 02 b`.
  Changing row 0's label to aa gives six a's and b. Its encoded weight
  remains one.
* L = `aaaaaaaa bb 00 00`, p = 8. Visit 8,6,4,2,0,10 twice. Label 0
  with the empty word, obtaining `aaaabaaaab`. With p = 0 the first
  zero must remain a literal. The *next* occurrence of row 0 is an edit.
  The endpoint is again 0, now a missing count, hence RunUnfinished.
  A permanent row tag without a cut correction gets this wrong.
* On the non-Open two-row L = ab, Ψ is the identity. The finite answer
  from p = 0 is aa. Cyclic quartets overlap, so take the ordinary parser.
  Likewise `aaaaa 00` and `aaaa bbbb 01` refute blind delayed edits.

## Proof and scope

Let q(x) return F[x] iff the four forward symbols starting at x coincide,
and none otherwise. Require that q(x) present implies q absent at Ψx and
Ψ⁴x. This suffices for absence at distances 2 and 3 too, since overlaps
at either distance force five equal bytes. Shift q onto count rows by
defining D(x) = q(LF⁴x). For encoded time i use the ordinary letter at
i < 4. Subsequently a present D(x) = a replaces F[x] by a repeated F[x]
times, allowing 0 through 255. Reject iff n ≥ 4 and D(Ψⁿp) is present.

Every completed quartet has its unique count four positions later, and
the isolation check keeps every such start outside all preceding frames.
A start less than four steps from the end contributes only literals.
The missing count case is exactly the endpoint test. Prefix suppression
depends on **time**, so the rule survives repeated vertices. On refusal
use the ordinary parser. Byte equality implies CRC equality.

`Delay.lean` proves `separation`, `delay_correct`, `row_correct` and
`spelling_append` in Lean 4.37.1. The last two lift the result to any
left inverse and any consecutive cuts. These proofs take the inverse and
quartet hints as inputs. The following rank and band construction is a
paper argument with executable checks. As in LeanBwt/FirstReturn and the
[pointed-cycle species identity](../../../research/synthesis/in-block-cut-glue-species/README.md),
only excursions of the marked orbit contribute. Keep their original
encoded lengths to clip the last excursion, preserve the first four
letters and check the endpoint. One cannot sum all edited weights unless
the orbit covers them. No repeated squaring of Ψ_m is required.

## Constructing edits and locating them in words

Backward extension maps [l,h) to [C[a]+rank_a(l), C[a]+rank_a(h)).
Three extensions of each F bucket give all q starts. Follow each four
steps using select on that same byte, check isolation, then obtain the
count by one F lookup. Unlike forwarding arbitrary powers through
retained words, all intermediate selections stay in one ordered bucket.
This uses ground stability behind LeanBwt/LiteralMonotone, without
assuming the retained map is monotone for longer returns. The measured
closure decay in the 22 December journal therefore does not enter.

For Open Pass 1 let W(x) count thick rows before x and W_a(x) count just
a's thick rows. The retained queue Q_a contains increasing retained
ranks. Splitting each prefix into thick and thin rows gives

    rank_a(x) = W_a(x) + lower_bound(Q_a, x − W(x)).

Store cumulative masses on strips, both globally and grouped by letter.
For select_a(k), the last same-letter strip whose occurrence start is
≤ k either contains k (translate) or supplies the thick mass to subtract
before indexing Q_a. Invert a thin rank r by adding all strips with
`start − preceding thick mass ≤ r`. Taking the last tied strip handles
adjacent deleted intervals. The code uses 1008-entry chunks, low 16-bit
ranks and epoch cuts. No rank directory over all L runs is built.

For s strips, P pages, σ buckets and h hits, directory construction costs
O(s+P+σ), with at most 6σ rank queries, 4h selects and h bucket searches.
The lower bound for a successful explicit list is h writes. This particular
constructor also writes s global and s per-byte entries and P page ids.
Its live payload is 12s+4P+8h bytes (9,317,700 B summed, 64,136 B peak),
plus vector headers, bounds, temporary counters, capacity and allocator
overhead. The reference builds queues from L outside the timer, modelling
the data already produced by `src/open.rs` and `outq.rs`. Dense verification
and the offline fixture builder are excluded from both timed arms.

**First repair, scoped STOP.** Step backward over thick strips until
reaching a retained row. The distance is the offset in its return word.
This hit the 65,536-hop cap on blocks 22, 116, 315, 344, 409. Even the
228 completed blocks took 19,342,196 extra binary comparisons.

**Second repair.** If x is retained the answer is (rank(x), 0).
Otherwise walk forward until Ψᵈx is retained. The last step has a key u
equal to the concatenated thin-queue occurrence index. For a step from
z in bucket a, take z−C[a], subtract the preceding thick occurrences
of a, and add the lengths of earlier thin queues. This is exactly the
coordinate drained by `wire_fwd_edges_plain`. For the first Band.end > u,
let b be its preceding end, or zero. The answer is

    (Band.dst + u − b, raw_word_length − d).

The word ends at that retained successor. Its last d letters begin at
x. Subdividing a band preserves the formula because dst and b move by
equal amounts. This makes an independent oracle of equal-length
translation pieces sufficient to verify coordinates even without the
production seal. Group edits in ascending raw offset, copy the affected
word once and assign a private code. Keep encoded lengths separate.
See `terminal.hpp` and `lift.cpp`. The oracle's dense construction is
for verification only. A real consumer needs the sealed bands while
available, plus scratch or fallback for code space, empty labels,
clipping and the first-four guard.

## Results and constructor budget

The exhaustive binary through n=10 and ternary through n=7 sweep plus
directed tests covered 39,817 marks. Of 9,864 isolated marks, 5,414 had
short orbits, 4,342 ended on a partial lap, and 192 had unfinished runs.
The count includes directed cases. All agreed with scalar parsing. The
dense check compared cyclic candidates, four-step labels, retention,
selected rank coordinates, output and CRC. The 12 bench-data windows
at `21f17ee6f953542e4b5af5fb3642739f47c90245` matched all 431 cost-map
headers and stored CRCs. Keep all 198 non-Open blocks (8,892 decoded B)
on their production routes. All 233 Open blocks passed isolation and
the first-four guard. The repair checks use these same inputs.

| Work | First 117 | Held-out 116 | Open total |
|---|---:|---:|---:|
| Candidate edits | 6,448 | 5,578 | 12,026 |
| Split-index comparisons | 1,592,288 | 1,566,578 | 3,158,866 |
| Additional forward steps | 113,241 | 224,950 | 338,191 |
| Additional comparisons before bands | 1,620,092 | 3,214,938 | 4,835,030 |
| Band lookups | 3,875 | 3,309 | 7,184 |
| Touched words | 6,370 | 5,095 | 11,465 |
| Patched words, B | 696,244 | 849,681 | 1,545,925 |
| Of which empty, words | 2,128 | 1,861 | 3,989 |

Grouping gives 11,465 replacement slots without interning and 4,233
LONG words. The maximum forward distance was 846. The projected band
search uses the actual block band counts and ordinary balanced lower_bound,
between floor and ceiling of log₂(bands+1) comparisons per search.
This gives 8,073,536–8,080,720 comparisons overall, excluding sort and
guards. Sorting h hits adds O(h log h) work, staging hits uses 12h bytes
on this ABI. On refused blocks construction is sunk and ordinary settlement
still runs. No timing for the repairs was taken.

**Price scenario.** `report.py` reads the pinned i9-prices.json 10T rates.
Even freeing all 209,691,304 settled bytes at 0.095 ns/B releases only
19.921 CPU ms per ×1 pass. Charging the separate CRC proxy at 0.0608 ns/B
leaves 7.171 ms. Charging new tape bytes once at 0.095 ns/B leaves
7.025 ms for the entire bridge. If every other cost vanished, the tests
alone could average 0.869–0.870 ns each, only 0.724 ns on held-out.
No price in the map measures this comparison loop. This conditional
budget still has to cover strip and page writes, incrementally retaining
directories until seal, lookups, sorting, old-word reads, code creation,
guard/fallback, patch dispatch and preserving encoded lengths. There is
no wall projection. The stale ideal matrix is unused.

**Native diagnostic.** One pinned Xeon Platinum 8573C VM thread, g++ 14.2,
AVX2, CPU 2. Alternate order by block and round for seven resident pairs.
The split-index timer includes building both directories with reused
capacity, finding candidates and producing row edits. Control scans the
ordered encoded block for all equal quartets in AVX2, including a scalar
tail. The two consume different already-built inputs. Neither timer
includes CRC, producing the inputs or applying edits. Held-out median
paired total ratio 0.9240, range 0.8161–1.2421, five of seven wins.
It clears the frozen screen for integration analysis only. The control
is a detection scan, whereas production streaming fuses CRC and detection
and the direct path already edits intervals. The additional paid
work has no measured win. Two repair and one timing budgets exhausted.

## Prior work and remaining question

The [5 December length proof](../../../docs/journal/2026-12-05-algebra-of-computational-structures/choosing-the-output-origin-after-rle1.md)
already found cyclic quartets with rank/select and resolved overlap chains.
[Bit-30 tagging](../../../research/composition-probes/psi-tagged-stateless-rle1/README.md)
already tags counts on dense Ψ/LF tables and stopped on total cost.
[Interval editing](../../../src/open/interval_rle.rs) already finds and
edits words after sealing. This investigation changes acquisition to the
split queues before induction, handles cut-dependent occurrences of one
row by encoded time, and maps edits through terminal occurrence ranks.
It preserves those prior verdicts. As in the 20 December algebra and
CEGIS notes, small counterexamples separate a valid rewrite from one
that silently assumes transitivity. There is no catalogue or production
change. The next useful question is whether the seal can carry **only**
the sparse terminal keys, eliminating the extra forward steps, within
the held-out budget above.
