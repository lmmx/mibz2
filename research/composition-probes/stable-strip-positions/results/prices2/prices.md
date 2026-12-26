# Prices on the direct route

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 125.757 ms. All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| Z3 | Both provisional slots in the original two loops | 0.711 | 1.835 | 0.812 | +0.356 | +0.172 to +0.540 | 125.401 |
| H10 | Mark roots and sinks using two live bitmaps | 2.818 | 6.632 | 5.666 | +0.336 | -0.622 to +1.192 | 125.421 |
| X1 | Descending hints with provisional I | 1.862 | 4.500 | 3.627 | +0.304 | -0.313 to +0.870 | 125.453 |
| H4 | Enumerate surviving image slots by trailing zeros | 1.636 | 3.850 | 3.051 | +0.278 | -0.242 to +0.758 | 125.479 |
| Z2 | Provisional I with the preceding S as default neighbour | 0.457 | 1.104 | 0.369 | +0.256 | +0.153 to +0.358 | 125.501 |
| H2 | Descending L with one live earlier image hint | 1.636 | 3.850 | 3.142 | +0.246 | -0.287 to +0.733 | 125.511 |
| H8 | Separate image and domain hint tables | 2.818 | 6.632 | 6.150 | +0.167 | -0.864 to +1.057 | 125.590 |
| Z1 | Provisional G overwritten by S on zero width | 0.396 | 0.930 | 0.453 | +0.166 | +0.070 to +0.262 | 125.591 |
| J1 | One L pass and a dense I range per byte | 1.192 | 2.756 | 2.355 | +0.140 | -0.259 to +0.495 | 125.618 |
| H7 | Match both directions in the same table | 2.465 | 5.785 | 5.413 | +0.129 | -0.778 to +0.909 | 125.628 |
| X2 | Ascending hints with provisional I | 1.682 | 3.937 | 3.647 | +0.101 | -0.511 to +0.629 | 125.656 |
| H9 | Use sentinel writes on misses in a two-way graph | 2.818 | 6.632 | 6.347 | +0.099 | -0.962 to +1.002 | 125.658 |
| Z6 | Reserve a gap slot on both sides of each S | 0.827 | 2.167 | 1.896 | +0.094 | -0.225 to +0.377 | 125.663 |
| J4 | Use an exact byte-end table and stitch S chains backwards | 1.192 | 2.756 | 2.489 | +0.093 | -0.326 to +0.458 | 125.664 |
| J6 | Emit the stable rank scatter as zero or positive I deltas | 0.564 | 1.413 | 1.168 | +0.085 | -0.113 to +0.265 | 125.672 |
| H6 | Mark 32-slot image chunks with holes | 1.458 | 3.295 | 3.087 | +0.072 | -0.445 to +0.517 | 125.685 |
| J3 | Name I by previous S with a reserved first slot | 1.192 | 2.756 | 2.555 | +0.070 | -0.358 to +0.440 | 125.687 |
| H14 | Retire an already linked A position on an R hit | 1.473 | 3.453 | 3.262 | +0.067 | -0.479 to +0.534 | 125.691 |
| Z7 | Advance the retained-byte map only on nonempty G | 0.239 | 0.418 | 0.232 | +0.065 | +0.019 to +0.110 | 125.693 |
| J5 | Allocate I on a byte-sized stack of pending links | 1.032 | 2.756 | 2.610 | +0.051 | -0.386 to +0.424 | 125.706 |
| H1 | Ascending L with one live future image hint | 1.458 | 3.295 | 3.166 | +0.045 | -0.484 to +0.495 | 125.712 |
| J2 | Pull I slots from the other end of the active arena | 1.192 | 2.756 | 2.644 | +0.039 | -0.403 to +0.415 | 125.718 |
| J7 | Order only first and last per byte, append fixed interior pairs | 1.192 | 2.756 | 2.683 | +0.025 | -0.422 to +0.404 | 125.732 |
| H5 | Unlink erased image slots from a packed chain | 1.636 | 3.850 | 3.786 | +0.022 | -0.609 to +0.553 | 125.735 |
| H3 | Overwrite the hint even after a start has passed | 1.290 | 2.899 | 2.846 | +0.018 | -0.456 to +0.418 | 125.739 |
| Z4 | Group absent I by the repeated rank of adjacent S | 0.457 | 0.751 | 0.707 | +0.015 | -0.103 to +0.117 | 125.742 |
| H12 | Direct index one u16 per sixteen input rows | 3.421 | 8.083 | 8.287 | -0.085 | -1.448 to +1.068 | 125.842 |
| H11 | Pair the surviving orders by final B ordinal | 2.465 | 5.785 | 6.025 | -0.100 | -1.083 to +0.738 | 125.857 |
| Z5 | Append G and I by compacting eight possible starts | 0.711 | 1.835 | 2.078 | -0.101 | -0.427 to +0.188 | 125.859 |
| H13 | Direct register paths or the complete stock builder | 0.154 | 0.230 | 4.244 | -1.671 | -2.044 to -1.299 | 127.428 |
