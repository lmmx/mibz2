# F20. Keep the source of each CRC jump and shorten the close

[Selection](TILE-PRICES.md) preceded these three experiments.
[Compact](results/f20/decision.json) wins the incremental screen.
Its projected gain over Offset is **0.059 / 0.070 ms** in held
D / J. The smaller result is inside −0.04 to +0.10 ms. The
original paper value was 0.084 ms. The complete held projection
against the stock baseline is 0.765 / 0.533 ms. All three turn
negative under stress. This projection does not establish
physical speed. [The registered comparison](i9/README.md)
remains the original FIUW8 pair only.

## What an action already proves

The speller commits one action per word longer than 128, carrying
the post-edit length, the dictionary code and the output start
relative to a tile. If the tile fits 65,535 bytes and the output
has room for a 65,599-byte window, [the fold](framed.rs) borrows
one window containing the tile. It backs up the base on late
tiles. One additional eight-byte action, at index at most 510,
ends the last gap at the true committed length. Its code is never
dereferenced. Oversized or short-buffer tiles use the previous
checked fold. A zero-length tile with any marks is refused.

Write \(a\) for a word end, \(b\) for the next start, \(o\)
for the tile origin in the window, and \(r=(b-a)\bmod64\).
Since the word alone committed at least 129 bytes,
\(64 \le o+a+r \le o+b \le 65{,}599\). Both group starts
\(o+a+r-64\) and \(o+b-64\) fit u16. Only those starts are
narrowed. The end of the slice is formed again at full width.
The first shuffle masks away the overlapping bytes. The remaining
full groups begin exactly after the remainder, including when
there are no remaining groups. The word shift plus remainder
lies in 129 through 16,447, so subtracting 128 before a 14-bit
mask loses no bits. None of these facts depends on a bound learned
from Wikidata.

## Closing four lanes

* **Range** does the old 64-byte reduction once per marked tile.
* **Compact** works directly on the unreduced state. Shift the
  first three lanes by 48, 32 and 16 bytes modulo the decoder's
  CRC polynomial. The six half-lane products must be accompanied
  by a seventh for the arbitrary high half of lane four. XOR
  the low half of lane four as-is. The product of a 64-bit
  integer and a 32-bit field element has degree at most 94 here.
  The combined high part has at most 31 bits, so one more product
  fits the remaining term into 64 bits. Reduce the resulting eight
  bytes with the existing CRC update. The seven-product forecast
  missed this final product. It was corrected before building.
* **Carry** retains all four lanes across tiles and reduces on
  return. When a tile cannot be represented, first close the prior
  state, invoke the checked original, and initialize from its
  answer. Even a tile with no marks must preserve the incoming state
  and apply its prefix correctly. Account for every such call,
  including the extra copy and the outer cursor changes.

The logical polynomial counts and the actual instructions on
an optimized zero-lane path measure different things. The
[count predictor](handoff_counts.py) uses the same logical
convention as the observer. The [loop graph](handoff_routes.py)
uses unobserved release builds. Do not count the savings twice.

## Results

| Policy | Jump D / J | Close or save | Train gain D / J, ms | Held gain D / J, ms | Held stress total D / J, ms |
|---|---:|---:|---:|---:|---:|
| Range | 62 / 63 | 234 | 0.049 / 0.060 | 0.046 / 0.057 | −0.741 / −1.083 |
| Compact | 62 / 63 | 80 | 0.063 / 0.074 | 0.059 / 0.070 | −0.732 / −1.074 |
| Carry | 64 / 65 | 13 | 0.044 / 0.057 | 0.041 / 0.054 | −0.758 / −1.097 |

The predicted jump bands were 55–66 and 56–69. The two regular
paths cost 27 and 28, within 27–29. The 80-instruction close
and 13-instruction state save hit 40–90 and under 35. Group,
seed and producer paths incurred no additional debit. The
[whole emit loop](results/f20/emit.json) matters. On held D,
Carry saves another 67 slots per marked tile but pays two more
per jump, 341,372 extra outer instructions over Offset and a
last close. Compact adds 163,546 outer instructions. It beats
Range on all four cells. Carry beats it on none. Even with
no credit for retiring stock unmarked work, Carry's increment
stays positive, at 0.039 / 0.052 on held.

The outer forecast of 0–6 extra slots per page and 8–36 per
framed tile has misses. For Compact the ordinary and segment
page transitions add 2 and 3 slots. Marked transitions add
another 17 and 16. A J final marked tail adds 39 in total.
Carry adds 7 on a segment transition without any close. Its
last page including a full close adds 231–261 slots depending
on layout and flush path. All are counted at actual frequency.

The [final decisions](results/f20/decision.json) reproduce all
12 preliminary [compiled estimates](results/f20/static.json)
unchanged. With 3,042 / 2,856 marked tiles in the training and
held sets, Compact spends 24,336 / 22,848 extra logical products.
That leaves 44.43% / 39.36% fewer output reads and 41.10% / 35.83%
fewer products than stock. The latter benefit reverses at c02,
c05, c06 and c07, where few Programs qualify. Only 6 of 350
Programs on [new c02](results/f20/fixture-c02.txt) qualify, or
1.71%. Across the six independent chunks, Compact's read savings
range from 0.14% to 1.38%. No reweighting of the held split.

## Verification

[All twelve release checks](results/f20/exact.json) match the
predicted events for every block on Wikidata, c02–c07 and
Wikidata x4. Each compares bytes, CRC, accepted routes,
compressed endpoints, direct and fresh public output. The
[synthetic suite](frame_edges.rs) adds 1,537 lane states and
579 ordered tile calls, basis vectors for all 512 bits,
maximal supported words and windows, fallbacks and refusals.
The original 452 assignments and [425 malformed and mutated
cases](results/f4/cases.tsv) agree.

| Code | AOT transcript | Portable transcript |
|---|---|---|
| Range | [D and J](results/f20/range-aot.txt) | [D and J](results/f20/range-portable.txt) |
| Compact | [D and J](results/f20/compact-aot.txt) | [D and J](results/f20/compact-portable.txt) |
| Carry | [D and J](results/f20/carry-aot.txt) | [D and J](results/f20/carry-portable.txt) |

A [separate assertion build](results/f20/debug.txt) for
Offset, Range, Compact and Carry used test-profile overflow
checks, CPUs 0 through 3 and two test workers. Each passed
352 library and 14 decode tests and the additional ignored
Wikidata x4 acceptance test, with 932 Programs and 838,800,784
output bytes. Seven library cases were ignored in the general
run. The x4 test was then run explicitly.

Reproduce after [F17](BATCH.md), [F18](WINDOWS.md) and the
c02 fixture. Use the census executables for both source pins
and all four Offset verification builds. The scripts check
the pinned compiler and
lockfile. Generated trees and input data live in `SQ_DIR`.

```sh
python3 "$p/lab.py" --chunk c02
python3 "$p/page_reference.py" observe --corpus c02
python3 "$p/page_reference.py" reference --corpus c02
python3 "$p/handoff_ends.py"
python3 "$p/handoff_mix.py"
python3 "$p/handoff_counts.py"
python3 "$p/handoff.py" code > "$SQ_DIR/f20-code.out"
python3 "$p/handoff.py" verify
python3 "$p/handoff.py" verify --portable
python3 "$p/handoff_counts.py" --verify
python3 "$p/handoff_routes.py" > "$SQ_DIR/marked.json"
python3 "$p/handoff_emit.py" > "$SQ_DIR/outer.json"
python3 "$p/handoff_screen.py" --routes "$SQ_DIR/marked.json" --emit "$SQ_DIR/outer.json"
```
