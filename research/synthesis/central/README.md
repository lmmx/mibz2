# The local middle of a two-step instruction

[Question and revision](PLAN.md) · [Constructor](form.hpp) · [Tests](test.cpp) · [Actual sizes](shape.txt) · [First cost](screen.txt) · [Change of physical unit](effect.txt)

The two orders on [the latest leaves](../untied/README.md) already supply all the joins in [Seat D's middle instruction](https://github.com/lmmx/mibz2/blob/b0fc85755/research/composition-probes/closure-addresses/README.md). The resulting compiler needs no waiting room of half answers and no one-step table at any point. On this data and machine it loses to the obvious compiler that makes that entire table. **Writing still more entries, or computing by differences, wins a further comparison.** Neither makes these particular orders cheap enough to acquire.

## One construction of words, order, placement and coverage

Use the run list with primary. Compute [diagonal changes](../diagonal/DIAGONAL.md). If the edit refers to F row t, give its L preimage the expansion instead of its letter, isolating it in both lists. An empty expansion still has width one. Build from ports and take two, three or four passes of the two trees. Stop on a single slot or fixed point. At this point give each leaf f its complete word W(f) in forward direction, the reverse of the LF arc followed by the reverse of the LF source vertex's label. This can give several copies of a vertex label. No equality tests. Assign one index per leaf. In the proposed interpretation the pairing of **two arbitrary inputs** is a distinct computation from whatever labels they carry.

Each root sees two lists. Concatenate all incoming lists I in root order, and independently all outgoing lists O in the same root order, starting with the marked root. Let s(e) and t(e) be the first slot of e in O and I respectively. A one-step table H in the forward direction has

    H[t(e)+j] = (s(e)+j, W(e)).

The slot y=s(e)+j is also t(f)+h on some other arc f. At this meeting of e with f write

    K[t(e)+j] = (s(f)+h, W(f)).

These are the instructions that skip a step but spell the middle word. Since two lists at a root have equal total width one may simply run through I and O from their starts without retaining the vertex boundaries. Each intersection is a whole run of consecutive keys and consecutive targets with a constant word field. The sum of their counts equals 2E minus the number of common ends. Two prefix scans of widths give every required address. No arrangement of just the names without these scans is being granted.

Keep the one ordinary H at slot zero as seed. Spell it and start the two cursors at zero and that successor. Alternate K reads for the remaining words. The next two reads can issue together. The sequence of tickets supplied to the cycle test is exactly that of H, including the point reached after the final word, even for an odd cycle or length one. Reject a premature or missing return. The tree construction already rejected disconnected relay rings. Every other component has a root. Thus this checks the hypothesis of one full raw lap required by the edit projection. Short orbits are declined by this candidate. There is no claim that such a block is invalid bzip2.

[Exact cases](test.csv). All 431 pinned blocks at every depth. Every K record agrees with the explicit H[low(H[x])]. Both readers agree with the dense finite RLE1 answer and all fixture bytes and CRCs. Per depth 11,807 small full successes, 1,736 full laps with an unfinished token and 34,567 short laps declined, including 632 with an earlier edit refusal. ASan and UBSan for those synthetic cases and first six blocks. The covered word lengths fit integer sums and the packed fields fit here. Other data require range checks or fallback.

| Passes | Visits | Words | Text B | Intersections | Of width one | Largest visits, words per block | Largest word B |
|---|---:|---:|---:|---:|---:|---:|---:|
| 2 | 11,506,738 | 1,704,807 | 50,027,479 | 2,852,658 | 2,254,650 | 63,160 and 16,906 | 503 |
| 3 | 4,796,639 | 1,201,450 | 81,739,342 | 1,939,794 | 1,642,735 | 31,314 and 12,051 | 1,427 |
| 4 | 2,275,633 | 788,899 | 126,236,198 | 1,230,285 | 1,084,104 | 20,022 and 6,859 | 10,233 |

The spelling receives all 12,029 corrections and the programs deliver 209,700,196 bytes. A 16+16 bit instruction per visit, two 32-bit integers per word and the literal text take 109.69, 110.54 and 141.65 MB respectively, excluding guards, seed, counts and workspaces. The proof apparatus is much larger.

## Where did the work go?

[First study](price.cpp) · [Measurements](price.csv) · [Reduction](show.py). Single logical CPU 2 on the shared Xeon VM. GCC 14.2 Skylake, no PIE, production block CRC via [Rust](check.rs) 1.99.1. Time is thread CPU ms across one pinned copy. The supplied information in the three arms is identical. Words, widths, both orders, one-cycle promise for safety, output length and reference data. The compiler computes prefix sums. The two square arms use identical instructions in the reader. H is serial. The reader calls memcpy per word into ordinary memory, pays the orbit test and the production block CRC. Compare all bytes outside the time. Reserve space in every arm for two 65,536-entry tables, two such arrays for prefix sums and one output buffer. Use one shared instance. At each block rotate the pass-count order, run an extra warm-up per arm then twelve measured rounds balanced over the six permutations of the three arms. Report column medians of sums, including individual phase medians that need not add.

| Passes | Program | Make ms | Walk and write ms | ns/visit | With CRC ms |
|---|---|---:|---:|---:|---:|
| 2 | H | 19.29 | 89.18 | 7.75 | 120.69 |
| 2 | H then K | 26.60 | 87.46 | 7.60 | 126.33 |
| 2 | Direct K | 37.77 | 90.09 | 7.83 | 141.31 |
| 3 | H | 10.36 | 40.40 | 8.42 | 61.72 |
| 3 | H then K | 13.25 | 39.70 | 8.28 | 64.27 |
| 3 | Direct K | 23.31 | 42.80 | 8.92 | 78.25 |
| 4 | H | 4.66 | 24.95 | 10.97 | 40.86 |
| 4 | H then K | 6.15 | 22.57 | 9.92 | 40.57 |
| 4 | Direct K | 12.87 | 23.85 | 10.48 | 47.80 |

For the two smaller depths the direct square loses to the explicit square in every paired total. The compiler avoids a full table but handles many short matches and writes in a scattered order. These measurements do not distinguish these causes. The rise in ns/visit at higher depths comes with more bytes per visit, fewer data, a different distribution of lengths and different locality. Compare within this trial. No absolute cost transfer from other programs.

**Acquisition.** Timed once at each depth, from the supplied run column through collecting the input just described. At two passes it takes 1,160 ms for editing, loading and the port graph, 1,770 ms for the two passes and 349 ms to make the independent orders and literal pools. At four passes 1,284 + 2,079 + 753 ms. Includes construction and local temporary destruction but not final destruction of the retained result. Runs and coded fixture I/O, entropy, worker handoff, stream checks and the consumer are outside. This is a rejection long before a whole-reader target trial.

## Make more positions explicitly

[Four forms](cost.hpp) · [Timing](impact.cpp) · [Data](impact.csv) · [Medians](effect.txt). All these generate dense H, then K. Omit the needless prefix array for the destination because H can be made sequentially in I order. The first comparison computed both arrays in every arm to isolate the algebraic change. The reference here does just the one scan of O for s.

* Write each H interval to its exact width.
* Write eight values at a time up to and including any short last piece, with seven protected cells beyond the valid area. Every spurious store inside the valid area will be overwritten by a later range. [Open already uses a related overlapping write](../../../src/open/outq.rs) in a different place, the thin queues.
* Over 32-bit words H(i) = i + d(i) with constant d on every incoming interval. Deposit the change of d in a zeroed array at each start. Integrate and add position by a scalar or AVX2 inclusive scan. This handles the word ordinal and the link with **one** displacement, including wraparound at the transition to a smaller ordinal. There is no unwanted carry inside an interval because all targets fit the low half.

Every ordinary and squared record is compared to the explicit arm. Same CPU and clock. Timed only through the two tables, a warm-up then twelve rounds per block rotating four orders. No traversal charged. Median times in ms and within-round ratios to exact width.

| Passes | Positions written by eights | Exact | Overwrite | Scalar differences | Vector differences | Overwrite ratio | Vector differences ratio |
|---|---:|---:|---:|---:|---:|---:|---:|
| 2 | 22,351,976 | 14.61 | 12.05 | 13.85 | 12.14 | .822 | .848 |
| 3 | 12,605,168 | 7.15 | 5.95 | 6.48 | 5.88 | .819 | .794 |
| 4 | 7,509,032 | 3.81 | 3.35 | 3.29 | 3.05 | .881 | .830 |

On this particular comparison, evaluating across the whole address range is competitive even with initialization and integration. It suggests moving the question earlier. Can an input event already be a change of the relevant displacement, including the changes on irregular material? Otherwise there would be another representation to build.

Reproduce with GCC 14, rustc 1.99.1, the [fixture pins](../diagonal/replay.sh) and `bash research/synthesis/central/replay.sh "$scratch" "$data" 2`. The last argument is a logical CPU in the allowed set. New timings go into scratch.
