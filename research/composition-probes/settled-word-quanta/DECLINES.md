# F27. A short word can live in a head

The [explicit continuation fields](EXTENTS.md) did not remove
enough charged work. Offset also computes raw CRC contributions
on Programs that subsequently fall back. A short of width w
receives the next available address in class w. Once a class
fills, every further word in it already has a valid slot in the
ordinary suffix. The later width check currently discards all
the fast work for that Program.

The first question was where a guard could see the failure.
The stronger question is whether to fail at all. A 128-byte
head already stores initialized payload and the exact output
length up to 16,384. A 0–16 byte payload fits. It would take the
existing suffix branch and the same length test. The continuation
test still produces a CRC action exactly when the length exceeds
128. No marker or new case is required in the fast consumer.
This also applies to a corrected word appended by the RLE1
editor. In that version the final suffix address is already in
the edge and we can delete the post-edit redirection scan.

## Which work is really avoidable?

[The census](decline_census.py) compares every original row to
four Offset binaries by block, keeps attempted work on a decline
and matches [F26](results/f26/expected.json). The 117 training
Programs supplied the prices for Wikidata. Use c07 and c06 for
development of fallback checks. Keep held and c05 through c00
out of ranking.

| Split | Active | Raw class full | Later edit full | Unused products | Of which raw failure | Extra 16-byte short stores |
|---|---:|---:|---:|---:|---:|---:|
| [train](results/f27/train.json) | 113 | 2 | 2 | 3,413 | 1,785 | 2,007,808 B |
| [c07](results/f27/c07.json) | 1 | 357 | 0 | 392,227 | 392,227 | 12,437,792 B |
| [c06](results/f27/c06.json) | 8 | 360 | 0 | 399,219 | 399,219 | 12,725,664 B |

Testing allocated nodes + 256 + 8,704 against the native stop
would avoid 890 wasted products at a loss of three useful
training Programs. It would avoid 385,738 and 384,123 on c07
and c06, at the cost of one useful c06 Program. The occupied
rank limit is insufficient. In every one of these samples the
native payload can represent the actual suffix. The extra
short stores count the packed duplicate including unused words.
The ordinary copies must remain intact for the interval editor,
recovery and scalar emission.

## Reconstructing the suffix without a decoder change

[Use first-assignment order](spill_census.py) from the original
trace. Each dense raw nonliteral short occupied its own ordinal.
Within a width class only the prefix of length w must survive.
The next index advances by ceil(w/4). The last possible start
is 508. Reserve 512–767 for literal ordinals and use index 256
for zero width if returning edits to the packed prefix. Count
every append against the actual stop, including edits that
would later return. A spilled raw word remains at its suffix
address and uses a head even if rarely visited. Each edit has
one final visit, including deletions. Two choices follow.

* **Spill** leaves only overflow entries in the suffix. It
  still walks each edit and tries to put it in a packed slot.
* **Stay** leaves every edit in the suffix. It removes that
  walk. In both options, every chosen short head takes a
  full 128-byte write on the fast path. The exact suffix
  still uses the ordinary slot and exact length.

| Split | Fit / accepted | Raw spilled codes | Visits | Appended overflows | All short heads visited with Stay | Fraction | Min spare IDs |
|---|---:|---:|---:|---:|---:|---:|---:|
| [train](results/f27/spill-train.json) | 117/117 | 128 | 2,769 | 503 | 6,984 | 0.0535% | 6,288 |
| [c07](results/f27/spill-c07.json) | 358/358 | 52,943 | 1,133,879 | 3,246 | 1,161,336 | 1.567% | 6,846 |
| [c06](results/f27/spill-c06.json) | 368/368 | 53,828 | 1,133,686 | 3,483 | 1,162,190 | 1.559% | 6,652 |

These fractions and coverage are in the forecast intervals.
A bad code, a different stream or a later refusal must still
meet the original contract. There is no blanket guarantee that
this many slots suffice.

## Price the counterfactual first

The [independent replay](spill_replay.py) reconstructs the
post-edit page, run and tile geometry in creation and final
order. It first reproduces every old Offset visit, path, action,
CRC product, seed and output count used in the comparison. It
checks the original scan cost on a refusal. For each newly
admitted Program, compute the sum of the original seed work,
late edited seeds, one eight-product step per action or ordinary
64-byte chunk, nine per marked tile entry and stock update
work on every tile without a mark. Each bridge reads 64 bytes
even when it masks all of them. Page order and tile order are
fixed, so these counts do not vary between Spill and Stay.

| If all fit | Read bytes saved | Products saved | Extra fast exits Spill / Stay | Complete groups lost Spill / Stay |
|---|---:|---:|---:|---:|
| [train](results/f27/replay-train.json) | 45.379% | 42.202% | 3,206 / 6,789 | 1,450 / 2,855 |
| [c07](results/f27/replay-c07.json) | 13.303% | 11.894% | 1,115,526 / 1,139,117 | 639,982 / 649,708 |
| [c06](results/f27/replay-c06.json) | 14.010% | 12.608% | 1,115,418 / 1,139,836 | 630,167 / 640,327 |

Reads and products compare with the stock Program path. Exits
and groups compare with ideal packing of all shorts. All
predictions held, including under 0.5% group loss in training.
Training reads and products improved by 0.946 and 0.912 points
over Offset before any spill price.

[The accounting](spill_base.py) reconstructs F12, the compiler
adjustments in F13 and F17, and F18's full mixed CRC arcs on a
given subset. It must reproduce the original F18 training costs
and the held costs when opened. Grant ideal placement on the
new Programs first. This is an intermediate result, excluding
spill costs. In [training](results/f27/base-train.json) that
adds 0.06824 and 0.05635 ms D/J to the x4 estimate. On
[c07](results/f27/base-c07.json) the increments are 2.118 and
1.763 ms, and on [c06](results/f27/base-c06.json) 2.018 and
1.678 ms. External chunk costs use the same output normalization
for comparison. None of those four external numbers is a
Wikidata improvement.

## How much frequency is known?

[Observe the original construction](band_control.py) at
a60552acc7. At the first assignment of a raw, nonliteral
short, take the size of the band. Store it on the observer
side only. On these traces there is one band per such ordinal.
The size equals its occurrences after editing plus the visits
replaced by edits. [Both layouts](results/f27/band-checks.jsonl)
agree event for event. Training reproduces the [initial
observation](results/f27/band-original.json) without the
layout or seed overlays. This is evidence for pricing, with
no decoder correctness dependency on frequency.

| Sample | Overflow pair visits | Multiplicity ≥8 | Singleton pairs in affected Programs | Spilled raw visits, original → reserved |
|---|---:|---:|---:|---:|
| [Train](results/f27/band-train.json) | 2,050 | 1,970 | 217 / 2 | 2,769 → 1,112 |
| [c07](results/f27/band-c07.json) | 1,027,281 | 968,860 | 52,666 / 357 | 1,133,879 → 236,924 |
| [c06](results/f27/band-c06.json) | 974,367 | 920,643 | 51,483 / 360 | 1,133,686 → 264,666 |

[Reservation](band_budget.py) here keeps the last 128
coordinates for bands larger than two in training and 256
for bands larger than four in the external examples. All
three meet the multiplicity and singleton forecasts. In
training the number of heads for overflow entries
rises from 128 to 437.
Each allocation also pays to inspect the band and the
remaining space. A frequency comparison is cheap only
if it replaces a test already paid for at that frequency.

[Replay](band_paths.py) considers 28 complete placements
in training including [online frequency rules](results/f27/placements-train.json).
Leaving the edits in the suffix except empty and single-byte
entries leads to 4,710 short-head visits, of which 132 fall
in the exact suffix. Excluding only empty gives 4,856 and 136.
Both agree with the forecast. Moving an earlier short to a
head can change the time at which later LONGs require exact
spelling. Charge the changed paths as well.

## Evidence and scope

Prior work on [frequency ordering](../overlap-packed-flat-spelling/findings.tsv)
suggested that placement would have to be almost free. The
[one-byte proposal](../../../docs/journal/2026-12-17-neon-moonshots.md)
requires frequency ranking and an escape tape. Here the question
is how to allocate *one existing class* online. The old sparse
short-hash loss in #3501, the large digram table failure in the
A6b redesign and the correlation obstruction for
[selective contraction](../selective-open-contraction/findings.tsv)
give no positive credit. The [dead ends](../../../frontier/dead-ends.tsv)
on sibling spans, twins, standalone copy and sparse CRC stay
closed. Never add a tag, rank lookup, frequency sort, sibling
check, new chase field, restoration from a stored index or
separate spelling from a previous output interval.

Reproduce after F26 with the same SQ_DIR, compiler and fixtures.
All calls below collect events or inspect prices, without any
performance measurement.

```sh
python3 "$p/decline_census.py"
python3 "$p/spill_census.py"
python3 "$p/spill_replay.py"
python3 "$p/spill_base.py"
python3 "$p/band_budget.py" --prior
python3 "$p/band_control.py"
python3 "$p/band_budget.py"
```

Additional evidence searches at a60552acc7 include the following.

```sh
for terms in 'short slot' 'direct table' 'two copies' 'spelling dispatch' \
    'prepare seed' 'front head' 'skip table' 'head layout' \
    'packed literal' 'post edit' 'copy once' 'Program layout' \
    'raw speculation' 'certified front' 'small table' \
    'slot widths' 'sparse materialization' 'eager spelling' \
    'seal cost' 'dual table' 'packed width' 'retained long' \
    'dispatch table' 'short tape' 'MTF edit' 'literal pack' \
    'flat classes' 'fill literals' 'identity bytes' \
    'dictionary copy' 'speculative CRC' 'speculative seal' \
    'early fallback' 'preflight nodes' 'word budget' \
    'occupancy bound' 'short overflow' 'duplicate writes' \
    'preflight dictionary' 'raw flag' 'attempted accepted' \
    'known refusal' 'pay fallback' 'early dense' 'sealed mass' \
    'estimated width' 'fallback price' 'band limit' \
    'empty direct' 'paid refusal' 'rejection cost' \
    'preflight estimate' 'known decline' 'rare admission' \
    'decline signal' 'spill head' 'width overflow' 'fixed head' \
    'short promotion' 'head exception' 'cold payload' \
    'edit scan' 'first class' 'edit redirect' 'empty edit' \
    'word spill' 'redirected short' 'count only' 'zero width' \
    'sparse suffix' 'overfull class' 'exhausted class' \
    'small long' 'dense suffix' 'spelled once' 'slot overflow' \
    'class escape' 'small head' 'promotion inline' \
    'short exceptions' 'empty spelling' 'packed fallback' \
    'unaligned head' 'exhausted dictionary' 'extra head' \
    'cold edit' 'empty code' 'frequency admission' \
    'band frequency' 'short frequency' 'rare word' 'short hot' \
    'spill cost' 'bypass slot' 'width reserve' \
    'ordinal overflow' 'band multiplicity' 'class budget' \
    'word popularity' 'singleton head' 'used once' \
    'frequency threshold' 'hot short' 'word frequency' \
    'dictionary replacement' 'short dedup' 'space stealing' \
    'width budget' 'frequency aware' 'rare ID' 'skip cold' \
    'slot allocation'
do
    python3 frontier/tools/frontier.py evidence --limit 22 $terms
done
for terms in 'short' 'duplicate' 'RLE1' 'spelling' 'packed' 'fallback' \
    'dictionary' 'edit' 'width' 'slot' 'CRC' 'preflight' \
    'unconditional' 'long word' 'short hash' 'alias' 'inline' \
    'word length' 'count edits' 'overflow' 'head' 'sparse' \
    'interval' 'zero width'
do
    python3 frontier/tools/frontier.py evidence --source dead-ends --limit 95 $terms
done
```
