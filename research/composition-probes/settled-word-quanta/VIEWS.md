# F6. The price of checking once

Run `python3 "$p/views.py"` at 5b7b99555 after F5. The [40-row
ledger](results/views.tsv) contains the free ceiling, realistic
removed and added CPU-ms x1, paid x4 estimate and downside in
each layout. [All changed terms](results/views.json) replace the
short-bound premium in [the first ledger](results/ledger.json).
Keep its other copy, scan and producer charges. The same 0.1641
overlap adjustment absorbs a fraction of positive savings. Clocks
and misses are priors. No time is measured here.

Read the first letter as the dictionary strategy. **D** partitions
the sealed short prefix by swapping out-of-place LONGs and translating
the band and interior IDs. **P** pads the dense dictionary to 4096
entries and masks the code. **L** uses a slice-length test. **H**
retains an initialized full u16 mirror, including the pending jobs.
**A**, **I** and **N** use a per-width ordinal with (bits, scale)
of (9,8), (9,16) and (8,8). **T** directly emits literals, with a
new predictor cost for nonliterals.

The next letter is the view of the remaining output. **M** masks
a 12-bit offset, **Z** uses 16 bits, and **C** uses a 16-bit offset
clamping the start of the view near the end of the block. **B** takes
an 8-bit local offset with a rebase every 16 codes at the latest.
**V** tests a variable-length slice using a u32 position. The number
is the sequential group length. The final **J** or **W** is the
unchanged J129 or W65 CRC action. A group of eight still dispatches
one visitor at a time. The first exception terminates the group.

| ID | Free room D | Removed D | Added D | Saved D/J | Stressed D/J | Extra per short |
|---|---:|---:|---:|---:|---:|---:|
| AC8J | 6.51 | 13.76 | 11.47 | +0.797 / +0.783 | −0.814 / −0.828 | 0.465 |
| DB8J | 5.83 | 12.13 | 9.95 | +0.758 / +0.752 | −0.634 / −0.638 | 0.520 |
| AC4J | 6.43 | 13.57 | 11.38 | +0.761 / +0.748 | −0.838 / −0.853 | 0.527 |
| DC8J | 5.82 | 12.11 | 9.99 | +0.740 / +0.733 | −0.658 / −0.663 | 0.551 |
| DC8W | 6.45 | 12.62 | 11.01 | +0.561 / +0.619 | −1.000 / −0.934 | 0.551 |

The forecast that the dense prefix would lead **missed**. Width
ordinals with scale 8 can save one address shift at every short on
paper. Aliasing is the immediate risk. The highest-ranked dense
prefix uses byte offsets. A clamped view did price positively
with groups of 4 and 8. No explicit per-short bound or ungrouped
mask qualified. J129 stayed ahead and all projected gains remained
below 1.5 ms. All stressed figures for the leaders are negative.
The last column is a conversion of the change on the spelling side
including setup and regrouping into issue units per short. Build
only **AC8J** and **DB8J**. The next two add near neighbours.

## Details that must survive implementation

* Keep literal IDs, interior references, source intervals, the exact
  RLE count suffix, the reserved stop and every original refusal.
  For AC8J a sparse prefix consumes more codes. Fall back before
  wiring if the sealed words do not fit. A later stop collision
  must restore dense codes and preserve the editor's rollback
  contract. A zero-filled hole is never a valid input code.
* An assigned ordinal for width w uses the upper bits w−1 and a
  9-bit counter. An 8-byte view cell needs one or two slots. Initialize
  the final lookahead. Keep all original slot data available for the
  existing emitter and scalar dispatch. Account for preparing **both**
  layouts even if sparse storage can rotate across jobs.
* Preserve the exact 128-byte continuation and CRC action decision.
  At a terminal suffix, use the earlier exact path so edge cases and
  omission counts compare directly. Charge any *additional* calls
  there, all unused slots in a clipped view, short edit exceptions
  and regrouping work.
* Count the actual generated cycle, LONG exits and dictionary work
  against the issue budget in each layout. Short-loop wins alone
  cannot certify a physical improvement.
