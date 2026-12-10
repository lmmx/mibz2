# Change code names and leave the walk alone

Allsup, Definition 6.2.1, printed pp. 78–79, gives the elementary matrix. On binary labels take a shear h ↦ h XOR bit_i(h)·2^j for distinct i,j. It squares to the identity since the controlling bit does not change. Keep only complete orbits within the dictionary. This restriction is still a permutation, though generally no longer linear. Rename every occurrence of each code and move its inline slot, length and long-range descriptor together. Every destination and every emitted byte stays fixed. This is a finite decoder adaptation, independent of any nonstandard classification.

[labels.cpp](labels.cpp) applies this to the existing four-lane M2 replay. Modes 1–6 are individual shears, 7 is an affine translation, 8 two shears. Modes 9–12 are layout controls. Sort in decreasing usage, breaking ties by original ID, reversing the result for 11 and 12. Even modes in this group keep the first 256 literal slots fixed. Each count is exactly the sum of widths of bands referencing that code on these single-cycle blocks. This can be tallied during band production before wiring. The checker instead tallies the finished edge codes. A real implementation pays to tally, order, rearrange slots and translate one code per band. Long-byte offsets stay fixed. The walk has no new operation.

[Totals](summary.csv) compare cold 256 KiB four-way simulated fills with fixed base alignment, using the original slab and assembly traffic. Each replay checks bytes and CRC. Mode 0 matches the earlier 233 controls. A positive benefit is fewer total fills. The best single shear saves 1,136 out of 19,895,493. Frequency ordering saves more, 173,121 with literals fixed and the hottest codes at the high end. Even this is under 1%, before remapping 186,798 slots and translating 827,858 bands. Base alignment can move conflicts. These are model figures, with no layout preparation or hardware measurement.

Run from the repository root. Set windows to the directory containing the 12 pinned input files.

```sh
b=docs/journal/2026-12-08-routing-and-spelling
t="$b/allsup_symmetry/reread/cyclic"
work="$(mktemp -d)"
g++ -O3 -std=c++17 -I"$b/open_walk_skip" -I"$b/bwt_surface_and_output_cuts/grammar" "$t/labels.cpp" -o "$work/labels"
"$work/labels" "$windows"/*.bin > "$work/blocks.csv"
python3 "$t/reduce.py" "$b/open_walk_skip/lane_scale.csv" "$work/blocks.csv" > "$work/summary.csv"
cmp "$t/summary.csv" "$work/summary.csv"
```
