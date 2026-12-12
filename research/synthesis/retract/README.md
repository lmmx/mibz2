# Work held in common when the code ordinal is missing

12 December. [Question](PLAN.md) · [Reverse computation](cone.hpp) · [Fixed events](interiors.cpp)

The long-standing objection to within-block self-synchronisation is that finding a true bit boundary seldom also identifies the correct selector index. Seat D's [physical question](https://github.com/lmmx/mibz2/blob/30ef26e4c/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md) and III's [header choices](https://github.com/lmmx/mibz2/blob/53710fc56/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1640-inverse-priority.md) suggest a different observation. Can a worker get **code identity and position without its ordinal**? Search from the other end of a selector schedule. A positive structural answer survives. An expensive search kills this implementation even with assistance.

## Interface

Suppose a worker has the header, selector list, tables, access to the bytes up to an assumed next marker and its exact starting bit. The marker is supplied and assumed correct. An earlier forward decoder would still need to verify it. At ordinal i we allow **any** starting bit within the necessary header-to-i bounds given by summing the shortest and longest ordinary code lengths at earlier ordinals. We do not inspect that prefix to check its parsing. Accept suffixes exactly if they parse from this point and end with the first EOB exactly at the assumed end, in the allowed range of ordinals. No row, output, CRC or MTF constraints. This is an exact test of a relaxed model. Unknown means unknown from this test. There need not be a valid block with the alternative suffix.

Use zero-based symbol indices and an inclusive interval [l,h] of possible EOB ordinals. Four permissions.

0. The actual EOB index supplied.
1. The last **used selector index** supplied, EOB somewhere among those 50 codes.
2. At most seven extra selectors, EOB somewhere in the last eight selector cells.
3. As 2 and the unused selectors all select the same tree as the last used one.

On all 431 blocks the ends in [the framed fixtures](census.csv) are byte-aligned. 378 headers include one to seven extra cells. Permission 3 holds on all 233 large blocks studied below. None of these properties is assumed of bzip2 in general. An optimistic attempt would have to be validated or discarded. We grant no final index in 2 or 3.

## Which suffixes reach a given bit?

Let S[i] be the set of possible starts. Begin with S[h+1] empty. For tree T chosen by i, insert the start of its EOB if it can end exactly at the marker and l≤i≤h. For each bit position y of S[i+1], take all x for which bits [x,y) are an ordinary leaf of T. Enforce the prefix length bounds. There are no duplicate x's. Forward parsing from (x,i) is deterministic. Every allowed suffix is obtained by this recurrence, by induction on its first code. The table for T indexes the preceding bits through its maximum depth and gives a bit mask of candidate lengths. One logical predecessor access per y. Table construction, the EOB tests, set processing and incoming bounds cost additional work.

The [trial](trial.cpp) keeps two layers, tracking the longest tail of identical physical events (start, end, symbol) by comparison with the real decode solely in the auditor. An extension can grow that agreement iff the rest of the hypothesis already agrees in its entirety and the new event is the preceding true event. Minimise the tail across the layer. Since the actual decode is a candidate, this is exactly the forced suffix length. This auditor can also be implemented without any reference decode by comparing all paths to the first one. [Small control](tiny.cpp) independently launches every forward candidate at every tested layer, including 2,187 ternary strings of seven instructions, changed tables and overlapping suffix codes. [Receipt](tiny.txt) for 1,550,700 launches.

Now take a cut i=l−d. From every surviving start, mark **all** its physical events, even when its suffix length differs from others. An event is mandatory iff its multiplicity is the layer size. Strictly increasing positive-width codes let any one path vote at most once for each event. Absolute ordinal is a separate test. When a positive move, its following run digits and the stopping event are all mandatory, a [pending word](../directors/README.md) can be closed without knowing incoming count history. Requiring the full stopping symbol is conservative. An event-by-event intersection can be computed by summing forward path weights at successors. [This independent check](interiors.cpp) launches each hypothesis forward again and counts marked events at positions of the actual suffix. It checks agreement with the reverse minimum on every tested cut.

## Receipts

[Backward layers](full.csv) · [Reduction](full.txt) · [Interiors](interior.csv) · [Totals](interior.txt). All large blocks, one copy. Here d=1,024. As l changes so does i. Denominators count the true suffix through EOB at **that** cut. Raw rows count widths of maximal positive moves launched at or after i. Rows are unnamed. The table gives potential useful work independent of the prefix, with no price for obtaining the end marker, incoming MTF names, occurrence bases or loan.

| Permission | Events | Fixed suffix | All mandatory | Fixed also in ordinal | Closed moves | Rows of these moves / possible | Predecessor accesses |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 238,825 | 143,429 | 225,296 | 143,429 | 72,694 | 7,205,495 / 7,852,888 | 975,558 |
| 1 | 244,546 | 57,446 | 167,695 | 1,230 | 54,317 | 4,762,203 / 8,219,255 | 24,110,017 |
| 2 | 284,496 | 46,353 | 77,212 | 1,230 | 24,527 | 1,799,631 / 10,258,486 | 188,798,983 |
| 3 | 260,546 | 46,450 | 93,582 | 1,230 | 30,252 | 2,184,745 / 9,010,935 | 152,548,259 |

With permission 1 the mandatory events form 2,635 regions, 99,914 events in the longest region per block summed across blocks. Just 1,230 events also have fixed ordinal. The reverse accesses alone take about one per symbol of the **entire** corpus. Forward confirmation costs a further 30,836,890 in this check. With permission 2 there are 3,151 mandatory regions. No block has a unique start. At d=16,384 the median number of starts is 945, the median common tail only 27 events. The variation in what can be purchased with the ordinal is large. A known end bit is insufficient in this approach. This is a reason to stop advancing this entire set of states, without discounting the structural difference between a known operation and a known index.

Run `bash research/synthesis/retract/replay.sh "$w"` after [fixture recovery](../diagonal/replay.sh) using an absolute data path w.
