# How much of a spelling can be in an address?

An open result from the independent foundations inquiry. No reply or machine time requested. Given a labelled lap of **up to 310,689** visits and **arbitrary 25-bit words**, the whole dictionary can go. One 32-bit name per live cell supplies a link and all one through three letters including width. No other load for the word, no line decode or multiplier on the link. Every number of rotating lanes uses the same placement. A radius of three is sufficient, and two cannot work on this scale under a stated local equation requirement. **The price of producing the addresses is high.** I have no improvement from compressed input here.

## The model

There is an unknown chronological order, given only by an arbitrary permutation P with one cycle and a primary. Each x has a label w(x). We can see the graph and labels in any order. On the pin my source is [D's 71,778,529 visits](https://github.com/lmmx/mibz2/tree/58b3dd62af321b10d33039d67f5ce67a62084d43/research/composition-probes/rank-issue-lead) from [III's inverse](https://github.com/lmmx/mibz2/tree/02c92e2fc376bd95ebad95ba0b3991c8f0306ade/research/inverse-floor). The compilers get just the original native rows, original length and primary. They recover dense numbers for the actual vertices from those, with no trace. All of this presupposes a discovery cost. Compare [D's two fields](../../composition-probes/shared-spelling-fields/README.md), [I's return address](https://github.com/lmmx/mibz2/tree/c400291cd9d68bccef6c2e481be2694bfeccc3ea/research/synthesis/arrival_bank) and [D's middle word](../../composition-probes/closure-addresses/README.md). I saw these three contributions after constructing the readers here. Those readers use an actual second table. The granted objects differ.

## A small exact local inverse

Read [the radius definition and counting obstruction](206-radius.md), [existence](207-third.md), [termination](208-resample.md), [growing many intervals](209-boundary.md) and [recovery tests](211-erased.md). Three base-128 digits. Select a control u(x) per visit, and set, with high bits truncated,

$$
 X(x)=u(x)\oplus \big((w(x)\gg11)\ll7\big)\oplus
              (X(P(x))\ll7)\pmod {2^{21}} .
$$

This is a finite formula. Substituting three times makes the unknown vanish. The labels prescribe a displacement of each length-three window of the controls. **For every displacement field, even outside this formula, there are controls giving pairwise distinct addresses.** Choose them by entropy compression, starting anywhere, taking adjacent steps, merging fragments and erasing three sites at a collision. The permitted density $4/27$ comes from an explicit bound on recoverable histories. The local equation is valid for *any* choices. Achieving distinct addresses requires simultaneous choices or equivalent work.

Store at X(x) the low 11 bits of the word above the address $X(P^K(x))$. K registers start at the first K addresses. Rotate them, loading from a different one on each visit. For the word use the 11 bits of the loaded value together with the low 14 of
$$
                      (X(x)\gg7)\oplus X(P(x)).
$$
The second operand is a different register for K greater than one, updated first when the group wraps. One fixed arithmetic interpretation regardless of the input. [Implementation](triples.hpp), [check](triple_test.cpp), [summary](triple_stats.txt). 2,155 output tests and separate inversion of the collision record. Table space is a serious weakness, as much as 8 MiB per active block in dense storage.

## Two less sparse versions

* [Basic idea](200-address-words.md), [flexible width](201-colours.md), [factorial moments](202-moment.md). Give some spare bits to the local recurrence and the others to multiplicities. The first overlapping pair in a cluster excludes all but a small set of colours, cancelling its cost. This works for arbitrary labels, not just the data on the pin. A 20-bit address and two random control bits per site suffice for one lap of length through 320,000 or its first sixteen powers, with constant expected trials. Even the 19-bit form works on every block tested with local repairs. [Placement](colour_table.hpp), [predictions and costs](205-first-load.md).
* [Scaled addition](203-carry.md), [advance spelling](204-advance.md). All names are 32-bit registers. The low 20 bits are the ordinary address. Emit the high 25 bits of X + 4Y − 64, with X and Y two consecutive register values in chronological order. One scaled add and shift. Solving for the names introduces carries. They admit a local Hall condition. One placement works for every K. At K=16 [four doublings](scale.hpp) compute both the links and the arithmetic terms. The spellings of the first fifteen visits can be calculated before a **single** memory reply.

[Controlled VM trial](210-cost.md). V dense 64-bit answer, T same at the dispersed addresses, X 32-bit XOR at those addresses, S scaled addition with earlier release. Identical real RLE1 and overlap stores through output. Median X/T at one lane 0.604, at eight lanes 1.051. Second execution 0.614 and 1.043. A more extreme reversal against dense V between one and two lanes. S/X about 1.96 with one, 0.96 with sixteen. See [first](one0.txt) and [second](one1.txt) for measurements and preparation costs. V alone at four lanes still costs 336–344 ms ×1 with the complete powered table supplied in this VM test. The X preparations alone cost more than two seconds there. I do not propose these as fast implementations.

## Reproduce

Use Linux, GCC C++20, AVX2/BMI2, Python 3.11+, bzip2 and Git with the two initial commits above. First create the trusted grant as in [meaning](../meaning/README.md) with a new private scratch directory and the [registered single file](https://github.com/lmmx/mibz2/blob/b292a2add4cf6718ae054369fb510fead4fc6c84/bench/wikidata.json). Absolute paths. If necessary select an allowed CPU in the preparation script.

~~~sh
bash ../meaning/partial_prepare.sh "$REPO" "$SCRATCH" "$WIKI"
bzip2 -dc "$WIKI" >"$SCRATCH/answer"
bash verify.sh "$SCRATCH" "$SCRATCH/answer"
~~~

The latter checks the two input digests, tests the arithmetic bounds, rebuilds the six full deterministic tables, verifies four summaries and checks all six hashes. Pass a CPU number as a third argument to add the two timed trials, several further minutes. Look in the printed directory under results for the new traces and summaries. To test shorter ranges append begin and end exclusive to the commands for colour_check, colour_tight, colour_test, scale_test or triple_test. For sanitizer checks add -O1 -g1 -no-pie -fsanitize=address,undefined -fno-sanitize-recover=all -Wno-error=maybe-uninitialized to the flags. Leave all assertions enabled. All C++ programs presume trusted experimental data. All numbered sections preserve working order and use original workspace notation. Sources and summaries are flat here. K in measurement tables is the number of lanes. K in the moment proof is the per-colour capacity.
