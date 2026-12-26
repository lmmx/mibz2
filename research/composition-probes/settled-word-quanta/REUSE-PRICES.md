# F31. Which existing proof can avoid the next edit?

The [42-option ranking](results/f31/train.tsv) and its
[component costs](results/f31/train.json) start from the same
[Offset comparison](WINDOWS.md). Keep the original set of
accepted Programs and stop at the same logical edit on
failure. Keep the complete RLE1 search and both validation
guards. The question is what to do between validation and
the later scan for an edited word's CRC contribution. No
new time samples. This list is fixed before changing the
editor or looking at held command sequences.

## Costs on the previous editor

The [baseline paths](edit_paths.py) start with the original
binary at the first stop test. Count a source lookup and setup,
then all count operations and any copy, fill and append call
sites. Count the common suffix and edge commit through the
backedge. Separate the final operation, where no comparison
to the next row is necessary. The steps after loading a hit
have a 2 by 3 split. The gap before the position can be empty.
The count can require zero copies, a single store or a fill.
Exclude growth, exceptional exits, alignment padding outside
the executable path and the internals of helpers. Include
alignment instructions reached on the path. The 14 resulting
[classes](results/f30/editor.json) reconstruct every accepted
edit, even when spelling later falls back.

| Ordinary command | Training | c07 | c06 |
|---|---:|---:|---:|
| Mean issued instructions D | 184.88 | 184.44 | 183.76 |
| Mean issued instructions J | 194.09 | 194.32 | 193.67 |
| D share on adjacent exact repeats | 79.07% | 55.39% | 59.46% |
| J share on adjacent exact repeats | 79.02% | 55.35% | 59.44% |

A no-copy, zero-count hit has 43 / 44 instructions on D / J.
A copy and a fill take 83 / 86. Save only what is actually
removed. Leave at least 30 original instructions per skipped
command for updating the length, logging the original edge,
setting the new edge and advancing the cursor safely. For a
buffer comparison charge the construction first. It saves
only a part of the final slot path. For a seed-only comparison
all these costs remain.

## Best in each strategy

Every time column is in ms. Free is the opportunity before
added costs and discounts, scaled to x4 at ten workers. Added
is new CPU work normalized to x1, the same in both layouts
under these paper assumptions. Increments are paid x4 changes
over Offset, positive for less estimated time. The final
column charges the higher miss exposure.

| Best | Matches | Fewer heads | Free D / J | Added x1 | Increment D / J | Higher D |
|---|---:|---:|---:|---:|---:|---:|
| NextZero | 5,760 | 4,210 | 0.11784 / 0.12082 | 0.05325 | +0.06520 / +0.06732 | +0.06435 |
| OneElseFull | 5,836 | 4,286 | 0.11922 / 0.12224 | 0.05635 | +0.06510 / +0.06724 | +0.06416 |
| PriorZero | 5,760 | 4,210 | 0.11784 / 0.12082 | 0.05543 | +0.06444 / +0.06656 | +0.06341 |
| TagZero | 5,760 | 4,210 | 0.11784 / 0.12082 | 0.06863 | +0.05985 / +0.06197 | +0.05873 |
| OrderedZero | 5,836 | 4,286 | 0.11922 / 0.12224 | 0.07785 | +0.05762 / +0.05976 | +0.05668 |
| LastTwo | 5,767 | 4,216 | 0.11793 / 0.12091 | 0.09058 | +0.05227 / +0.05439 | +0.05067 |
| ByPosition | 4,903 | 3,405 | 0.10857 / 0.11111 | 0.08899 | +0.04617 / +0.04798 | +0.04387 |
| EqualBytes | 5,842 | 4,290 | 0.06727 / 0.06794 | 0.07411 | +0.02201 / +0.02248 | +0.01868 |
| SeedSame | 1,446 | 0 | 0.03583 / 0.03583 | 0.03137 | +0.01455 / +0.01455 | +0.01334 |

Every leader saves 37,905 CRC vectors on training. The
differences come from the editor and the proof. The best
three are separated by less than 0.0008 ms in the weaker
layout, well below plausible cost uncertainty. The leading
D opportunity divides into 0.12035 x1 CPU ms of caller work,
0.04798 of payload and slot traffic, 0.02869 of setup and
0.08608 of CRC work. Editor and payload are 59.5% of this
total. With ordinary rates, 15% discounted savings, all
charges and the overlap correction, NextZero adds 0.06520 ms.
The total J estimate becomes 0.74893 ms over stock. Full
stress reverses it to −0.85474 ms.

## Choices fixed for compilation

* **NextZero** finishes the first one-hit edit, then examines
  following commands. Require the same immutable source and
  position and again exactly one operation. If the replacement
  is shorter by one, that count was zero. Otherwise require
  the same letter. After a successful group all its edges
  point to the first new ID. The ordinary short reclassification
  still runs once per edited row.
* **OneElseFull** has the same singleton rule and checks all
  ordered positions and letters for any longer list, including
  the end of the row. A mismatch leaves the candidate command
  entirely unconsumed. It saves 76 more creations and 6,612
  more tape bytes, with the same edited large seed count.
* **PriorZero** carries the preceding one-hit key into the
  start of the next iteration. No reuse after a multi-hit
  command. The previous zero can again be certified by its
  length change. This has a different live set and branch
  shape from consuming a run after committing a new entry.

Rank one leader per strategy by smaller paid gain on D or J.
Require both total and increment positive. The third also
needs 85% of the first gain and a positive higher-exposure
case. All [three selected](results/f31/choice.json) meet it.
The best weaker increment is inside +0.02 to +0.13. Do not
select by the later held split.

## Debits and transfer

[Rule definitions](reuse_rules.py) test exact equivalence
at the stage where each fact exists. [The event cost](reuse_prices.py)
charges every lookahead, including mismatches. It counts
complete list comparisons, boundary and zero tests, startup
and match continuation, alternate slot numbering, any
additional proof storage and memory traffic. Reserve 12
issued slots per hit and once per nonempty Program for
earlier compiler changes, eight per ordinary retained row,
one per logical stop plus two at initialization. Charge
excess later. Count 0.60 of one miss on exposures derived
from changes of outcome, minority counts or ends of runs.
Use 1.00 in the higher case and the prior 90% / 125% total
stress separately. Each displaced LONG address carries
possible extra line costs at F25 rates. Charge the two
additional split head loads and a length-line lookup, one
possible split per continued line, and possible extra loads
on preparation and raw fallback. No improvement for better
locality. Keep gains from CRC reads and products separate.
The existing output visits have exactly the same true bytes.

On [c07](results/f31/c07.tsv) and [c06](results/f31/c06.tsv)
all three save **zero** edited CRC products. Only 1 of 358
and 8 of 368 Programs use the full fast treatment. The editor
runs on all of them. Its modelled x4 increments are +0.015
to +0.022 and +0.021 to +0.028, respectively. The full costs
still lose against stock on c07. Never transfer these increments
to Wikidata.

[Cross-check](results/f31/audit.txt) reconstructs all three
choices directly from the hit lists, each ledger's gross
charges and margins, and the ordering. No new decoder exists
at this selection checkpoint.

```sh
python3 "$p/edit_paths.py" --paths
python3 "$p/edit_paths.py" --split train c07 c06
python3 "$p/reuse_census.py"
python3 "$p/reuse_prices.py"
python3 "$p/reuse_prices.py" --split c07
python3 "$p/reuse_prices.py" --split c06
python3 "$p/reuse_audit.py" train c07 c06
```
