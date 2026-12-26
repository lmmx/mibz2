# F1. What can an extent buy?

Run `python3 "$p/geometry.py"` after [the control](CONTROL.md), with
NumPy 2.3.5. [Raw counts](results/train.json) use only the first 117
Programs (105,295,270 output bytes). D and J agree. This pass measures
logical work. It does not predict a hardware split penalty.

| Forecast | Observation | Verdict |
|---|---:|---|
| 1.75–2.20 split stores per fast LONG | 2.0093 | hit |
| 15–40% more bytes stored than LONG payload | 29.93% | hit |
| Under 10% with a LONG neighbour on the page | 57.22% | miss |
| Repeated LONG bytes, 70–82% of output | 78.03% | hit |
| 129+ covers 30–60% of output | 53.63% | hit |
| 129+ under 20% of LONG visits | 24.36% | miss |
| Over 50% of nonempty gaps at 129+ under 128 B | 34.54% | miss |
| Under 30% of 65+ repeats reuse phase | 34.79% | miss |
| 3–12% followed by a nonliteral short | 36.37% | miss |

Each unaligned store of width k crosses a 64-byte boundary at k−1
of 64 start positions. There are 2,026,200 stores of 16 and 2,475,076
of 32 bytes for 832,997 fast LONGs. Average over all 64 placements
of a block, so correlations of addresses do not change this expectation.
The i9 real-minus-short contrast of 1.962 also changes later short-store
addresses and uses the full corpus. Do not subtract the two measurements
to infer lost cycles. Only 11,586 fast copies above 64 B are exact
multiples of 64. A fix for the redundant last group alone is small.

| Min B | Visits | Output share | Unique entries incl. unused | Bytes of entries | Whole aligned groups | Gap bytes sent to scalar CRC, MB |
|---:|---:|---:|---:|---:|---:|---:|
| 17 | 835642 | 81.83% | 32846 | 4025609 | 736206 | 17.40 |
| 33 | 603771 | 76.94% | 24192 | 3825778 | 736206 | 18.42 |
| 65 | 327364 | 64.34% | 15458 | 3419106 | 736156 | 15.36 |
| 97 | 242890 | 57.97% | 11692 | 3123811 | 714514 | 14.05 |
| 129 | 203531 | 53.63% | 9630 | 2890010 | 681893 | 14.36 |
| 193 | 142984 | 44.47% | 6717 | 2434023 | 590593 | 11.90 |
| 257 | 85286 | 32.49% | 4876 | 2026521 | 450384 | 7.58 |
| 385 | 31408 | 16.05% | 2622 | 1290475 | 232961 | 2.77 |
| 513 | 11521 | 8.10% | 633 | 472832 | 121812 | 1.28 |
| 769 | 2590 | 2.84% | 163 | 195083 | 44221 | 0.53 |
| 1025 | 855 | 1.42% | 57 | 104830 | 22593 | 0.37 |

Whole groups respect current 32 KiB tiles, which end at page boundaries.
Each tile's initial 64-byte group is seeded, so this column is an upper
bound on fold steps removed. Scalar cost assumes a separate shipped CRC
update for each gap in each tile. The uncut control sends only 0.301 MB
to scalar update. Closing the fold at every 129+ word would multiply
this by 47.7 despite skipping more than half the input. A credible
skip must keep the wide register alive. At 129+ there are 693,832 full
64-byte gap groups, 187,319 partials and 203,531 word actions. That
leaves at most 1,640,538 − 693,832 − 203,531 = 743,175 64-byte steps
to pay for discovery, dictionary construction, phase handling, charge
for the residual gap and the difference between a jump and a normal
step if one jump already accounts for each partial.

**Adjacency is common but expensive to rediscover.** Of 835,642
LONGs, 264,845 are followed on the same page by another LONG, 303,916
by a nonliteral short and 263,168 by a literal. The other 3,713 end
pages. A LONG has either LONG neighbour 478,184 times. Adjacent pairs
are not independent savings. At most 266,051 qualifying links are
adjacent even across page seams. A scan of 13,042,101 codes at only
one cycle each costs nearly 2.7 core-ms here. #4003 has already shown
the difficulty of doing it again. Keep discovery inside work the
consumer already does.

**Bookkeeping correction.** The first count file (SHA-256
`a2238ba6e5b1ea9be498b4b8a972783e705f7515f9ad0e0518abcc10dc3bbd6d`)
counted a first hit at position zero as an adjacent predecessor in
`cut.*.adjacent`. Exclude the first and last endpoints. Recomputed
both layouts and compared every other key for equality, including
all within-page adjacency, masses, forecasts and group counts.
At 17 the cross-page-inclusive count changed from 266,137 to
266,051, at 129 from 17,055 to 17,025. No decoder executions changed.
