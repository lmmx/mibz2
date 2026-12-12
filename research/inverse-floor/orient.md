# Which direction should decide the next cut?

CM24 d–f. Following [permanent names](naming.md). The two cheapest orders to *describe* and to *obtain by a particular interval sweep* differ. An actual sweep writes every answer at discovery, leaving no final sorting or linking operation. It is still usually too late at the start of the desired output.

## A stream with no source ranks

Consider one primitive circular raw message. Use F ranks x at the start of a letter and y = Ψx at its end. Choose a nonempty prefix A of F ranks. Between consecutive visits to A mark every third position and both endpoints. The choice is from which end to count. A token starts at one mark and ends just before the next. Make a stream in increasing rank of marked **ends** y, putting the token leading to y there. Include the ordinal of the mark before or at the primary position and the offset within its token. There is no need to cut there. A reader can hold the unused prefix of the first token for the end.

* Count from the **left** in text. A short token ends at A. Place the stream in stable lexicographic order, sorting a strict prefix first. The resulting list of source ordinals is exactly the forward permutation on the marks. For a mismatch the first differing letter determines rank. For a tie the two end ranks decide by stability. For a strict prefix, after the common letters the earlier end is a low rank in A and the longer token is in its interior, outside A. The shorter word therefore comes first. The argument holds for any maximum length.
* Count from the **right**. Now the short tokens start in A. Supply the lengths of the |A| tokens starting there. Sort stably by length and then lexicographically. Interleave the length classes according to those supplied lengths, taking all other tokens from the full-length class. This gives the same exact order property, since equal-length comparisons only need the first two cases. If adding primary as a compulsory reset, only its ordinal and length interrupt the remaining full-length class.

Thus the two constructions have their own inverses at the token level. The first is related to [induced columns of return words](../../frontier/atlas/products/2026-12-06-induction-band-correspondence.md). The prefix and its oriented bounded gaps suffice, without requiring a shared fixed opening on the words.

[Implementation](inherit.hpp), [exhaustive checks](inherit.cpp), [counts](inherit.txt). Every primitive binary word through length 12 and ternary word through length 8 with all primary positions, all prefix sizes, all three conventions. The input alphabets include the two byte extremes. 484,227 checks. All marked rows and raw messages on the pin also match. These tests take marks from the dense oracle to isolate the property. Let |A| = ceil(n/40). B means backwards, F means forwards.

| Sum over 431 blocks | B with primary | B | F |
|---|---:|---:|---:|
| marked | 71,819,967 | 71,819,817 | 71,819,817 |
| equal token runs in the end stream | 7,012,394 | 7,012,304 | 7,069,404 |
| breaks inside those runs after routing | 164,228 | 164,213 | 0 |
| low length runs supplied | 327,834 | 327,869 | 0 |
| intervals translated when equal depths join | 21,691,557 | 21,691,916 | 32,951,597 |
| ×4 serial response sum / 10 at 4.905 GHz | 83.43 ms | 83.43 ms | 84.32 ms |

The final row has the same [optimistic assumptions](naming.md). Its visits begin at the token containing the primary. The B/F variants charge a single line response there, with the remainder of the token available at the wrap. All extra operations free.

## Immediate on discovery

Use B with primary. At depth t count backwards from each reset. The first time an interval lands in A or at primary, it stops. Its predecessor spelling is complete. Every third arrival outside resets likewise completes a token. Any token completed at depth t points to a name from depth 3 floor((t−1)/3). The latter already exists if names of resets have been reserved. This observation cuts the circular dependence without a table of names on all raw ranks. In fact **no past layer except the last multiple of three is needed for linking**.

The [producer](return.hpp) receives maximal run lengths and letters, and primary. Build a sparse index with one end and shift per run, and one cumulative count and bit mask of ends per 64 ranks. Similar rank access is established in [the prior wavefront work](../../frontier/atlas/constructors/2026-12-07-wavefront-factored-column-constructor.md). Start with reset intervals. Each interval carries the first ordinal in the previous named layer and up to two pending letters in reverse encounter order. Split on changes in L. Translate by the stored shift, append to the letter bucket and concatenate the nonempty buckets. The resulting intervals are in increasing rank order. Merge when ranks and previous ordinals both advance by one and spelling agrees. On a new named layer the pending letters clear. At a reset return, write directly to its reserved pair, with eight spells at the front and eight addresses at the back per line. Otherwise write the next available permanent entry. A completed answer is never patched. Return continues only through the non-reset part.

[Verified](return.cpp) against every rank, spelling and destination on the 431 blocks. Count expansion, CRC, consumption and all decoded bytes also match. The cost of ordering by discovery is real in the conditional response model.

| Name order | MB ×1 | Serial response sum ×4 / 10 |
|---|---:|---:|
| F rank | 317.13 | 83.43 ms |
| depth, rank with reset spelling supplied first | 337.15 | 84.71 ms |
| depth, rank with reserved direct pairs | 355.87 | 86.02 ms |
| separate reset region in order of return | 337.07 | 84.80 ms |
| mixed in return order | 337.09 | 84.81 ms |

Only the reserved version here has the immediate construction above. [All layouts](waves.txt). The unspelled diagnostic with sixteen names per line ranges from 80.55 to 80.94 ms. The access order alone explains little of the difference.

[VM observation](return.txt), ×1. Building the index took 100 ms, then 1.093 s for the program, excluding the scanner, acquisition of maximal runs, evaluation and checks. 23,216,251 translations including splits needed for carrying ordinal and spelling. 7,739,181 ordinary completion ranges and 571,540 reset ranges. The index occupied 173,615,248 logical bytes aggregated over all blocks, 673,264 median per large block. At most 44,923 names live between adjacent named layers. The reported temp proxy uses 16 bytes per incoming and delivered interval plus four per live name. It excludes vector capacity, other accounting state and the output program, and does not bound allocations.

## An exposure problem

A path from one reset to the next of raw length d has its outgoing first token exposed only at depth d. All its internal tokens are then also available. Starting at the primary, the depth required for a prefix of j whole paths is exactly the maximum of their d's. With a barrier per layer this has sharp consequences.

| First j paths | Median required depth on large blocks | All translations completed | All links completed |
|---:|---:|---:|---:|
| 1 | 29 | 59.668% | 51.750% |
| 2 | 50 | 76.720% | 68.808% |
| 8 | 123 | 93.925% | 91.138% |
| 32 | 170 | 98.578% | 98.361% |
| 1,024 | 181 | 99.823% | 99.947% |

Percentages are sums of per-block prefix work divided by sums of total work. Short blocks saturate at their full size. This is a barrier-specific obstruction to sustained overlap. It leaves early access to independent pieces, reordered construction, or a reverse reader open. Merely making a descriptor immutable and available on discovery does little for a forward-only reader on this schedule.

    ./payload.sh inherit && python3 inherit.py
    ./payload.sh waves && python3 waves.py
    ./return.sh && python3 return.py
