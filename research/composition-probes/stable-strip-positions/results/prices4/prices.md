# Round 4 · incremental on Q3

Positive net values mean projected time saved. Free and net are ×4 wall-ms. Removed and added are ×1 core-ms. Sensitivity stresses removed and added costs by 20% in opposite directions. The final column applies the central change to 124.928 ms (projected Q3). All are paper estimates.

| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |
|---|---|---:|---:|---:|---:|---:|---:|
| L14 | Unconditional paired I cursors with dense domain | 1.451 | 3.963 | 3.239 | +0.252 | -0.298 to +0.753 | 124.677 |
| L17 | Remember t and local tails for adjacent G S I cells | 1.204 | 3.251 | 2.648 | +0.210 | -0.240 to +0.620 | 124.718 |
| L2 | Fixed I ranges per byte with implicit top neighbours | 1.004 | 2.677 | 2.113 | +0.196 | -0.164 to +0.530 | 124.732 |
| L12 | Three fixed ids per strip and unconditional tail promises | 1.451 | 3.963 | 3.416 | +0.190 | -0.387 to +0.704 | 124.738 |
| A6 | Build byte-contiguous terminal blocks and stitch boundaries after each block | 1.004 | 2.677 | 2.185 | +0.171 | -0.200 to +0.510 | 124.757 |
| L10 | Dense G S I with unconditional provisional G only | 1.204 | 3.251 | 2.779 | +0.165 | -0.305 to +0.584 | 124.764 |
| L20 | Use per-byte positive I ordinals with the old conditional G | 1.251 | 3.388 | 2.950 | +0.152 | -0.345 to +0.593 | 124.776 |
| L13 | Dense three-node promises with one predicted end | 1.451 | 3.963 | 3.533 | +0.149 | -0.445 to +0.671 | 124.779 |
| L7 | Let t equal zero signal the first positive I | 1.004 | 2.677 | 2.285 | +0.136 | -0.250 to +0.482 | 124.792 |
| L19 | Touch every I slot and keep the first one aside even when empty | 1.451 | 3.963 | 3.573 | +0.136 | -0.465 to +0.660 | 124.793 |
| L3 | Dense G S I cells with predicted domain successor | 1.004 | 2.677 | 2.302 | +0.130 | -0.258 to +0.477 | 124.798 |
| L6 | Pend both full predecessor packets and take minimum heads | 1.004 | 2.677 | 2.310 | +0.128 | -0.263 to +0.475 | 124.801 |
| L5 | Record first links in two lanes of a per-byte sentinel | 1.004 | 2.677 | 2.325 | +0.123 | -0.270 to +0.471 | 124.806 |
| A1 | Write one packed F token per original strip | 0.443 | 0.571 | 0.318 | +0.088 | +0.026 to +0.150 | 124.840 |
| L1 | Grow domain upward and the I chain downward | 1.004 | 2.677 | 2.449 | +0.079 | -0.332 to +0.436 | 124.849 |
| L16 | Issue the gap after each S by descending L | 1.004 | 2.677 | 2.467 | +0.073 | -0.341 to +0.431 | 124.855 |
| L15 | Three fixed ids in stable F order | 1.451 | 3.963 | 3.761 | +0.070 | -0.559 to +0.608 | 124.858 |
| L8 | Emit the three-positive group in one special case | 1.004 | 2.677 | 2.514 | +0.057 | -0.365 to +0.418 | 124.872 |
| L11 | Issue a disposable I promise after S | 1.251 | 3.388 | 3.239 | +0.052 | -0.490 to +0.513 | 124.877 |
| L4 | Place I first and hold the previous S link open | 1.004 | 2.677 | 2.582 | +0.033 | -0.398 to +0.399 | 124.895 |
| L9 | Store missing I neighbours on a reverse per-byte stack | 1.004 | 2.677 | 2.694 | -0.007 | -0.454 to +0.368 | 124.935 |
| A4 | Store a bitmap of positive deltas beside fixed image pairs | 0.586 | 1.136 | 1.177 | -0.017 | -0.210 to +0.147 | 124.945 |
| L18 | Keep contiguous I runs then compact the interval holes | 1.004 | 2.677 | 2.791 | -0.047 | -0.503 to +0.341 | 124.976 |
| A3 | Replace image order by one threaded S list for every byte | 0.506 | 0.947 | 1.100 | -0.064 | -0.234 to +0.089 | 124.992 |
| A2 | Place the rank pair into the dormant bottom lane and a short permutation | 0.402 | 0.581 | 0.749 | -0.070 | -0.181 to +0.034 | 124.998 |
| T1 | Advance one G ordinal with a signed correction | 0.568 | 1.367 | 1.595 | -0.095 | -0.341 to +0.127 | 125.023 |
| T3 | Scale the ordinal jump by the last gap position error | 0.579 | 1.397 | 1.681 | -0.118 | -0.374 to +0.115 | 125.046 |
| T6 | Direct check of the low eleven end bits | 0.503 | 1.189 | 1.686 | -0.207 | -0.446 to +0.027 | 125.135 |
| T2 | Use one original L predecessor by strip ordinal | 0.571 | 1.376 | 1.991 | -0.256 | -0.536 to +0.020 | 125.184 |
| T10 | Shared two-way arrival table by end | 1.340 | 3.644 | 4.262 | -0.257 | -0.916 to +0.335 | 125.186 |
| T11 | Separate prior G and I tables by end | 1.382 | 3.763 | 4.403 | -0.266 | -0.946 to +0.346 | 125.195 |
| T7 | One verified end per 512 raw positions | 0.331 | 0.718 | 1.418 | -0.292 | -0.469 to -0.114 | 125.220 |
| T4 | Use a scaled strip ordinal and read L directly | 0.590 | 1.427 | 2.128 | -0.292 | -0.588 to +0.003 | 125.220 |
| A5 | Track bottom ordinal through every splice from both tails | 0.599 | 1.446 | 2.195 | -0.312 | -0.615 to -0.009 | 125.240 |
| T13 | Resolve all partial empty intervals with a monotone merge | 1.016 | 2.627 | 3.548 | -0.383 | -0.898 to +0.109 | 125.312 |
| T8 | Two prior ends per 512 raw positions | 0.456 | 1.061 | 2.016 | -0.397 | -0.654 to -0.141 | 125.326 |
| T14 | Join on equal endpoints by rasterising start and end bits | 0.709 | 1.779 | 3.512 | -0.721 | -1.162 to -0.281 | 125.650 |
| T5 | Synchronise two increasing gap streams on every I | 0.709 | 1.753 | 3.700 | -0.810 | -1.264 to -0.356 | 125.739 |
| T9 | Direct candidate by the high end bits, verify full extent | 0.709 | 1.753 | 4.469 | -1.131 | -1.648 to -0.613 | 126.059 |
| T12 | Full-size online tables with no cell collisions | 1.429 | 3.899 | 9.485 | -2.325 | -3.440 to -1.211 | 127.254 |
