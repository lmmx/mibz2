# F18. A completed tile already bounds its CRC loads

The speller has paid to identify every final extent longer than 128
bytes. It appends its CRC action with a relative start, u16 code and
exact length, then asks for a CRC at the end of the page that first
reaches 32 KiB. A final partial tile is legal. No earlier start in a
block is an admissible source of *new* CRC data for that tile.

## Count what the remaining pass reads

For a word ending at e let g be the distance in bytes to the next
marked start, or the tile end. Let r = g mod 64. The jump multiplies
each lane by the factor for n + r, with the normalized inverse seed
of the n-byte word already XORed into the low lane. Its four loads
read the single window [e + r − 64, e + r). The shuffle discards
the first 64 − r bytes, even when r is zero. The rest of the gap
uses ordinary 64-byte groups. This is why logical coverage exceeds
the physical read saving. These are algorithmic load bytes, with no
assertion about cache misses or DRAM traffic.

An early check incorrectly equated output reads plus logical omissions
to output length. [The independent calculation](batch_read.py) now
reconstructs the masked interval, rear groups, first partial group,
unmarked calls, preconditioner, weighted seed compaction and rejected
products. It reproduces all F13 arithmetic. [Seven splits](results/f17/read.json)
include the held blocks and c03. In the combined Wikidata Programs,
385,317 jumps mask 16,691,239 loaded bytes. The training part accounts
for 8,501,946. Of those, 7,275,386 occur with a nonzero remainder.
A special case for zero misses most of the overlap.

## Relative addressing

On each marked tile of at most 65,535 bytes in a block of at least
65,599, borrow a fixed 65,599-byte window starting at the lesser
of the tile start and the last possible start in that block. The
tile lies in the window. Each jump load starts no earlier than the
word because n > 128 and ends at or before the next start. Each
full group after it lies wholly in the tile. Every such 64-byte
load therefore has a start in 0..=65,535 relative to the fixed
window. It is valid to narrow that **start** to u16. A one-past
end need not fit. A range ending at a later group boundary can
use two checked starts with 64 added to each after widening.
This proof says nothing about the first partial group if its
first byte has fewer than 64 preceding bytes available.

| Opportunity on training | Count | Share | Forecast |
|---|---:|---:|---:|
| Marked tiles of at most 65,535 bytes | 3,042 / 3,042 | 100% | 97–100% |
| Room for 65,536 from tile start | 188,157 / 198,622 jumps | 94.73% | 90–99% |
| Rebasing permits the u16 load start | 198,622 / 198,622 | 100% | 97–100% |
| Power ≤ 2,047 | 198,539 / 198,622 | 99.96% | 90–100% |
| Remainder < 16 | 102,431 / 198,622 | 51.57% | 40–75% |
| Masked bytes at positive remainder | 7,275,386 / 8,501,946 | 85.57% | >50% |
| Groups in following gaps of ≥4 groups | 436,671 / 654,830 | 66.68% | 30–70% |

[Training observations](results/f18/train.json) and [extended
replay](results/f18/runs.json) agree on every shared field. The
largest tile spans 49,031 bytes and has no special status in
the proof. The legal final 256-code page can carry many longer
words. The fallback still matters. The largest observed power is
8,753. A compact factor table must have a guard or use the true
bound of 16,384 + 63.

65,637 jumps (33.05%) have a positive remainder of at most 16 and
another full group. 97,131 changes (48.90%) make tests expensive.
2,930 of 3,042 first partial loads (96.32%) could access a window
ending at their true first remainder. Only one of 113 first marked
tiles could do so. The outlier has a previous unmarked tile. Keep
a safe first-copy plan. These pass the F18d forecasts.

## Correct the control before crediting any simplification

The earlier shortest path to the next jump skipped the two loads
that read the next mark's start. This is possible only on the last
mark. It is impossible to then visit another mark in that tile.
The earlier counts are retained in F13 and F17 to keep the forecast
auditable. [Constrained traversal](tile_routes.py) fixes the lookahead
and loop exit consistently. It requests zero through four complete
groups in each interval, identifying the multiply instructions of
the three separate cycles. [Archived paths](results/f18/routes.json)
include both last and continuing routes. All six arms in both layouts
give the following counts, including alignment instructions.

| Region | Base D / J | Enter a nonempty run | Each full group |
|---|---:|---:|---:|
| Before first mark | 67 / 68 | 6 | 27 |
| Nonfinal jump | 71 / 74 | 4 | 28 |
| Final jump including reduction and return | 301 / 304 | 4 | 28 |

The prefix includes one call to copy the initial 0–63 bytes. Retain
that cost when unchanged. No calls occur around the jump cycle.
The final jump avoids those two loads and pays 232 instructions
through the return. A prefix has four physical PCLMUL instructions,
including its preconditioner. Our conservative logical product count
is nine, since three lanes start at zero and the fourth mul can be
simplified. Both regular cycles and the jump each use eight.

[Correction](tile_control.py), [training result](results/f18/control-train.json).
Keep the shared amortized initialization and scalar collapse cost.
Charge two instructions per nonfinal jump, four per nonempty
following gap in whole groups, and one per full post-jump group
above the earlier allowance of 27. These add 391,160, 601,732 and
627,453 instructions respectively in training. With the same issue
price and composition adjustment this costs another 0.07668 x4 ms
in both layouts, in the forecast range 0.055–0.11. No selected
order changes. All timings below are estimates.

| Design | D prior → revised | J prior → revised |
|---|---:|---:|
| FIUW8, submitted | 0.646 → 0.569 | 0.396 → 0.320 |
| FWUW8 | 0.600 → 0.524 | 0.345 → 0.268 |
| OIUW8 | 0.616 → 0.540 | 0.351 → 0.275 |
| Offset | 1.008 → 0.931 | 0.758 → 0.682 |
| Repeat | 0.952 → 0.875 | 0.724 → 0.647 |
| Vector | 0.748 → 0.671 | 0.367 → 0.291 |

## Reproduce from the F17 scratch trees

```sh
python3 "$p/batch_read.py"
python3 "$p/tile_geometry.py"
python3 "$p/tile_routes.py"
python3 "$p/tile_control.py"
```

The analysis uses released machine code and source-derived event
counts. The static windows never turn into a wall-time result on
their own. F14 retains the submitted pin and separate physical rule.

## Held confirmation after committing the F19 list

[Held counts](results/f18/held.json) reproduce the same geometry.
All 186,695 jumps fit the rebased window. Without rebasing only
176,427 do. Of the 659,089 complete regular groups on marked tiles,
492,432 (74.71%) belong to post-jump runs with at least four groups.
Training had 436,671 of 654,830 (66.68%). Powers fit under 2,048
for 186,674 jumps. A smaller table would still require the rare
escape. The [additional cost](results/f18/control-held.json) is
0.0742 x4 ms in each layout. FIUW8 retains +0.356 / +0.114 ms,
Offset +0.706 / +0.463. These are model projections against the
default. Run the geometry and control commands with `--split held`
to reproduce the correction.
