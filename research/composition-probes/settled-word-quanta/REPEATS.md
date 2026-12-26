# F30. Many edited rows describe the same word

Most of the [raw words](SEAL.md) with an interior count
can occur many times. The [interval editor](../../../src/open/interval_rle.rs)
orders counts by row, then by position in the source word.
Each affected row gets one new spelling and one new number.
The [earlier interval result](../../../frontier/deltas/2026-12-15-bwt-interval-rle1-tilecrc-spell.md)
already distinguished 12,026 count operations from 11,465
edited commands across 233 Programs. Here the question is
how many distinct replacements the commands need.

## Three independent checks before choosing a policy

1. [Start with output](repeated.py). At each edited command
   find its original word ID from the pre-edit bands. Match
   its dense suffix ID to the unique visit in the tape. Copy
   its exact final bytes from the framed libbzip2 result.
   Use the true width even for an empty edit. Compare the
   bytes to earlier commands in the same Program.
2. [Observe the editor](hit_control.py) at a60552acc7 after
   validation. Preserve each ordered position and replacement
   letter, source multiplicity, number of bands and first
   span. Reconstruct the replacement locally. Check every
   original edge target, replay all source counts and require
   the complete [F27](DECLINES.md) default trace. The
   [two layouts](results/f30/hits.jsonl) agree on all three
   inputs, including the ordered hit witnesses.
3. [Save original words](hit_values.py) only for the IDs
   actually named by this scan. Require the earlier witness
   to match byte for byte. [Replay again](value_counts.py)
   in Python from those words, with count values taken at
   the actual positions. Check against the output from step 1.
   This also separates replacement letters attached to a
   zero from genuine changes in the result. These are
   temporary verification traces, never a decoder input.

Use training and two existing external probes only. Keep
held Wikidata and six additional streams for the subsequent
test of policies fixed in advance.

| Output comparison | Wikidata train | c07 | c06 |
|---|---:|---:|---:|
| Accepted Programs | 117 | 358 | 368 |
| Distinct edited rows | 6,370 | 28,307 | 29,200 |
| Edited words over 128 B | 1,624 | 575 | 395 |
| Edited output over 128 B | 649,729 | 166,571 | 115,149 |
| Same source and result earlier, by large bytes | 96.26% | 92.11% | 94.27% |
| Same source and result on previous edit, by large bytes | 95.89% | 91.73% | 93.53% |
| Adjacent same source, different result, all widths | 67 | 3,533 | 2,525 |
| 129+ entries used at most once, by count | 25.92% | 17.25% | 15.89% |
| Their share of visits to 129+ entries | 1.20% | 1.00% | 0.88% |

The first two forecasts were at least 50% and 25%. The
low-use forecast was 5–40% of entries, under 20% of visits.
All three inputs meet those bounds. See [training](results/f30/repeated-train.json),
[c07](results/f30/repeated-c07.json) and [c06](results/f30/repeated-c06.json).

## The proof has to include the count operations

The [training hits](results/f30/scripts-train.json) include
6,448 operations on 6,370 commands. Their longest run of
identical source and ordered operations covers 468 commands.
The original word alone agrees with the preceding edited row
5,903 times. Only 5,836 have equal output. In each of the 67
exceptions even the count positions agree. The incoming
letter matters when a quartet begins before the source.

For a validated command, write its replacement as consecutive
unaltered slices separated by runs of `w[j]` copies of the
hit letter. The hit positions consume exactly one source byte
each. The immutable source ID and the ordered list of positions
and letters determine the complete result. At zero-based position
four or later, an interior hit has four preceding copies of
its own letter in the source. A hit whose count is zero emits
no letter. Never discard a position. Keep every guard that
could have rejected the original hit before any reuse.

| Training opportunity under exact source and hit equality | All 117 | Fast 113 |
|---|---:|---:|
| Adjacent redundant commands | 4,979 | 3,481 |
| Single-operation subset | 4,903 | 3,405 |
| Duplicate edit-buffer bytes | 666,245 | 626,805 |
| Duplicate bytes appended to LONG tape | 647,721 | 622,117 |
| Duplicate seed bytes | 623,000 | 601,503 |
| Duplicate 16-byte CRC vectors | 39,302 | 37,905 |

Only the fast column can save head and edited-CRC preparation.
The other four still build the dictionary. Even in the fast
column, reusing an edited ID does not eliminate any output
visits, page exits, CRC jumps or exact-ending work. It can
eliminate the second production of a spelling, its duplicate
suffix slot and a second scan to generate its seed.

Every one of the 1,557 large adjacent identical training
edits has a single interior count. They account for all
623,000 available large adjacent bytes. Of the equivalent
152,793 bytes on [c07](results/f30/scripts-c07.json), just
42,129 have a single count. Of 107,700 on
[c06](results/f30/scripts-c06.json), 61,975 do. The initial
forecast of at least half misses c07. Identical ordered
lists of any length cover every adjacent large byte on all
three streams. Test both constructions. Preserve a separate
limit on logical edited rows even if the physical number
of new entries shrinks.

The [source witnesses](results/f30/values.jsonl) agree in
both layouts. Replay with a zero count normalizing only the
letter closes all 857 gaps on [training](results/f30/values-train.json),
all 5,667 on [c07](results/f30/values-c07.json) and all
5,949 on [c06](results/f30/values-c06.json). On training
those extra opportunities are empty edits. A subsequent
three-byte check could be local for 1,355 of 1,557 repeated
large counts, but a guard that requires a look across the
edge cannot share that proof. The [next list](REUSE-PRICES.md)
keeps every existing validation.

## Reproduce

Run the control and F27 trace first. Using the shell variables
from [the control](CONTROL.md), with `SQ_DIR` on scratch,

```sh
python3 "$p/repeated.py"
python3 "$p/hit_control.py" > "$SQ_DIR/f30-hits.out"
python3 "$p/hit_audit.py" hits
python3 "$p/script_counts.py"
python3 "$p/hit_values.py" > "$SQ_DIR/f30-values.out"
python3 "$p/hit_audit.py" values
python3 "$p/value_counts.py"
```

Search at a60552acc7 with separate terms on each line,
including the earlier stopped mechanisms.

```sh
for terms in \
    'raw multiplicity' 'seal frequency' 'hit count' 'one visit' \
    'one-shot long' 'single visit' 'singleton CRC' 'LONG once' \
    'LONG multiplicity' 'one start' 'unique LONG' 'rare LONG' \
    'head amortization' 'projected reuse' 'head preparation' \
    'head table' 'source head' 'hot head' 'staged head' \
    'hot prefix' 'length class' 'length threshold' \
    'CRC admission' 'snapshot reuse' 'late seed' \
    'word popularity' 'per-word CRC' 'raw seed' 'bypass seed' \
    'inline head' 'stack forwarding' 'skip copy' 'seed price' \
    'CRC threshold' 'RLE edit CRC' 'seed amortization' \
    'LONG frequency' 'construction multiplicity' 'observed once' \
    'singleton word' 'long source' 'terminal slot' \
    'selective jump' 'one-time prefix' 'same edit' \
    'repeated edit' 'shared edit' 'identical edit' 'edit reuse' \
    'edit dedup' 'repeat edited' 'duplicate count' \
    'hit grouping' 'identical hit' 'edit cache' \
    'count replacement' 'alias LONG' 'precompute replacement' \
    'interior edit' 'edit once' 'RLE1 dedup' \
    'source deduplication' 'expanded word' 'alias after edit' \
    'raw alias' 'source repetition' 'merged count' \
    'grouped edit' 'fold identical' 'count signatures' \
    'adjacent edits' 'edit streak' 'pair edits' 'same expansion' \
    'interior count' 'replacement dedup' 'shared payload' \
    'alias literal' 'replacement slot' 'memo edit' \
    'memoize word' 'revert list' 'reuse expansion' 'LONG hit'
do
    python3 frontier/tools/frontier.py evidence --limit 22 $terms
done
for terms in \
    'singleton' 'frequency' 'seed' 'amortization' 'reuse' 'once' \
    'head' 'LONG' 'CRC' 'moment' 'threshold' 'precompute' \
    'cache line' 'source' 'alias' 'allocation' 'edit' 'dedup' \
    'overlap' 'twin' 'replacement' 'memo' 'repeated' 'expansion' \
    'interior' 'hit' 'signature' 'RLE1'
do
    python3 frontier/tools/frontier.py evidence --source dead-ends --limit 95 $terms
done
```
