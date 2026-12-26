# Prices on the direct route

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 125.757 ms. All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| E7 | Two direct arrivals with a carried B destination | 6.764 | 19.439 | 17.138 | +0.801 | -2.087 to +3.346 | 124.957 |
| W1 | Search the existing ordered Band slices for J3 | 1.963 | 2.077 | 0.455 | +0.564 | +0.388 to +0.740 | 125.193 |
| W2 | Search the original queue for J3 after plain wiring | 1.963 | 2.077 | 0.521 | +0.541 | +0.360 to +0.722 | 125.216 |
| W3 | Join seal to the queue and use it again for J3 | 1.459 | 3.048 | 1.976 | +0.373 | +0.023 to +0.723 | 125.384 |
| N4 | One scan with per-byte contiguous I slots | 1.049 | 2.730 | 1.813 | +0.319 | +0.003 to +0.635 | 125.438 |
| N7 | Per-byte runlets with explicit queue seams | 1.049 | 2.502 | 2.264 | +0.083 | -0.298 to +0.414 | 125.675 |
| N1 | Borrow the front triples directly | 0.142 | 0.199 | 0.001 | +0.069 | +0.055 to +0.083 | 125.688 |
| E9 | Directly carry the terminal destination only | 0.612 | 1.758 | 1.712 | +0.016 | -0.269 to +0.258 | 125.741 |
| W4 | AA envelope based on first and last wired ranks | 0.327 | 0.939 | 0.907 | +0.011 | -0.140 to +0.140 | 125.746 |
| N2 | Pack absolute rank and id into one scatter word | 0.095 | 0.133 | 0.155 | -0.009 | -0.033 to +0.012 | 125.766 |
| E1 | Bypass a strip bracketed by two gaps | 0.105 | 0.119 | 0.163 | -0.018 | -0.042 to +0.004 | 125.776 |
| V1 | Use a boundary as the chase start when it is already known | 0.976 | 0.004 | 0.125 | -0.051 | -0.061 to -0.040 | 125.808 |
| E3 | Bypass an immediately consumed product | 0.004 | 0.009 | 0.138 | -0.054 | -0.066 to -0.041 | 125.811 |
| S1 | Seal directly to edges with stock AA collection | 1.887 | 1.902 | 2.085 | -0.077 | -0.408 to +0.213 | 125.834 |
| N6 | Fixed image pairs with an implicit previous S | 1.049 | 2.730 | 2.961 | -0.096 | -0.570 to +0.315 | 125.854 |
| N3 | Scatter into unbuilt gap nodes | 0.831 | 0.754 | 1.005 | -0.104 | -0.251 to +0.035 | 125.862 |
| W5 | Group AA tests by native 1008-rank chunk | 0.327 | 0.737 | 0.992 | -0.106 | -0.250 to +0.032 | 125.863 |
| S4 | Use the raw long reference and final byte as key | 0.681 | 0.021 | 0.287 | -0.111 | -0.136 to -0.085 | 125.868 |
| N5 | Interleave freshly discovered I with G and S | 1.049 | 2.730 | 3.069 | -0.141 | -0.624 to +0.286 | 125.898 |
| E2 | One-sided strip wholly inside an opposite gap | 0.341 | 0.705 | 1.183 | -0.199 | -0.356 to -0.042 | 125.957 |
| W7 | Give each sealed band a queue offset in rank units | 1.499 | 2.101 | 2.642 | -0.225 | -0.620 to +0.142 | 125.982 |
| N8 | Derive retained byte cuts by searching starts | 0.189 | 0.272 | 0.813 | -0.225 | -0.316 to -0.135 | 125.983 |
| E8 | Two arrival names with a short B reference | 6.764 | 19.439 | 20.152 | -0.297 | -3.593 to +2.507 | 126.054 |
| S3 | Delay literal runs until the next nonliteral band | 1.581 | 0.994 | 1.774 | -0.325 | -0.555 to -0.094 | 126.082 |
| N9 | Carry per-byte predecessor at front emission | 1.088 | 2.388 | 3.268 | -0.366 | -0.837 to +0.088 | 126.123 |
| E4 | Defer intact G to the next queue | 1.611 | 2.991 | 4.100 | -0.462 | -1.052 to +0.108 | 126.219 |
| E5 | Reflect the active and terminal axes | 0.869 | 1.758 | 3.272 | -0.630 | -1.049 to -0.211 | 126.387 |
| W8 | Assign bands a destination index at bottom retirement | 1.499 | 1.842 | 3.600 | -0.732 | -1.185 to -0.279 | 126.489 |
| S2 | Store commands at final arena slots for wiring | 0.892 | 1.819 | 4.346 | -1.052 | -1.565 to -0.539 | 126.809 |
| W6 | Infer J2 or J3 bounds by LF at each bucket cut | 0.581 | 0.939 | 3.667 | -1.136 | -1.519 to -0.752 | 126.893 |
| E10 | Never publish both-terminal contacts in the active arena | 2.715 | 5.143 | 8.044 | -1.208 | -2.306 to -0.110 | 126.965 |
| E6 | Send each terminal result to a sparse rank slot | 1.733 | 2.967 | 6.310 | -1.392 | -2.164 to -0.619 | 127.149 |
| V2 | Consume neighbouring band descriptors in one chase issue | 6.101 | 1.750 | 7.028 | -2.197 | -2.928 to -1.466 | 127.954 |
| V3 | Use a terminal translation directly for the next command | 10.151 | 2.917 | 16.334 | -5.585 | -7.187 to -3.982 | 131.342 |
