# F33. What can one page code say about the next?

Start with the completed u16 Program. Keep the existing
chase lanes, page boundaries, edits and refusal paths. No attempt
to make a second link lookup cheaper, guess a row, or reuse
another lane's output. This is a different budget from
[piecewise pair composition](../../../frontier/dead-ends.tsv),
where 1.69 retained rows per doubled piece did not reach 6.1.
Packing a doubled map into the L3 walk had only 0.75 ns per
retained row for construction. The
[November forced-chain study](../../../docs/journal/2026-11-18-astra-c-output-first.md)
also found that unsplit images were numerous but small.
A predictable word by itself implies no shift of the successor
rank. Neither sibling tags nor twins transfer here.

[One possible resource](TAILS.md) is the span already copied
after a medium LONG. A word of length 73 writes 128 initialized
bytes. The 55 excess bytes are protected by the old reservation.
If a candidate 20-byte follower could occupy that space, a
successful check of its actual next code could commit 93 bytes
without changing a destination store. A mismatch commits 73.
Before any implementation, find the ceiling even if the answer
were free. The in-memory samples from the completed decode are
diagnostics only. An implementation must obtain any prediction
from this call and verify it at the actual point of use.

## A limit on one guess

[Count](follow_census.py) post-edit IDs, widths, full page boundaries,
and the grouped LONG starts from the Offset reference. For each
block, give every ID the most frequent **eligible** continuation
for free. Credit only a complete in-page match. For a uniform
certificate also require at least two uses and equality over
**all** uses, so an ineligible use also disqualifies this
stronger test. Conditional modes can choose a different follower
when the permissible length changes. The ceilings may overlap
and adjacent pairs may claim the same visit twice.

| Active Programs only | [Wikidata training](results/f33/followers-train.json) | [c07](results/f33/followers-c07.json) | [c06](results/f33/followers-c06.json) |
|---|---:|---:|---:|
| Programs | 113 | 1 | 8 |
| Grouped LONG starts | 776,661 | 6,020 | 65,794 |
| In-page short next | 525,808 | 4,653 | 52,190 |
| Best next ID | 517,055 | 3,615 | 33,106 |
| Uniform, repeated | 122,346 | 749 | 7,679 |
| Both fit in 128 | 548,858 | 4,644 | 53,563 |
| Best pair within 128 | 361,421 | 2,565 | 25,509 |
| Best four-literal sequence | 23,029 | 170 | 1,287 |
| Best short pair within 16 | 2,046,246 | 22,478 | 219,718 |

A short follows 67.7% of grouped LONGs. The uniform test
succeeds on 15.8%. At repeated IDs the modal follower reaches
511,213 of 770,816 or 66.3%. A fixed four-literal sequence
would match only 3.0%. All four forecasts hold. A nonliteral
short is a better predictor than a literal. The best ID after
a nonliteral short gets 1,115,116 of 1,413,345 available pairs.
After a literal it is 1,021,218 of 10,040,521. Looking at
every short has a much larger cost. For a LONG test even
eight instructions per eligible extra visit times 361,421
beats two issues per 776,661 probes. The next question is
how much of the opportunity a cheap sample can identify.

## Sample witness on the stock source

[Check](follow_control.py) that recording the Program restores
every link. For each band, sample the row at the start, at
the midpoint and at the end. Keep the resulting first and
second follower codes in the verification workspace. Check
each destination interval, ID, edit and strictly ordered
successor range, and [replay the entire link sequence](follow_verify.rs)
against the same ordered pages. Require the earlier F30
hit trace and original rows to agree. A raw LONG can occur
in several bands because the dictionary coalesces duplicate
spellings. An edited row can also change the code at any
target. Neither a shared word nor two equal endpoint codes
by itself proves a constant successor.

The [D](results/f33/samples-wikidata-D.json) and
[J](results/f33/samples-wikidata-J.json) observers agree on every
row and ordered page in all 233 Programs. The three development
inputs also agree with F30. The subsequent projections exclude
declines and withhold the second half of Wikidata.

| Source of the guess | [Same ID](results/f33/sample-rates-train.json) | LONG matches | No overlapping pairs | [c07 matches](results/f33/sample-rates-c07.json) | [c06 matches](results/f33/sample-rates-c06.json) |
|---|---:|---:|---:|---:|---:|
| First band's first row | 303,673 | 79,190 | 264,221 | 2,086 | 20,231 |
| First band's middle row | 321,443 | 85,340 | 280,667 | 2,227 | 21,359 |
| Widest band's middle row | 339,312 | 87,829 | 293,231 | 2,152 | 22,679 |

The modal choice exceeds the first by 19%, below the one-third
threshold for further sample collection. First-row matches fall
from 39.1% to 34.7% and 30.7% on the external groups. Choosing
the widest band entails updating the sample at duplicate visits.

## A complete page after taking one extra code

An additional word also moves the next group start. That can
make a previously grouped visit exact or vice versa. Cross-check
the [projection](follow_walk.py) with an [independent scalar
traversal](follow_reference.py) using the raw 256-token page
and every destination guard. Restore the original route
histogram with zero skips, including terminal groups, exact
tails, 64-byte continuations and visits after the first clamp.

| [Wikidata training](results/f33/walk-train.json) | New matches | Skipped LONGs | Skipped shorts | Grouped heads | Exact calls |
|---|---:|---:|---:|---:|---:|
| Offset | 0 | 0 | 0 | 776,661 | 47,944 |
| One midpoint follower | 280,590 | 82,440 | 198,150 | 695,240 | 47,760 |
| Two or none | 162,683 | 60,708 | 264,658 | 716,481 | 47,894 |

The first projection overstated the single policy by 77 visits.
The exact suffix changes in all 113 active Programs. The same
rules suppress 2,111 and 20,551 visits in [c07](results/f33/walk-c07.json)
and [c06](results/f33/walk-c06.json). A matched pair is at
most 128 bytes, which ensures no skipped word owned a CRC
action. The original CRC tile ends do not move. The training
reduction at the old path weights, before any extra charge, is
6.973 / 7.144 instructions per original grouped LONG in D / J.
That clears the five-instruction cutoff for
[pricing a check](FOLLOW-PRICES.md).

## Search and reproduction

The earlier evidence search was run at a60552acc7.

```sh
for words in \
    'forced successor' 'band successor' 'word successor' 'constant successor' \
    'successor code' 'successor pair' 'adjacent words' 'word pairing' \
    'return phrases' 'pair spelling' 'word fusion' 'phrase fusion' \
    'fuse visits' 'forced transition' 'link contraction' 'band contraction' \
    'right extension' 'forced next' 'known next' 'combined word' \
    'coalesce words' 'word coarsening' 'degree one' 'outdegree one' \
    'right unique' 'pair frequency' 'pair token' 'link shortcut' \
    'join bands' 'deterministic successor' 'rank translation' 'local composition' \
    'one band' 'bypass visit' 'continuation band' 'unique next' \
    'same bigram' 'long follower' 'LONG successor' 'byte pair' \
    'RLE phrase' 'prefix follower' 'same successor' 'chase contraction' \
    'pairing links' 'quotient words' 'known follower' 'one successor' \
    'constant code' 'word chain' 'run grammar' 'fuse adjacent' \
    'compound word' 'fused pair' 'interval image' 'extend dictionary' \
    'unary runs' 'common follow' 'return pair' 'shortcut edge'
do
    python3 frontier/tools/frontier.py evidence --limit 28 $words
done
for words in \
    'successor' 'pairing' 'fusion' 'degree' 'deterministic' \
    'adjacent' 'forced' 'contraction' 'chain' 'phrase' \
    'grammar' 'concatenate' 'bigram' 'bypass' 'shortcut' \
    'packet' 'sibling' 'twin' 'coarsen' 'return word' \
    'wire' 'folded link' 'translation' 'unique next' 'shared word'
do
    python3 frontier/tools/frontier.py evidence --source dead-ends --limit 75 $words
done

python3 "$p/follow_census.py"
python3 "$p/follow_control.py"
python3 "$p/follow_rates.py"
python3 "$p/follow_reference.py"
```
