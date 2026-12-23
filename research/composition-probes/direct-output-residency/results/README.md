VM rows, one JSON object a call (4-vCPU Xeon VM, 23 December 2026). Arms: units digit retirement
(1 after the tile's CRC, 2 one tile later, 3 loop only), tens digit R, hundreds digit O's depth.

| file | corpus, workers |
|---|---|
| `ab1`, `ab2` | x4, 4: retirement |
| `r1`, `r1d`, `r1t` | x4, 4; distinct-1200, 4; x1, 1 pinned: arm R |
| `ext-x4`, `ext-d` | x4, 4; distinct-1200, 4: arm R's declared extension (addendum B), the rows that decide |
| `o1`, `o1d`, `o1t` | the same three: R and O's depths |

`python3 ../score.py FILE` gives the ratios quoted in the journal. The runs ended at a time limit, so
round counts differ. `replay.txt` is `sim`'s output. Its traces (about 400 MB each) are not kept.
