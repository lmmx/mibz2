# Weighted queues of actions instead of a row permutation

12 December 2026 · [Investigation](STATE.md) · [Compiler](compile.hpp) · [Interpreter](run.hpp) · [Auditor and consumer](check.hpp)

A marked inverse can now be compiled in **one pass over the MTF instructions** into a histogram and a set of streams. At full resolution they leave just one open step. The only operands per action are a letter, a width and two skipped masses. Each action is executed once. No physical L or F address of an individual strip is required in the program. No sorting, occurrence-number address lookup, dense permutation, gap-path discovery or search for a word's endpoint during evaluation. A consumed pair of ends performs one binary product. The two remaining ends stay exactly where they were, including their positions in the order of the not-yet-read streams.

The full version constructs a single word per primitive block. A second interpretation stops earlier to leave an ordered section and explicitly reconnects it. Both do real work maintaining the two lists, keeping their pairing and producing all the bytes. The proof implementation is expensive. All numerical results below are per one copy.

## Compile

Start from the actual entropy symbol tape. A positive MTF move owns itself and the zero-rank copies supplied by the following bijective-binary digits. Leading digits have no implicit first copy. This gives maximal runs in L order on a trusted block. Move the chosen byte to the front once for that run. Keep the primary as a permanent exterior step, splitting at most one run around it. Optionally retain as exterior all runs of width at most a cutoff chosen on the original maximal runs. Append their L exterior ordinals into queues by byte. With cutoff zero the only queue item is the mandatory cut.

Assign every remaining piece to level h by the integer quotient of floor(log₂ width) by b. The algebra works for arbitrary assignments. Use one stream in original order and its projections onto each letter a. At each of these clocks keep the accumulated mass of every level and a separate exterior mass. For a level h event define

    low(h) = exterior mass so far + mass so far at levels below h
    skip(h) = low(h) − value of low(h) at the preceding h event on this clock.

The preceding value starts at zero. Emit (a,width,skip on the main clock,skip on the a clock) to the h program. Add width to both h totals. The final totals give the ordinary histogram including the exterior. No total count is needed earlier. A backwards reading of a program starts with the *trailing* amounts on the two clocks and, after each event, uses its stored skips for the next event backwards. Only one such register per clock is needed. A zero-level event has no lower mass except the exterior. In particular, in the full b=1 construction its ordinary unmarked unit events carry no geometry beyond the letter. Two crossing exceptions suffice for the single exterior position, one on each clock.

## Evaluate

Begin at the identity [response](../exterior/README.md), split by F buckets. Give each pair the corresponding byte as its word. The F ends have one stack per letter, the L ends one stack in physical order. Each band carries a common width and each end points to its opposite. A path now **includes its terminal letter**, even though the transition out through that terminal is still an unknown. This is why the product below has just two operands.

Execute the nonempty levels from high to low. Within one level consume events in L order or the exact reverse. Stability gives the same order in each of the F lists. Before each level the two stacks on the corresponding sides contain exactly the slots of lower levels, the exterior and this level. Higher levels have disappeared. Thus its two skips and width locate the *entire* required pair of intervals, regardless of all changes of spelling and matching at higher levels. Neither cursor has to back up during a level.

1. Set aside the two skips, splitting a band if necessary. This reverses skipped pieces onto a second stack at each clock.
2. At the two heads take the lesser of their widths and the remaining action width k. Split at that amount on each head that is longer. Call the band with the F head X, and the one with the L head Y. If X=Y a closed component has been found. Otherwise consume X's F end and Y's L end. Join the outside ends with **X Y** and deduct the amount from k. Continue to zero. A new outside end may be used again in the same action.
3. At level completion move the remaining pieces onto the set-aside stacks too. Exchange roles of the stacks. The next level can already be read backwards. At a split one of the two ends may be on a reversed stack. Preserve the leading handle in *its own* direction on each end. If directions differ use crossed pairings. No neighbour is searched or moved to locate either new handle.

The invariant follows from [successive disclosure](../insert/README.md). The last letter of X is exactly the unconsumed letter of the F queue. Giving X that last letter in advance removes the separate centre action. Each live pair remains in the same F list or inherits the far F list of Y. Width times word length sums to n throughout, including the remaining terminal steps. In an acyclic partial system a response band describes precisely one itinerary of acquired strips ending at one terminal letter. The membership of the next unacquired run is unnecessary. In particular the old [nearest-earlier indexing](../nearest/README.md) and [batch prealignment](../batch/README.md) are both dispensable.

Leave one exterior or many. Read the two final orders with their actual directions and convert each common band's ends to exterior ordinals. Follow the externally supplied queues by ordinal. Check that the primary first returns at exactly the exterior size, reject a hidden component, spell the word grammar in forward order, finish the finite RLE1 parse and check bytes and CRC. In the singleton case this visit emits the only word. One can interpret the same products with lengths, checksums or [substituted labels](../diagonal/DIAGONAL.md), with explicit additional splits if the labels change. Those refinements are not free. This test uses scalar RLE1 on the actual traversal of the grammar and is for trusted fixture tapes. It declines short cycles rather than implementing the production repeat/truncate path.

## Measurement

[Tests](run.cpp) on arbitrary tiny marked columns including multiple orbits and long overlapping runs, plus seeded cases. All 101,820 are compared for admission against a dense walk and finite scalar parse. 42,897 detect a closed internal component, 26,086 finish. At 61,626 intermediate stages check every physical entrance, terminal, letter and coverage on a full marked lap by an independently computed dense projection. All eight combinations pass on all 431 pinned blocks with matching output bytes and CRC. At cutoff 16 the count of terminal-refined bands matches the [native audit](../diagonal/audit.csv) individually on every large block. This is a count comparison with the native object. The independent intermediate tests check actual words.

[Large blocks](run.csv), across 233, including 15,141,602 original runs, 209,697,662 encoded letters, 209,691,304 output bytes. The maximal number of interval joins for any individual action was 11 at b=1 and 17 at b=2, across the cases below. This is empirical. The [ladder](../insert/README.md) warns against using widths alone as a general complexity theorem.

| Cutoff | b | Actions | Exterior | Binary products | Splits | End moves including reversal | Final bands |
|---|---:|---:|---:|---:|---:|---:|---:|
| 16 | 1 | 755,021 | 26,567,581 | 978,117 | 1,785,442 | 4,628,930 | 827,858 |
| 16 | 2 | 755,021 | 26,567,581 | 1,055,411 | 1,862,736 | 2,637,680 | 827,858 |
| 4 | 1 | 1,814,297 | 17,059,348 | 2,292,560 | 3,917,967 | 10,161,870 | 1,645,940 |
| 4 | 2 | 1,814,297 | 17,059,348 | 2,474,644 | 4,100,051 | 5,507,651 | 1,645,940 |
| 1 | 1 | 4,289,869 | 10,851,749 | 5,307,356 | 9,024,928 | 16,547,484 | 3,738,105 |
| 1 | 2 | 4,289,869 | 10,851,749 | 5,549,271 | 9,266,843 | 11,907,528 | 3,738,105 |
| 0 | 1 | 15,141,385 | 233 | 16,158,872 | 16,138,572 | 16,511,979 | 233 |
| 0 | 2 | 15,141,385 | 233 | 17,056,823 | 17,036,523 | 5,753,265 | 233 |

The width law affords some choice. At b=2 one extra million or so products at full resolution saves more than ten million movements. But a count of products underprices both building and expanding a grammar. In the b=1 full run, 11,832,897 products have width one. The compiler performs 49,941,210 additions in the explicit two low-mass sums before accounting for trailing amounts. The experiment keeps a 16-byte event even for a unit, two 20-byte side records for each created vertex and a 12-byte record per product. Retired records are retained. The direct scalar consumer follows individual grammar edges down to single bytes.

Run `bash research/synthesis/levels/replay.sh "$w"` at the root with w from the [fixture script](../diagonal/replay.sh).

## Physical decision

[Bill](bill.cpp), [inclusive receipts](bill.ir), [totals](control.bench). Development VM, GCC 14.2 and Callgrind 3.24. Collection begins at the Huffman symbols supplied by the checker, charges digit and MTF work, allocation, compilation of the program, building, reconstructing both band orders and the external queues, grammar interpretation and RLE1. It excludes extracting Huffman symbols, final CRC, comparison, capacity measurement, and destruction after emission. A Valgrind brk growth warning appeared. All outputs, capacities and folds agree with the native checks.

| Inclusive instructions | Full, b=1 | Above 16, b=2 |
|---|---:|---:|
| Compile | 2,473,180,958 | 1,628,287,038 |
| Build | 5,049,558,724 | 479,012,561 |
| Deliver | 10,810,597,591 | 11,857,999,687 |
| Total including surrounding code | 18,348,092,705 | 13,979,986,672 |
| Largest program and builder capacity in bytes | 18,174,580 | 2,235,420 |

Reject both implementations as physical decoders. For scale the [Rust Open receipt](../../composition-probes/exchange-seat-a/open-stages/stages.csv) charges 2,172,827,420 instructions excluding harness zeroing. Boundaries and builds differ. Comparing only the 479 million with that implementation's 668 million for induction would omit acquisition of the two skips, reconstruction of the paired orders and spelling. The full version does show why avoiding the sort alone does not suffice. The five billion instructions for building its words use no sort and no dense permutation. The next test must include spelling, ordering and a realistic handoff together.

To reproduce the optional screen in this directory, set w to the fixture directory. The two numbers on the command line are cutoff and b.

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -g -DNDEBUG -mavx2 -mbmi2 -I"$inc" bill.cpp -o /tmp/levels-bill
for x in '0 1' '16 2'; do
    valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file=/tmp/lev${x% *}.cg /tmp/levels-bill "$w/blocks" $x
    callgrind_annotate --inclusive=yes --auto=no /tmp/lev${x% *}.cg | head -45
done
~~~
