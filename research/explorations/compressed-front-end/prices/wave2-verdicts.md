# Wave 2: text and binaries, what two red teams left standing

Four inventors, thirteen candidates (`waves/wave2.json`, programs in `waves/wave2-src/`). Two red teams worked apart: `check-1` on price, `check-0` on exactness with its own programs. Model cycles, one worker, one
block, no limit on the shared cache; nothing built or timed. `text` and `cargo` are block 11 of each. Secondary targets: none of this helps a Wikidata block that the rank-writing front takes.

| candidate | check-1 (price) | check-0 (exactness) | text, k | cargo, k | outcome |
|---|---|---|---:|---:|---|
| single admission: ask once if Open takes the block, by a vector count | build | build | 1,130 (mean of all text blocks 540) | 0 | **build first** |
| fill by rows from today's records | build | build | 480-510 | 900-940 | **build** |
| R1 traced windows of 64, row count in the list entry | build | build | 620-690 | 5,600-5,850 | **build**, with the repair below |
| R2 next batch's trace inside R1's loop | build | build | 55-75 | 230-310 | after R1 |
| B bits reversed in each byte, under the lean lanes | build | build | 60-95 more than the lanes | 220-325 more | after the lanes' repair |
| C length of long codes from the root | measure first | reject | | 300 at most | **out**: 3 to 5% on two of three `cargo` pairs, wrong when 255 shares an entry |
| A four lanes in step, one symbol a lookup | reject | measure first | | | **reserve**: unequal blocks cost it 1.2x on `cargo`, and a worker must hold four blocks |
| run offsets from the front, eight rows at a time | reject | measure first | | | **reserve** if R1 fails |
| W1 cursor log | reject | reject | | | out: level with R1 + R2 + fill by rows, all or nothing; its long-run pass was wrong on every block |
| W2 walk of one block carries the next one's front | reject | reject | | | out: a second 3.6 MB table a worker |
| R3 fill from the front's entries; R4 cursors in the list | reject | reject | | | out: no gain over the fill by rows; inside the model's error |

Each front end of the list was attacked by programs of the red team's own. Two errors in priced lists were found before any code was written:
- R1 adds the rows of a run over 127 after the window loop. In 74 to 79% of cases the byte has come again in that window and the add is lost. Repair: put the exact width in before the loop.
- The fill by rows can look for a carry before the start of its tile at the last flush (20 of 20,000 made blocks). It needs a stop there.

Sums, nothing twice: text about 2.6 M of 11.5 M a block on average (block 11: 3.2 M); `cargo` about 10.1 M of 22.5 M. At ten workers the walk gets dearer and the shares fall.

## Forecasts, frozen here before any code

| | text block 11 | cargo block 11 | stop |
|---|---:|---:|---|
| S, first step: the first verdict passed on, no kernel | 0.5-0.67 M less | 0 | any block changes route |
| S, vector count | both scans together under 60 k (shipped 1,168 k) | - | same |
| L, fill by rows (shipped 1,425 and 2,585) | 920 (880-1,070) | 1,650 (1,600-1,900) | above the range |
| W, R1 (shipped 1,637 and 8,575) | 1,000 (920-1,150) | 2,850 (2,650-3,500) | above the range after a second try |
| W, R2 on top | 55 less (20-80) | 230 less (150-320) | `cargo` gains under 150 |
| B, on Wikidata 73+75 (lanes 520 the pair) | - | - | gains under 4% |

Before any of it is relied on: read the i9's branch misses. The model gives the shipped fill 29 k on text block 11 and the shipped front 174 k on `cargo` block 11. Under 12 k and 90 k, reprice.
